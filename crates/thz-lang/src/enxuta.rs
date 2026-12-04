//! `SintaxeEnxuta`: Desugarizes THZ-LANG 4 indentation-based syntax (`:`, `:=`,
//! `->`, `f"..."`, top-level scripts, `val`/`var`/`let`/`record`/`print`) into
//! structural AST-compatible THZ-LANG source (`PROGRAMA ... FIM_PROGRAMA`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone)]
struct BlockFrame {
    indent: usize,
    kind: &'static str,
    closer: &'static str,
}

pub fn strip_bom(src: &str) -> &str {
    src.strip_prefix('\u{FEFF}').unwrap_or(src)
}

fn strip_strings(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut in_str = false;
    let mut quote = '"';
    let mut esc = false;
    for ch in src.chars() {
        if esc {
            esc = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                esc = true;
            } else if ch == quote {
                in_str = false;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_str = true;
            quote = ch;
            continue;
        }
        out.push(ch);
    }
    out
}

pub fn has_module_header(src: &str) -> bool {
    src.lines().any(|l| {
        let s = l.trim().to_ascii_lowercase();
        s.starts_with("programa ")
            || s.starts_with("program ")
            || s.starts_with("biblioteca ")
            || s.starts_with("library ")
            || s.starts_with("extensao ")
            || s.starts_with("extension ")
            || s.starts_with("teste ")
            || s.starts_with("test ")
            || s.starts_with("tela ")
            || s.starts_with("screen ")
            || s.starts_with("ferramenta ")
            || s.starts_with("tool ")
            || s.starts_with("pipeline_dados ")
            || s.starts_with("data_pipeline ")
    })
}

fn is_enxuta_block_header(line_trimmed: &str) -> bool {
    let Some(first) = line_trimmed.chars().next() else {
        return false;
    };
    if !first.is_lowercase() || !line_trimmed.trim_end().ends_with(':') {
        return false;
    }
    let low = line_trimmed.to_ascii_lowercase();
    let prefixes = [
        "programa ",
        "biblioteca ",
        "extensao ",
        "pipeline_dados ",
        "ferramenta ",
        "teste ",
        "tela ",
        "estrutura ",
        "enumeracao ",
        "regra ",
        "regra_negocio ",
        "funcao ",
        "função ",
        "operacao ",
        "procedimento ",
        "se ",
        "senao:",
        "senão:",
        "enquanto ",
        "para ",
        "metadados:",
        "metadados_arquitetura:",
        "tente:",
        "capture ",
        "escolha ",
        "caso ",
        "usar_bloco_memoria ",
        "vetorizar_para ",
    ];
    prefixes.iter().any(|p| low.starts_with(p))
}

pub fn detect_enxuta(src: &str) -> bool {
    if src.trim().is_empty() {
        return false;
    }
    let no_str = strip_strings(src);
    if no_str.contains('{') || no_str.contains('}') {
        return false;
    }
    let has_mod = has_module_header(src);
    src.lines().any(|line| {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("//") {
            return false;
        }
        let low = t.to_ascii_lowercase();
        is_enxuta_block_header(t)
            || t.contains(":=")
            || low.starts_with("val ")
            || low.starts_with("var ")
            || low.starts_with("let ")
            || low.starts_with("record ")
            || low.starts_with("print(")
            || low.starts_with("println(")
            || !has_mod
    })
}

fn has_enxuta_headers(src: &str) -> bool {
    src.lines().any(|l| is_enxuta_block_header(l.trim()))
}

pub fn validate_indentation(src: &str) -> Result<(), String> {
    if !has_enxuta_headers(src) {
        return Ok(());
    }
    let mut prev_indent: Option<usize> = None;
    let mut prev_line_no = 0usize;
    let mut prev_opened = false;

    for (idx, line) in src.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        let prefix = &line[..line.len() - trimmed.len()];
        if prefix.contains('\t') {
            return Err(format!(
                "[Erro Sintático][Linha {}:1] A sintaxe enxuta exige espaços; substitua a tabulação por 4 espaços.",
                idx + 1
            ));
        }
        let indent = prefix.len();
        if indent % 4 != 0 {
            return Err(format!(
                "[Erro Sintático][Linha {}:1] Recuo inválido: use múltiplos de 4 espaços.",
                idx + 1
            ));
        }
        if prev_indent.is_none() && indent != 0 {
            return Err(format!(
                "[Erro Sintático][Linha {}:1] A declaração do módulo deve começar na coluna 1.",
                idx + 1
            ));
        }
        if let Some(pi) = prev_indent {
            if prev_opened && indent <= pi {
                return Err(format!(
                    "[Erro Sintático][Linha {}:1] O bloco aberto na linha {} precisa de conteúdo indentado.",
                    idx + 1,
                    prev_line_no
                ));
            }
            if prev_opened && indent != pi + 4 {
                return Err(format!(
                    "[Erro Sintático][Linha {}:1] Use exatamente 4 espaços para entrar no bloco aberto na linha {}.",
                    idx + 1,
                    prev_line_no
                ));
            }
            if !prev_opened && indent > pi {
                return Err(format!(
                    "[Erro Sintático][Linha {}:1] Recuo inesperado: a linha anterior não abre um bloco com ':'.",
                    idx + 1
                ));
            }
        }
        prev_indent = Some(indent);
        prev_line_no = idx + 1;
        prev_opened = trimmed.trim_end().ends_with(':');
    }
    Ok(())
}

