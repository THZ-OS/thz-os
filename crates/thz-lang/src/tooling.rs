//! THZ-LANG Tooling: Formatter (`thz fmt`), Governance Audit (`thz audit`),
//! and Markdown Documentation Generator (`thz doc`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{AssignTarget, Expr, ModuleKind, Program, Stmt, TypeSpec};

fn fmt_type(ty: &TypeSpec) -> String {
    match ty {
        TypeSpec::Inteiro => "INTEIRO".into(),
        TypeSpec::Decimal { prec, scale } => format!("DECIMAL({}, {})", prec, scale),
        TypeSpec::Monetario(c) => format!("MONETARIO({})", c),
        TypeSpec::Texto => "TEXTO".into(),
        TypeSpec::Logico => "LOGICO".into(),
        TypeSpec::Data => "DATA".into(),
        TypeSpec::DataHora => "DATA_HORA".into(),
        TypeSpec::Uuid => "UUID".into(),
        TypeSpec::Fatia(inner) => format!("FATIA[{}]", fmt_type(inner)),
        TypeSpec::Resultado(a, b) => format!("RESULTADO[{}, {}]", fmt_type(a), fmt_type(b)),
        TypeSpec::Named(n) => n.clone(),
        TypeSpec::Any => "QUALQUER".into(),
    }
}

fn fmt_expr(e: &Expr) -> String {
    match e {
        Expr::Int(n) => format!("{}", n),
        Expr::Decimal(s) => s.clone(),
        Expr::Str(s) => format!("\"{}\"", s),
        Expr::Bool(b) => if *b { "VERDADEIRO" } else { "FALSO" }.into(),
        Expr::Null => "NULO".into(),
        Expr::Ident(id) => id.clone(),
        Expr::Unary(op, inner) => match op {
            crate::ast::UnOp::Neg => format!("-{}", fmt_expr(inner)),
            crate::ast::UnOp::Not => format!("NAO ({})", fmt_expr(inner)),
        },
        Expr::Binary(op, l, r) => {
            let sym = match op {
                crate::ast::BinOp::Add => "+",
                crate::ast::BinOp::Sub => "-",
                crate::ast::BinOp::Mul => "*",
                crate::ast::BinOp::Div => "/",
                crate::ast::BinOp::Mod => "%",
                crate::ast::BinOp::Eq => "=",
                crate::ast::BinOp::Neq => "<>",
                crate::ast::BinOp::Lt => "<",
                crate::ast::BinOp::Le => "<=",
                crate::ast::BinOp::Gt => ">",
                crate::ast::BinOp::Ge => ">=",
                crate::ast::BinOp::And => "E",
                crate::ast::BinOp::Or => "OU",
            };
            format!("{} {} {}", fmt_expr(l), sym, fmt_expr(r))
        }
        Expr::Call { name, args } => {
            let a: Vec<String> = args.iter().map(fmt_expr).collect();
            format!("{}({})", name, a.join(", "))
        }
        Expr::MethodCall {
            target,
            method,
            args,
        } => {
            let a: Vec<String> = args.iter().map(fmt_expr).collect();
            format!("{}.{}({})", fmt_expr(target), method, a.join(", "))
        }
        Expr::FieldAccess { target, field } => format!("{}.{}", fmt_expr(target), field),
        Expr::Index { target, index } => format!("{}[{}]", fmt_expr(target), fmt_expr(index)),
        Expr::SliceLit(items) => {
            let a: Vec<String> = items.iter().map(fmt_expr).collect();
            format!("[{}]", a.join(", "))
        }
        Expr::CreateStruct {
            struct_name,
            fields,
        } => {
            let f: Vec<String> = fields
                .iter()
                .map(|(k, v)| match k {
                    Some(n) => format!("{}: {}", n, fmt_expr(v)),
                    None => fmt_expr(v),
                })
                .collect();
            format!("CRIAR {}({})", struct_name, f.join(", "))
        }
        Expr::ResultWrap { ok, inner } => {
            if *ok {
                format!("SUCESSO({})", fmt_expr(inner))
            } else {
                format!("FALHA({})", fmt_expr(inner))
            }
        }
        Expr::Query { source, .. } => format!("CONSULTAR DE {}", fmt_expr(source)),
    }
}

