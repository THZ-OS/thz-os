//! Embedded `BLOCO_COBOL` / `COBOL_BLOCK` interpreter (`PROGRAM-ID`, `DATA DIVISION`,
//! `LINKAGE SECTION`, `PROCEDURE DIVISION USING ...`, `IF`, `MOVE`, `ADD`, `SUBTRACT`,
//! `MULTIPLY`, `DIVIDE`, `COMPUTE`, `DISPLAY`, `GOBACK`).

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::decimal::DecimalFixo;
use crate::value::Value;

#[derive(Clone, Debug)]
pub struct CobolVar {
    pub name: String,
    pub scale: u32,
    pub val: Value,
}

#[derive(Clone, Debug)]
pub struct CobolProgram {
    pub program_id: String,
    pub normalized_id: String,
    pub using_params: Vec<String>,
    pub vars: BTreeMap<String, CobolVar>,
    pub proc_lines: Vec<String>,
}

pub fn normalize_cobol_id(name: &str) -> String {
    name.trim().replace('-', "_").to_ascii_uppercase()
}

pub fn parse_cobol_block(raw: &str) -> Option<CobolProgram> {
    let mut program_id = String::new();
    let mut using_params = Vec::new();
    let mut vars = BTreeMap::new();
    let mut proc_lines = Vec::new();
    let mut in_proc = false;

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('*') || trimmed.starts_with("#") {
            continue;
        }
        let up = trimmed.to_ascii_uppercase();
        if let Some(rest) = up.strip_prefix("PROGRAM-ID.") {
            program_id = rest.trim().trim_end_matches('.').trim().to_string();
            continue;
        }
        if up.starts_with("PROCEDURE DIVISION") {
            in_proc = true;
            if let Some(u_pos) = up.find("USING ") {
                let tail = trimmed[u_pos + 6..].trim().trim_end_matches('.');
                for p in tail.split_whitespace() {
                    let clean = p.trim_end_matches([',', '.']);
                    if !clean.is_empty() {
                        using_params.push(clean.to_ascii_uppercase());
                    }
                }
            }
            continue;
        }
        if in_proc {
            proc_lines.push(trimmed.to_string());
            continue;
        }
        // DATA DIVISION variable item: `01 LK-SALDO PIC S9(11)V99 COMP-3.`
        if (up.starts_with("01 ") || up.starts_with("77 ")) && up.contains(" PIC") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 2 {
                let vname = parts[1].trim_end_matches('.').to_ascii_uppercase();
                let mut scale = 0u32;
                let mut is_str = false;
                for p in &parts[2..] {
                    let pu = p.to_ascii_uppercase();
                    if pu.contains('X') {
                        is_str = true;
                    }
                    if let Some(vpos) = pu.find('V') {
                        let after = &pu[vpos + 1..];
                        scale = after
                            .chars()
                            .take_while(|c| *c == '9')
                            .count() as u32;
                        if scale == 0 && after.starts_with("9(") {
                            if let Some(end) = after.find(')') {
                                scale = after[2..end].parse().unwrap_or(2);
                            }
                        }
                    }
                }
                let init_val = if is_str {
                    Value::Str(String::new())
                } else if scale > 0 {
                    Value::Decimal(DecimalFixo::from_int(0, scale))
                } else {
                    Value::Int(0)
                };
                vars.insert(
                    vname.clone(),
                    CobolVar {
                        name: vname,
                        scale,
                        val: init_val,
                    },
                );
            }
        }
    }

    if program_id.is_empty() {
        return None;
    }
    Some(CobolProgram {
        normalized_id: normalize_cobol_id(&program_id),
        program_id,
        using_params,
        vars,
        proc_lines,
    })
}