fn desugar_interpolation(line: &str) -> String {
    if !line.contains("f\"") && !line.contains("F\"") && !line.contains("$\"") {
        return line.to_string();
    }
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len() + 16);
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 1 < bytes.len()
            && (bytes[i] == b'f' || bytes[i] == b'F' || bytes[i] == b'$')
            && bytes[i + 1] == b'"'
        {
            i += 2;
            let mut content = String::new();
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    content.push(bytes[i] as char);
                    content.push(bytes[i + 1] as char);
                    i += 2;
                } else {
                    content.push(bytes[i] as char);
                    i += 1;
                }
            }
            if i < bytes.len() {
                i += 1;
            }
            let expanded = expand_braces(&content);
            out.push_str(&expanded);
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn expand_braces(content: &str) -> String {
    let mut parts = Vec::new();
    let mut pos = 0usize;
    while let Some(open_rel) = content[pos..].find('{') {
        let open = pos + open_rel;
        if let Some(close_rel) = content[open + 1..].find('}') {
            let close = open + 1 + close_rel;
            if open > pos {
                parts.push(format!("\"{}\"", &content[pos..open]));
            }
            parts.push(format!("({})", content[open + 1..close].trim()));
            pos = close + 1;
        } else {
            break;
        }
    }
    if pos < content.len() {
        parts.push(format!("\"{}\"", &content[pos..]));
    }
    if parts.is_empty() {
        "\"\"".to_string()
    } else {
        parts.join(" + ")
    }
}

fn canonical_type(t: &str) -> String {
    let s = t.trim();
    match s.to_ascii_lowercase().as_str() {
        "texto" | "string" | "str" => "TEXTO".into(),
        "inteiro" | "int" => "INTEIRO".into(),
        "inteiro32" => "INTEIRO32".into(),
        "inteiro64" => "INTEIRO64".into(),
        "logico" | "bool" | "boolean" => "LOGICO".into(),
        "decimal" => "DECIMAL".into(),
        "monetario" => "MONETARIO".into(),
        "data" => "DATA".into(),
        "data_hora" => "DATA_HORA".into(),
        _ => s.to_string(),
    }
}

fn strip_trailing_colon(s: &str) -> &str {
    s.trim().strip_suffix(':').unwrap_or(s.trim()).trim()
}