fn fmt_stmts(stmts: &[Stmt], indent: usize, legacy: bool, out: &mut String) {
    let pad = " ".repeat(indent);
    for st in stmts {
        match st {
            Stmt::VarDecl { name, ty, value } => {
                if legacy {
                    match ty {
                        Some(t) => out.push_str(&format!(
                            "{}VARIAVEL {} : {} <- {}\n",
                            pad,
                            name,
                            fmt_type(t),
                            fmt_expr(value)
                        )),
                        None => out.push_str(&format!("{}VARIAVEL {} <- {}\n", pad, name, fmt_expr(value))),
                    }
                } else {
                    match ty {
                        Some(t) => out.push_str(&format!(
                            "{}{}: {} := {}\n",
                            pad,
                            name,
                            fmt_type(t),
                            fmt_expr(value)
                        )),
                        None => out.push_str(&format!("{}{} := {}\n", pad, name, fmt_expr(value))),
                    }
                }
            }
            Stmt::Assign { target, value } => {
                let lhs = match target {
                    AssignTarget::Var(n) => n.clone(),
                    AssignTarget::Field(t, f) => format!("{}.{}", fmt_expr(t), f),
                    AssignTarget::Index(t, i) => format!("{}[{}]", fmt_expr(t), fmt_expr(i)),
                };
                if legacy {
                    out.push_str(&format!("{}{} <- {}\n", pad, lhs, fmt_expr(value)));
                } else {
                    out.push_str(&format!("{}{} = {}\n", pad, lhs, fmt_expr(value)));
                }
            }
            Stmt::Print(e) => {
                if legacy {
                    out.push_str(&format!("{}EXIBA {}\n", pad, fmt_expr(e)));
                } else {
                    out.push_str(&format!("{}exiba {}\n", pad, fmt_expr(e)));
                }
            }
            Stmt::Read(v) => out.push_str(&format!("{}LER {}\n", pad, v)),
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                if legacy {
                    out.push_str(&format!("{}SE {} ENTAO\n", pad, fmt_expr(cond)));
                    fmt_stmts(then_body, indent + 4, true, out);
                    if !else_body.is_empty() {
                        out.push_str(&format!("{}SENAO\n", pad));
                        fmt_stmts(else_body, indent + 4, true, out);
                    }
                    out.push_str(&format!("{}FIM_SE\n", pad));
                } else {
                    out.push_str(&format!("{}se {}:\n", pad, fmt_expr(cond)));
                    fmt_stmts(then_body, indent + 4, false, out);
                    if !else_body.is_empty() {
                        out.push_str(&format!("{}senao:\n", pad));
                        fmt_stmts(else_body, indent + 4, false, out);
                    }
                }
            }
            Stmt::While { cond, body } => {
                if legacy {
                    out.push_str(&format!("{}ENQUANTO {} FACA\n", pad, fmt_expr(cond)));
                    fmt_stmts(body, indent + 4, true, out);
                    out.push_str(&format!("{}FIM_ENQUANTO\n", pad));
                } else {
                    out.push_str(&format!("{}enquanto {}:\n", pad, fmt_expr(cond)));
                    fmt_stmts(body, indent + 4, false, out);
                }
            }
            Stmt::ForRange {
                var,
                start,
                end,
                step,
                body,
                ..
            } => {
                let step_str = step
                    .as_ref()
                    .map(|s| format!(" PASSO {}", fmt_expr(s)))
                    .unwrap_or_default();
                if legacy {
                    out.push_str(&format!(
                        "{}PARA {} DE {} ATE {}{} FACA\n",
                        pad,
                        var,
                        fmt_expr(start),
                        fmt_expr(end),
                        step_str
                    ));
                    fmt_stmts(body, indent + 4, true, out);
                    out.push_str(&format!("{}FIM_PARA\n", pad));
                } else {
                    out.push_str(&format!(
                        "{}para {} de {} ate {}{}:\n",
                        pad,
                        var,
                        fmt_expr(start),
                        fmt_expr(end),
                        step_str
                    ));
                    fmt_stmts(body, indent + 4, false, out);
                }
            }
            Stmt::ForEach { var, iter, body, .. } => {
                out.push_str(&format!(
                    "{}VETORIZAR_PARA {} EM {} PASSO_SIMD 8\n",
                    pad,
                    var,
                    fmt_expr(iter)
                ));
                fmt_stmts(body, indent + 4, legacy, out);
                out.push_str(&format!("{}FIM_PARA\n", pad));
            }
            Stmt::Arena { name, body, .. } => {
                out.push_str(&format!("{}USAR_BLOCO_MEMORIA {}\n", pad, name));
                fmt_stmts(body, indent + 4, legacy, out);
                out.push_str(&format!("{}FIM_BLOCO_MEMORIA\n", pad));
            }
            Stmt::Return(Some(e)) => {
                let kw = if legacy { "RETORNE" } else { "retorne" };
                out.push_str(&format!("{}{} {}\n", pad, kw, fmt_expr(e)));
            }
            Stmt::Return(None) => {
                out.push_str(&format!("{}{}\n", pad, if legacy { "RETORNE" } else { "retorne" }));
            }
            Stmt::Fail(e) => out.push_str(&format!("{}FALHAR_COM {}\n", pad, fmt_expr(e))),
            Stmt::Match { expr, .. } => {
                out.push_str(&format!("{}ESCOLHA {}\n{}FIM_ESCOLHA\n", pad, fmt_expr(expr), pad));
            }
            Stmt::TryCatch {
                try_body,
                err_var,
                catch_body,
            } => {
                out.push_str(&format!("{}TENTE\n", pad));
                fmt_stmts(try_body, indent + 4, legacy, out);
                out.push_str(&format!("{}CAPTURE {}\n", pad, err_var));
                fmt_stmts(catch_body, indent + 4, legacy, out);
                out.push_str(&format!("{}FIM_TENTE\n", pad));
            }
            Stmt::ExprStmt(e) => out.push_str(&format!("{}{}\n", pad, fmt_expr(e))),
        }
    }
}