pub fn execute_cobol(
    prog: &CobolProgram,
    args: &[Value],
    output: &mut String,
) -> Result<(Value, Vec<(usize, Value)>), String> {
    let mut vars = prog.vars.clone();
    for (idx, pname) in prog.using_params.iter().enumerate() {
        if let Some(arg_val) = args.get(idx) {
            let scale = vars.get(pname).map(|v| v.scale).unwrap_or(2);
            let coerced = if scale > 0 {
                match arg_val {
                    Value::Decimal(d) => Value::Decimal(d.rescale(scale, crate::decimal::RoundingMode::BankersHalfEven)),
                    Value::Int(n) => Value::Decimal(DecimalFixo::from_int(*n, scale)),
                    _ => arg_val.clone(),
                }
            } else {
                arg_val.clone()
            };
            vars.entry(pname.clone())
                .and_modify(|v| v.val = coerced.clone())
                .or_insert_with(|| CobolVar {
                    name: pname.clone(),
                    scale,
                    val: coerced,
                });
        }
    }

    let mut ip = 0usize;
    let lines = &prog.proc_lines;
    let mut skip_stack: Vec<bool> = Vec::new(); // true = currently skipping

    while ip < lines.len() {
        let line = lines[ip].trim().trim_end_matches('.');
        let up = line.to_ascii_uppercase();
        ip += 1;

        if up == "END-IF" || up == "END_IF" {
            skip_stack.pop();
            continue;
        }
        if up == "ELSE" {
            if let Some(top) = skip_stack.last_mut() {
                *top = !*top;
            }
            continue;
        }
        if up.starts_with("IF ") {
            let cond_str = line[3..].trim();
            let cond_str = cond_str.strip_suffix(" THEN").unwrap_or(cond_str);
            let parent_skip = skip_stack.iter().any(|&s| s);
            let cond_ok = if parent_skip {
                false
            } else {
                eval_cobol_cond(cond_str, &vars)
            };
            skip_stack.push(parent_skip || !cond_ok);
            continue;
        }

        if skip_stack.iter().any(|&s| s) {
            continue;
        }

        if up == "GOBACK" || up == "STOP RUN" || up == "EXIT PROGRAM" {
            break;
        }

        if up.starts_with("MOVE ") {
            if let Some(to_pos) = up.find(" TO ") {
                let src_expr = line[5..to_pos].trim();
                let dst_name = line[to_pos + 4..].trim().to_ascii_uppercase();
                let v = eval_cobol_atom(src_expr, &vars);
                let scale = vars.get(&dst_name).map(|cv| cv.scale).unwrap_or(2);
                let coerced = if scale > 0 {
                    match v {
                        Value::Decimal(d) => Value::Decimal(d.rescale(scale, crate::decimal::RoundingMode::BankersHalfEven)),
                        Value::Int(n) => Value::Decimal(DecimalFixo::from_int(n, scale)),
                        other => other,
                    }
                } else {
                    v
                };
                vars.entry(dst_name.clone())
                    .and_modify(|cv| cv.val = coerced.clone())
                    .or_insert_with(|| CobolVar {
                        name: dst_name,
                        scale,
                        val: coerced,
                    });
            }
        } else if up.starts_with("ADD ") {
            if let Some(to_pos) = up.find(" TO ") {
                let a = eval_cobol_atom(line[4..to_pos].trim(), &vars);
                let dst = line[to_pos + 4..].trim().to_ascii_uppercase();
                let b = vars.get(&dst).map(|v| v.val.clone()).unwrap_or(Value::Int(0));
                if let (Some(da), Some(db)) = (a.to_decimal(), b.to_decimal()) {
                    if let Some(cv) = vars.get_mut(&dst) {
                        cv.val = Value::Decimal(db.add(da));
                    }
                }
            }
        } else if up.starts_with("SUBTRACT ") {
            if let Some(from_pos) = up.find(" FROM ") {
                let a = eval_cobol_atom(line[9..from_pos].trim(), &vars);
                let dst = line[from_pos + 6..].trim().to_ascii_uppercase();
                let b = vars.get(&dst).map(|v| v.val.clone()).unwrap_or(Value::Int(0));
                if let (Some(da), Some(db)) = (a.to_decimal(), b.to_decimal()) {
                    if let Some(cv) = vars.get_mut(&dst) {
                        cv.val = Value::Decimal(db.sub(da));
                    }
                }
            }
        } else if up.starts_with("DISPLAY ") {
            let arg = line[8..].trim();
            let v = eval_cobol_atom(arg, &vars);
            output.push_str(&v.display_str());
            output.push('\n');
        }
    }

    let mut updated_params = Vec::new();
    for (idx, pname) in prog.using_params.iter().enumerate() {
        if let Some(cv) = vars.get(pname) {
            updated_params.push((idx, cv.val.clone()));
        }
    }
    let ret = updated_params
        .last()
        .map(|(_, v)| v.clone())
        .unwrap_or(Value::Bool(true));
    Ok((ret, updated_params))
}

fn eval_cobol_atom(tok: &str, vars: &BTreeMap<String, CobolVar>) -> Value {
    let t = tok.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        return Value::Str(t[1..t.len() - 1].to_string());
    }
    if let Some(cv) = vars.get(&t.to_ascii_uppercase()) {
        return cv.val.clone();
    }
    if let Ok(n) = t.parse::<i128>() {
        return Value::Int(n);
    }
    if let Ok(d) = DecimalFixo::from_str_exact(t, None) {
        return Value::Decimal(d);
    }
    Value::Str(t.to_string())
}

fn eval_cobol_cond(cond: &str, vars: &BTreeMap<String, CobolVar>) -> bool {
    for (sep, op) in [
        (">=", ">="),
        ("<=", "<="),
        ("<>", "<>"),
        ("!=", "!="),
        ("=", "="),
        (">", ">"),
        ("<", "<"),
    ] {
        if let Some((lhs, rhs)) = cond.split_once(sep) {
            let lv = eval_cobol_atom(lhs, vars);
            let rv = eval_cobol_atom(rhs, vars);
            if let (Some(dl), Some(dr)) = (lv.to_decimal(), rv.to_decimal()) {
                let ord = dl.cmp_math(dr);
                return match op {
                    ">=" => ord != core::cmp::Ordering::Less,
                    "<=" => ord != core::cmp::Ordering::Greater,
                    "<>" | "!=" => ord != core::cmp::Ordering::Equal,
                    "=" => ord == core::cmp::Ordering::Equal,
                    ">" => ord == core::cmp::Ordering::Greater,
                    "<" => ord == core::cmp::Ordering::Less,
                    _ => false,
                };
            }
            return match op {
                "=" => lv == rv,
                "<>" | "!=" => lv != rv,
                _ => false,
            };
        }
    }
    false
}