fn convert_line(raw: &str, indent: usize, blocks: &mut Vec<BlockFrame>) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
        return raw.to_string();
    }
    let texto = desugar_interpolation(trimmed);
    let low = texto.to_ascii_lowercase();

    // print(...) / println(...)
    if let Some(rest) = low.strip_prefix("println(").or_else(|| low.strip_prefix("print(")) {
        let offset = texto.len() - rest.len();
        let inner = texto[offset..].trim().trim_end_matches(';').trim();
        if let Some(body) = inner.strip_suffix(')') {
            return format!("EXIBA {}", body.trim());
        }
    }

    // val / var / let
    for kw in ["val ", "var ", "let mut ", "let "] {
        if low.starts_with(kw) {
            let rest = texto[kw.len()..].trim();
            if let Some((lhs, rhs)) = rest.split_once('=') {
                if !rhs.starts_with('=') {
                    if let Some((vname, vty)) = lhs.split_once(':') {
                        return format!(
                            "VARIAVEL {} : {} <- {}",
                            vname.trim(),
                            canonical_type(vty),
                            rhs.trim()
                        );
                    }
                    return format!("VARIAVEL {} <- {}", lhs.trim(), rhs.trim());
                }
            }
        }
    }

    // funcao name(...) -> Ret:
    if (low.starts_with("funcao ") || low.starts_with("função ")) && texto.ends_with(':') {
        let body = texto.split_once(' ').map(|(_, b)| b).unwrap_or("");
        if let Some((sig, ret)) = body.strip_suffix(':').unwrap_or(body).rsplit_once("->") {
            blocks.push(BlockFrame {
                indent,
                kind: "FUNCAO",
                closer: "FIM_FUNCAO",
            });
            return format!("FUNCAO {} : {} INICIO", sig.trim(), canonical_type(ret));
        }
    }

    // operacao name(...) -> Ret:
    if low.starts_with("operacao ") && texto.ends_with(':') {
        let body = texto[9..].trim();
        if let Some((sig, ret)) = body.strip_suffix(':').unwrap_or(body).rsplit_once("->") {
            blocks.push(BlockFrame {
                indent,
                kind: "OPERACAO",
                closer: "FIM",
            });
            return format!("OPERACAO {} : {} INICIO", sig.trim(), canonical_type(ret));
        }
    }

    if texto.ends_with(':') {
        let headers: [(&str, &str, &str); 14] = [
            ("programa ", "PROGRAMA", "FIM_PROGRAMA"),
            ("biblioteca ", "BIBLIOTECA", "FIM_BIBLIOTECA"),
            ("extensao ", "EXTENSAO", "FIM_EXTENSAO"),
            ("pipeline_dados ", "PIPELINE_DADOS", "FIM_PIPELINE"),
            ("ferramenta ", "FERRAMENTA", "FIM_FERRAMENTA"),
            ("teste ", "TESTE", "FIM_TESTE"),
            ("tela ", "TELA", "FIM_TELA"),
            ("estrutura ", "ESTRUTURA", "FIM_ESTRUTURA"),
            ("enumeracao ", "ENUMERACAO", "FIM_ENUMERACAO"),
            ("regra_negocio ", "REGRA_NEGOCIO", "FIM_REGRA_NEGOCIO"),
            ("regra ", "REGRA_NEGOCIO", "FIM_REGRA_NEGOCIO"),
            ("enquanto ", "ENQUANTO", "FIM_ENQUANTO"),
            ("para ", "PARA", "FIM_PARA"),
            ("usar_bloco_memoria ", "USAR_BLOCO_MEMORIA", "FIM_BLOCO_MEMORIA"),
        ];
        for (pref, canon, closer) in headers {
            if low.starts_with(pref) {
                blocks.push(BlockFrame {
                    indent,
                    kind: canon,
                    closer,
                });
                let rest = strip_trailing_colon(&texto[pref.len()..]);
                return format!("{} {}", canon, rest);
            }
        }
        if low == "metadados:" || low == "metadados_arquitetura:" {
            blocks.push(BlockFrame {
                indent,
                kind: "METADADOS",
                closer: "FIM_METADADOS",
            });
            return "METADADOS_ARQUITETURA".into();
        }
        if low.starts_with("procedimento ") {
            blocks.push(BlockFrame {
                indent,
                kind: "PROCEDIMENTO",
                closer: "FIM",
            });
            let rest = strip_trailing_colon(&texto[13..]);
            return format!("PROCEDIMENTO {} INICIO", rest);
        }
        if low.starts_with("se ") {
            blocks.push(BlockFrame {
                indent,
                kind: "SE",
                closer: "FIM_SE",
            });
            let rest = strip_trailing_colon(&texto[3..]);
            return format!("SE {} ENTAO", rest);
        }
        if low == "senao:" || low == "senão:" {
            return "SENAO".into();
        }
        if low == "tente:" {
            blocks.push(BlockFrame {
                indent,
                kind: "TENTE",
                closer: "FIM_TENTE",
            });
            return "TENTE".into();
        }
        if low.starts_with("capture ") {
            let rest = strip_trailing_colon(&texto[8..]);
            return format!("CAPTURE {}", rest);
        }
    }

    // x : Type := expr  or  x := expr
    if let Some((lhs, rhs)) = texto.split_once(":=") {
        if let Some((vname, vty)) = lhs.split_once(':') {
            return format!(
                "VARIAVEL {} : {} <- {}",
                vname.trim(),
                canonical_type(vty),
                rhs.trim()
            );
        }
        return format!("VARIAVEL {} <- {}", lhs.trim(), rhs.trim());
    }

    // lhs = expr (single '=' assignment, not '==' or '<=' or '>=' or '!=')
    if let Some(eq_pos) = texto.find('=') {
        let prev = if eq_pos > 0 { texto.as_bytes()[eq_pos - 1] } else { 0 };
        let next = texto.as_bytes().get(eq_pos + 1).copied().unwrap_or(0);
        if next != b'='
            && prev != b'<'
            && prev != b'>'
            && prev != b'!'
            && prev != b':'
            && !low.starts_with("se ")
            && !low.starts_with("enquanto ")
            && !low.starts_with("exige ")
            && !low.starts_with("garante ")
            && !low.starts_with("invariante ")
        {
            let lhs = texto[..eq_pos].trim();
            if !lhs.is_empty()
                && lhs
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '[' || c == ']')
            {
                let rhs = texto[eq_pos + 1..].trim();
                return format!("{} <- {}", lhs, rhs);
            }
        }
    }

    texto
}