pub fn format_program(prog: &Program, legacy: bool) -> String {
    let mut out = String::new();
    let hdr = match prog.kind {
        ModuleKind::Programa => if legacy { "PROGRAMA" } else { "programa" },
        ModuleKind::Biblioteca => if legacy { "BIBLIOTECA" } else { "biblioteca" },
        ModuleKind::Extensao => if legacy { "EXTENSAO" } else { "extensao" },
        ModuleKind::Ferramenta => if legacy { "FERRAMENTA" } else { "ferramenta" },
        ModuleKind::Teste => if legacy { "TESTE" } else { "teste" },
        ModuleKind::Tela => if legacy { "TELA" } else { "tela" },
        ModuleKind::PipelineDados => if legacy { "PIPELINE_DADOS" } else { "pipeline_dados" },
    };
    if legacy {
        out.push_str(&format!("{} {}\n\n", hdr, prog.name));
    } else {
        out.push_str(&format!("{} {}:\n", hdr, prog.name));
    }
    let base_ind = if legacy { 0 } else { 4 };
    let pad = " ".repeat(base_ind);
    for s in &prog.structs {
        if legacy {
            out.push_str(&format!("ESTRUTURA {}\n", s.name));
        } else {
            out.push_str(&format!("{}estrutura {}:\n", pad, s.name));
        }
        for (fname, fty) in &s.fields {
            out.push_str(&format!("{}    {} : {}\n", pad, fname, fmt_type(fty)));
        }
        if legacy {
            out.push_str("FIM_ESTRUTURA\n\n");
        }
    }
    for op in &prog.operations {
        let params: Vec<String> = op
            .params
            .iter()
            .map(|(n, t)| format!("{}: {}", n, fmt_type(t)))
            .collect();
        if legacy {
            out.push_str(&format!("OPERACAO {}({})\nINICIO\n", op.name, params.join(", ")));
            fmt_stmts(&op.body, 4, true, &mut out);
            out.push_str("FIM\n\n");
        } else {
            let ret = op
                .return_type
                .as_ref()
                .map(|t| format!(" -> {}", fmt_type(t)))
                .unwrap_or_default();
            out.push_str(&format!(
                "{}operacao {}({}){}:\n",
                pad,
                op.name,
                params.join(", "),
                ret
            ));
            fmt_stmts(&op.body, base_ind + 4, false, &mut out);
        }
    }
    if legacy {
        out.push_str("FIM_PROGRAMA\n");
    }
    out
}

