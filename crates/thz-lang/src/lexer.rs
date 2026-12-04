//! Case-insensitive THZ-LANG lexer and line syntax highlighter.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    ArrowAssign, // <-
    ColonAssign, // :=
    Eq,          // =
    EqEq,        // ==
    Neq,         // != or <>
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    AndAnd,
    OrOr,
    Bang,
    Colon,
    Comma,
    Dot,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Newline,
}

#[derive(Clone, Debug)]
pub struct Span {
    pub tok: Tok,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightKind {
    Default,
    Comment,
    String,
    Number,
    Keyword,
    Contract,
    Type,
    Builtin,
}

pub fn tokenize(src: &str) -> Result<Vec<Span>, String> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut out = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\r' {
            i += 1;
            continue;
        }
        if b == b'\n' {
            out.push(Span { tok: Tok::Newline, line });
            line += 1;
            i += 1;
            continue;
        }
        if b == b' ' || b == b'\t' {
            i += 1;
            continue;
        }
        if b == b'#' || (b == b'/' && bytes.get(i + 1) == Some(&b'/')) {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            i += 1;
            let mut s = String::new();
            while i < bytes.len() && bytes[i] != quote {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        b'r' => s.push('\r'),
                        other => s.push(other as char),
                    }
                } else {
                    if bytes[i] == b'\n' {
                        line += 1;
                    }
                    s.push(bytes[i] as char);
                }
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            out.push(Span { tok: Tok::Str(s), line });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            let mut is_float = false;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
            if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).map(|c| c.is_ascii_digit()).unwrap_or(false) {
                is_float = true;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
            }
            let raw: String = src[start..i].chars().filter(|&c| c != '_').collect();
            if is_float {
                let v: f64 = raw.parse().map_err(|_| alloc::format!("invalid float at line {}", line))?;
                out.push(Span { tok: Tok::Float(v), line });
            } else {
                let v: i64 = raw.parse().map_err(|_| alloc::format!("invalid integer at line {}", line))?;
                out.push(Span { tok: Tok::Int(v), line });
            }
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &src[start..i];
            let tok = if word.eq_ignore_ascii_case("verdadeiro") || word.eq_ignore_ascii_case("true") {
                Tok::Bool(true)
            } else if word.eq_ignore_ascii_case("falso") || word.eq_ignore_ascii_case("false") {
                Tok::Bool(false)
            } else if word.eq_ignore_ascii_case("nulo") || word.eq_ignore_ascii_case("null") {
                Tok::Null
            } else {
                Tok::Ident(word.to_string())
            };
            out.push(Span { tok, line });
            continue;
        }

        // Two-char operators
        let next = bytes.get(i + 1).copied().unwrap_or(0);
        match (b, next) {
            (b'<', b'-') => { out.push(Span { tok: Tok::ArrowAssign, line }); i += 2; }
            (b':', b'=') => { out.push(Span { tok: Tok::ColonAssign, line }); i += 2; }
            (b'=', b'=') => { out.push(Span { tok: Tok::EqEq, line }); i += 2; }
            (b'!', b'=') | (b'<', b'>') => { out.push(Span { tok: Tok::Neq, line }); i += 2; }
            (b'<', b'=') => { out.push(Span { tok: Tok::Le, line }); i += 2; }
            (b'>', b'=') => { out.push(Span { tok: Tok::Ge, line }); i += 2; }
            (b'&', b'&') => { out.push(Span { tok: Tok::AndAnd, line }); i += 2; }
            (b'|', b'|') => { out.push(Span { tok: Tok::OrOr, line }); i += 2; }
            _ => {
                let tok = match b {
                    b'=' => Tok::Eq,
                    b'<' => Tok::Lt,
                    b'>' => Tok::Gt,
                    b'+' => Tok::Plus,
                    b'-' => Tok::Minus,
                    b'*' => Tok::Star,
                    b'/' => Tok::Slash,
                    b'%' => Tok::Percent,
                    b'!' => Tok::Bang,
                    b':' => Tok::Colon,
                    b',' => Tok::Comma,
                    b'.' => Tok::Dot,
                    b'(' => Tok::LParen,
                    b')' => Tok::RParen,
                    b'[' => Tok::LBracket,
                    b']' => Tok::RBracket,
                    _ => {
                        i += 1;
                        continue;
                    }
                };
                out.push(Span { tok, line });
                i += 1;
            }
        }
    }
    Ok(out)
}

/// Classify each character of a single source line for syntax highlighting in `thz-edit`.
pub fn classify_line_spans(line: &str) -> Vec<HighlightKind> {
    let chars: Vec<char> = line.chars().collect();
    let mut kinds = alloc::vec![HighlightKind::Default; chars.len()];
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '#' || (c == '/' && chars.get(i + 1) == Some(&'/')) {
            for k in &mut kinds[i..] {
                *k = HighlightKind::Comment;
            }
            break;
        }
        if c == '"' || c == '\'' {
            let q = c;
            kinds[i] = HighlightKind::String;
            i += 1;
            while i < chars.len() {
                kinds[i] = HighlightKind::String;
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    kinds[i] = HighlightKind::String;
                } else if chars[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if c.is_ascii_digit() {
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_') {
                kinds[i] = HighlightKind::Number;
                i += 1;
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            let mut word = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                word.push(chars[i]);
                i += 1;
            }
            let up = word.to_ascii_uppercase();
            let hk = match up.as_str() {
                "CONTRATO_ENTRADA" | "FIM_CONTRATO_ENTRADA" | "CONTRATO_SAIDA"
                | "FIM_CONTRATO_SAIDA" | "EXIGE" | "GARANTE" | "INVARIANT" | "REQUIRE"
                | "ENSURE" => HighlightKind::Contract,
                "TEXTO" | "LOGICO" | "INTEIRO" | "INTEIRO32" | "INTEIRO64" | "DECIMAL"
                | "BOOL" | "BOOLEAN" | "STRING" | "INT" | "FLOAT" | "VOID" | "VERDADEIRO"
                | "FALSO" | "NULO" => HighlightKind::Type,
                "THZIO" | "THZCONFIG" | "THZSECURITY" | "THZLOG" | "MATEMATICA" => {
                    HighlightKind::Builtin
                }
                "PROGRAMA" | "FIM_PROGRAMA" | "METADADOS_ARQUITETURA" | "FIM_METADADOS"
                | "ESTRUTURA" | "FIM_ESTRUTURA" | "REGRA_NEGOCIO" | "FIM_REGRA_NEGOCIO"
                | "OPERACAO" | "FIM_OPERACAO" | "FUNCAO" | "FIM_FUNCAO" | "PROCEDIMENTO"
                | "VARIAVEL" | "VAR" | "LET" | "CONST" | "INICIO" | "FIM" | "SE" | "ENTAO"
                | "SENAO" | "FIM_SE" | "ENQUANTO" | "FACA" | "FIM_ENQUANTO" | "PARA"
                | "DE" | "ATE" | "PASSO" | "FIM_PARA" | "USAR_BLOCO_MEMORIA"
                | "FIM_BLOCO_MEMORIA" | "RETORNE" | "RETORNA" | "RETURN" | "EXIBA"
                | "PRINT" | "CRIAR" | "E" | "OU" | "NAO" => HighlightKind::Keyword,
                _ => HighlightKind::Default,
            };
            for k in &mut kinds[start..i] {
                *k = hk;
            }
            continue;
        }
        i += 1;
    }
    kinds
}