fn wrap_top_level(normalized: &str) -> String {
    let mut defs = Vec::new();
    let mut main_stmts = Vec::new();
    let mut in_def = false;

    for line in normalized.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let up = t.to_ascii_uppercase();
        if up.starts_with("IMPORTAR ") || up.starts_with("IMPORTAR_COPYBOOK ") {
            defs.push(line.to_string());
            continue;
        }
        if up.starts_with("ESTRUTURA ")
            || up.starts_with("ENUMERACAO ")
            || up.starts_with("FUNCAO ")
            || up.starts_with("OPERACAO ")
            || up.starts_with("PROCEDIMENTO ")
            || up.starts_with("REGRA_NEGOCIO ")
            || up.starts_with("METADADOS_ARQUITETURA")
            || up.starts_with("BLOCO_COBOL")
        {
            in_def = true;
            defs.push(line.to_string());
            if up.ends_with("FIM_ESTRUTURA")
                || up.ends_with("FIM_ENUMERACAO")
                || up.ends_with("FIM_FUNCAO")
                || up.ends_with("FIM_REGRA_NEGOCIO")
                || up.ends_with("FIM_METADADOS")
                || up.ends_with("FIM_BLOCO_COBOL")
            {
                in_def = false;
            }
            continue;
        }
        if in_def {
            defs.push(line.to_string());
            if up == "FIM_ESTRUTURA"
                || up == "FIM_ENUMERACAO"
                || up == "FIM_FUNCAO"
                || up == "FIM_REGRA_NEGOCIO"
                || up == "FIM_METADADOS"
                || up == "FIM_BLOCO_COBOL"
                || up == "FIM"
            {
                in_def = false;
            }
            continue;
        }
        main_stmts.push(format!("    {}", t));
    }

    let mut out = String::from("PROGRAMA ScriptAutoExec\n");
    for d in defs {
        out.push_str(&d);
        out.push('\n');
    }
    if !main_stmts.is_empty() {
        out.push_str("PROCEDIMENTO Principal()\nINICIO\n");
        for s in main_stmts {
            out.push_str(&s);
            out.push('\n');
        }
        out.push_str("FIM\n");
    }
    out.push_str("FIM_PROGRAMA\n");
    out
}

pub fn normalize_if_needed(src: &str) -> Result<String, String> {
    let clean = strip_bom(src);
    if !detect_enxuta(clean) {
        return Ok(clean.to_string());
    }
    validate_indentation(clean)?;

    let lines: Vec<&str> = clean.lines().collect();
    let mut out = String::with_capacity(clean.len() + 128);
    let mut blocks: Vec<BlockFrame> = Vec::new();

    for (idx, &orig) in lines.iter().enumerate() {
        let stripped = orig.trim_start();
        let indent = orig.len() - stripped.len();
        let low = stripped.to_ascii_lowercase();
        let empty = stripped.is_empty() || stripped.starts_with('#') || stripped.starts_with("//");
        let is_senao = low == "senao:" || low == "senão:";
        let is_cont = is_senao || low.starts_with("capture ");

        let mut prefix = String::new();
        if !empty {
            while let Some(top) = blocks.last() {
                if indent <= top.indent {
                    let keep_for_cont = is_cont
                        && indent == top.indent
                        && ((top.kind == "SE" && is_senao)
                            || (top.kind == "TENTE" && low.starts_with("capture ")));
                    if keep_for_cont {
                        break;
                    }
                    let popped = blocks.pop().unwrap();
                    prefix.push_str(popped.closer);
                    prefix.push(' ');
                } else {
                    break;
                }
            }
        }

        let converted = convert_line(stripped, indent, &mut blocks);
        for _ in 0..indent {
            out.push(' ');
        }
        out.push_str(&prefix);
        out.push_str(&converted);
        if idx + 1 < lines.len() {
            out.push('\n');
        }
    }

    if !blocks.is_empty() {
        out.push('\n');
        while let Some(b) = blocks.pop() {
            out.push_str(b.closer);
            out.push(' ');
        }
    }

    if !has_module_header(&out) {
        Ok(wrap_top_level(&out))
    } else {
        Ok(out)
    }
}