pub fn audit_program(prog: &Program, json: bool) -> String {
    let total_invariants: usize = prog.structs.iter().map(|s| s.invariants.len()).sum();
    let total_contracts: usize = prog
        .operations
        .iter()
        .map(|o| o.requires.len() + o.ensures.len())
        .sum();
    if json {
        let rules_json: Vec<String> = prog
            .rules
            .iter()
            .map(|r| {
                format!(
                    "{{\"nome\":\"{}\",\"id\":\"{}\",\"requisito\":\"{}\",\"exige\":{},\"garante\":{}}}",
                    r.name,
                    r.rule_id.as_deref().unwrap_or(""),
                    r.req_trace.as_deref().unwrap_or(""),
                    r.requires.len(),
                    r.ensures.len()
                )
            })
            .collect();
        format!(
            "{{\"programa\":\"{}\",\"estruturas\":{},\"invariantes\":{},\"regras\":[{}],\"operacoes\":{},\"contratos\":{}}}\n",
            prog.name,
            prog.structs.len(),
            total_invariants,
            rules_json.join(","),
            prog.operations.len(),
            total_contracts
        )
    } else {
        let mut out = format!(
            "=== Auditoria de Governança THZ-LANG: {} ===\n\
             Estruturas: {} (invariantes: {})\n\
             Regras de Negócio: {} | Operações: {} | Cláusulas EXIGE/GARANTE: {}\n",
            prog.name,
            prog.structs.len(),
            total_invariants,
            prog.rules.len(),
            prog.operations.len(),
            total_contracts
        );
        if !prog.metadata.is_empty() {
            out.push_str("\n[Metadados]\n");
            for (k, v) in &prog.metadata {
                out.push_str(&format!("  {}: {}\n", k, v));
            }
        }
        if !prog.rules.is_empty() {
            out.push_str("\n[Rastreabilidade de Regras]\n");
            for r in &prog.rules {
                out.push_str(&format!(
                    "  - {} | ID={} | REQ={} | EXIGE={} | GARANTE={}\n",
                    r.name,
                    r.rule_id.as_deref().unwrap_or("-"),
                    r.req_trace.as_deref().unwrap_or("-"),
                    r.requires.len(),
                    r.ensures.len()
                ));
            }
        }
        out
    }
}

pub fn doc_program(prog: &Program) -> String {
    let mut out = format!("# Módulo `{}`\n\n", prog.name);
    if !prog.metadata.is_empty() {
        out.push_str("## Metadados de Arquitetura\n");
        for (k, v) in &prog.metadata {
            out.push_str(&format!("- **{}**: {}\n", k, v));
        }
        out.push('\n');
    }
    if !prog.structs.is_empty() {
        out.push_str("## Estruturas\n");
        for s in &prog.structs {
            out.push_str(&format!("### `{}`\n", s.name));
            for (fnm, fty) in &s.fields {
                out.push_str(&format!("- `{}`: `{}`\n", fnm, fmt_type(fty)));
            }
            out.push('\n');
        }
    }
    if !prog.operations.is_empty() {
        out.push_str("## Operações & Procedimentos\n");
        for op in &prog.operations {
            let ps: Vec<String> = op
                .params
                .iter()
                .map(|(n, t)| format!("{}: {}", n, fmt_type(t)))
                .collect();
            out.push_str(&format!("- `{}({})`\n", op.name, ps.join(", ")));
        }
    }
    out
}
