//! Lexer and syntax-highlight classifier for THZ-LANG (PT-BR, EN-US, Enxuta, COBOL blocks).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i128),
    Decimal(String),
    Str(String),
    CobolBlock(String),
    RustBlock(String),
    Assign,      // <-
    ColonAssign, // :=
    Arrow,       // ->
    FatArrow,    // =>
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,   // =
    EqEq, // ==
    Neq,  // != or <>
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Colon,
    Comma,
    Semi,
    Dot,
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

fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

fn is_ident_cont(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub fn tokenize(src: &str) -> Result<Vec<Span>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut line = 1usize;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '\r' {
            i += 1;
            continue;
        }
        if ch == '\n' {
            out.push(Span {
                tok: Tok::Newline,
                line,
            });
            line += 1;
            i += 1;
            continue;
        }
        if ch == ' ' || ch == '\t' {
            i += 1;
            continue;
        }
        if ch == '#' || (ch == '/' && chars.get(i + 1) == Some(&'/')) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }

        // String literal
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start_line = line;
            i += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let c = chars[i];
                if c == '\n' {
                    line += 1;
                }
                if c == '\\' && i + 1 < chars.len() {
                    let esc = chars[i + 1];
                    match esc {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        other => s.push(other),
                    }
                    i += 2;
                    continue;
                }
                if c == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                s.push(c);
                i += 1;
            }
            if !closed {
                return Err(format!("line {}: unterminated string literal", start_line));
            }
            out.push(Span {
                tok: Tok::Str(s),
                line: start_line,
            });
            continue;
        }

        // Number (Int or Decimal preserving exact digits)
        if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                i += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().filter(|&&c| c != '_').collect();
                out.push(Span {
                    tok: Tok::Decimal(raw),
                    line,
                });
            } else {
                let raw: String = chars[start..i].iter().filter(|&&c| c != '_').collect();
                let v: i128 = raw
                    .parse()
                    .map_err(|_| format!("line {}: invalid integer '{}'", line, raw))?;
                out.push(Span {
                    tok: Tok::Int(v),
                    line,
                });
            }
            continue;
        }

        // Two-char operators
        let next = chars.get(i + 1).copied();
        let tok2 = match (ch, next) {
            ('<', Some('-')) => Some(Tok::Assign),
            (':', Some('=')) => Some(Tok::ColonAssign),
            ('-', Some('>')) => Some(Tok::Arrow),
            ('=', Some('>')) => Some(Tok::FatArrow),
            ('<', Some('>')) | ('!', Some('=')) => Some(Tok::Neq),
            ('=', Some('=')) => Some(Tok::EqEq),
            ('<', Some('=')) => Some(Tok::Le),
            ('>', Some('=')) => Some(Tok::Ge),
            ('&', Some('&')) => Some(Tok::AndAnd),
            ('|', Some('|')) => Some(Tok::OrOr),
            _ => None,
        };
        if let Some(t) = tok2 {
            out.push(Span { tok: t, line });
            i += 2;
            continue;
        }

        // Single-char operators & delimiters
        let tok1 = match ch {
            '+' => Some(Tok::Plus),
            '-' => Some(Tok::Minus),
            '*' => Some(Tok::Star),
            '/' => Some(Tok::Slash),
            '%' => Some(Tok::Percent),
            '=' => Some(Tok::Eq),
            '<' => Some(Tok::Lt),
            '>' => Some(Tok::Gt),
            '!' => Some(Tok::Bang),
            '(' => Some(Tok::LParen),
            ')' => Some(Tok::RParen),
            '[' => Some(Tok::LBracket),
            ']' => Some(Tok::RBracket),
            '{' => Some(Tok::LBrace),
            '}' => Some(Tok::RBrace),
            ':' => Some(Tok::Colon),
            ',' => Some(Tok::Comma),
            ';' => Some(Tok::Semi),
            '.' => Some(Tok::Dot),
            _ => None,
        };
        if let Some(t) = tok1 {
            out.push(Span { tok: t, line });
            i += 1;
            continue;
        }

        // Identifier / keyword / embedded raw blocks
        if is_ident_start(ch) {
            let start = i;
            while i < chars.len() && is_ident_cont(chars[i]) {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let up = ident.to_ascii_uppercase();
            if up == "BLOCO_COBOL" || up == "COBOL_BLOCK" {
                let start_line = line;
                let end_markers = ["FIM_BLOCO_COBOL", "END_COBOL_BLOCK"];
                let (raw, new_i, new_line) = read_raw_block(&chars, i, line, &end_markers)?;
                i = new_i;
                line = new_line;
                out.push(Span {
                    tok: Tok::CobolBlock(raw),
                    line: start_line,
                });
                continue;
            }
            if up == "BLOCO_NATIVO_RUST" || up == "NATIVO_RUST" || up == "CODIGO_RUST" {
                let start_line = line;
                let end_markers = ["FIM_BLOCO_NATIVO", "FIM_NATIVO"];
                let (raw, new_i, new_line) = read_raw_block(&chars, i, line, &end_markers)?;
                i = new_i;
                line = new_line;
                out.push(Span {
                    tok: Tok::RustBlock(raw),
                    line: start_line,
                });
                continue;
            }
            out.push(Span {
                tok: Tok::Ident(ident),
                line,
            });
            continue;
        }

        return Err(format!("line {}: unexpected character '{}'", line, ch));
    }

    Ok(out)
}

fn read_raw_block(
    chars: &[char],
    mut i: usize,
    mut line: usize,
    end_markers: &[&str],
) -> Result<(String, usize, usize), String> {
    let start_line = line;
    let mut body = String::new();
    while i < chars.len() {
        // Check if current line starts with one of the end markers
        let mut line_end = i;
        while line_end < chars.len() && chars[line_end] != '\n' {
            line_end += 1;
        }
        let line_str: String = chars[i..line_end].iter().collect();
        let trimmed_up = line_str.trim().to_ascii_uppercase();
        if end_markers.iter().any(|m| trimmed_up == *m) {
            let next_i = if line_end < chars.len() {
                line += 1;
                line_end + 1
            } else {
                line_end
            };
            return Ok((body, next_i, line));
        }
        body.push_str(&line_str);
        if line_end < chars.len() {
            body.push('\n');
            line += 1;
            i = line_end + 1;
        } else {
            i = line_end;
        }
    }
    Err(format!(
        "line {}: unterminated embedded block (expected {:?})",
        start_line, end_markers
    ))
}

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
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            for k in &mut kinds[start..i.min(chars.len())] {
                *k = HighlightKind::String;
            }
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            for k in &mut kinds[start..i] {
                *k = HighlightKind::Number;
            }
            continue;
        }
        if is_ident_start(c) {
            let start = i;
            while i < chars.len() && is_ident_cont(chars[i]) {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            let up = w.to_ascii_uppercase();
            let kind = if matches!(
                up.as_str(),
                "EXIGE"
                    | "GARANTE"
                    | "INVARIANTE"
                    | "CONTRATO_ENTRADA"
                    | "FIM_CONTRATO_ENTRADA"
                    | "CONTRATO_SAIDA"
                    | "FIM_CONTRATO_SAIDA"
                    | "REQUIRES"
                    | "ENSURES"
                    | "INVARIANT"
                    | "INPUT_CONTRACT"
                    | "END_INPUT_CONTRACT"
                    | "OUTPUT_CONTRACT"
                    | "END_OUTPUT_CONTRACT"
                    | "IDEMPOTENTE"
                    | "CHAVE_IDEMPOTENCIA"
            ) {
                HighlightKind::Contract
            } else if matches!(
                up.as_str(),
                "INTEIRO"
                    | "INTEIRO8"
                    | "INTEIRO16"
                    | "INTEIRO32"
                    | "INTEIRO64"
                    | "NATURAL8"
                    | "NATURAL16"
                    | "NATURAL32"
                    | "NATURAL64"
                    | "DECIMAL"
                    | "MONETARIO"
                    | "TEXTO"
                    | "LOGICO"
                    | "DATA"
                    | "DATA_HORA"
                    | "UUID"
                    | "FATIA"
                    | "RESULTADO"
                    | "STRING"
                    | "BOOL"
                    | "BOOLEAN"
                    | "INT"
                    | "INTEGER"
                    | "TEXT"
            ) {
                HighlightKind::Type
            } else if matches!(
                up.as_str(),
                "PROGRAMA"
                    | "FIM_PROGRAMA"
                    | "PROGRAM"
                    | "END_PROGRAM"
                    | "METADADOS_ARQUITETURA"
                    | "METADADOS"
                    | "FIM_METADADOS"
                    | "METADATA"
                    | "ARCHITECTURE_METADATA"
                    | "END_METADATA"
                    | "ESTRUTURA"
                    | "FIM_ESTRUTURA"
                    | "STRUCTURE"
                    | "END_STRUCTURE"
                    | "ENUMERACAO"
                    | "FIM_ENUMERACAO"
                    | "ENUM"
                    | "END_ENUM"
                    | "REGRA_NEGOCIO"
                    | "REGRA"
                    | "FIM_REGRA_NEGOCIO"
                    | "FIM_REGRA"
                    | "BUSINESS_RULE"
                    | "RULE"
                    | "END_BUSINESS_RULE"
                    | "END_RULE"
                    | "OPERACAO"
                    | "OPERATION"
                    | "FUNCAO"
                    | "FIM_FUNCAO"
                    | "FUNCTION"
                    | "END_FUNCTION"
                    | "PROCEDIMENTO"
                    | "PROCEDURE"
                    | "VARIAVEL"
                    | "VARIABLE"
                    | "INICIO"
                    | "FIM"
                    | "START"
                    | "BEGIN"
                    | "END"
                    | "SE"
                    | "ENTAO"
                    | "SENAO"
                    | "FIM_SE"
                    | "IF"
                    | "THEN"
                    | "ELSE"
                    | "END_IF"
                    | "ENQUANTO"
                    | "FACA"
                    | "FIM_ENQUANTO"
                    | "WHILE"
                    | "DO"
                    | "END_WHILE"
                    | "PARA"
                    | "DE"
                    | "ATE"
                    | "PASSO"
                    | "FIM_PARA"
                    | "VETORIZAR_PARA"
                    | "PASSO_SIMD"
                    | "FIM_VETORIZAR"
                    | "FOR"
                    | "FROM"
                    | "TO"
                    | "STEP"
                    | "END_FOR"
                    | "RETORNE"
                    | "RETORNAR"
                    | "RETURN"
                    | "FALHAR_COM"
                    | "FAIL_WITH"
                    | "EXIBA"
                    | "PRINT"
                    | "DISPLAY"
                    | "LER"
                    | "READ"
                    | "CRIAR"
                    | "CREATE"
                    | "USAR_BLOCO_MEMORIA"
                    | "FIM_BLOCO_MEMORIA"
                    | "CONSULTAR"
                    | "ONDE"
                    | "ORDENAR_POR"
                    | "AGRUPAR_POR"
                    | "PULAR"
                    | "LIMITE"
                    | "ESCOLHA"
                    | "CASO_RESULTADO"
                    | "CASO"
                    | "FIM_ESCOLHA"
                    | "FIM_CASO"
                    | "TENTE"
                    | "CAPTURE"
                    | "FIM_TENTE"
                    | "BLOCO_COBOL"
                    | "FIM_BLOCO_COBOL"
                    | "IMPORTAR"
                    | "IMPORTAR_COPYBOOK"
                    | "VERDADEIRO"
                    | "FALSO"
                    | "NULO"
                    | "TRUE"
                    | "FALSE"
                    | "NULL"
                    | "E"
                    | "OU"
                    | "NAO"
                    | "AND"
                    | "OR"
                    | "NOT"
                    | "LANG"
            ) {
                HighlightKind::Keyword
            } else if matches!(
                up.as_str(),
                "TEXTO"
                    | "MATEMATICA"
                    | "DATA"
                    | "FATIA"
                    | "COLECAO"
                    | "ARQUIVO"
                    | "DIRETORIO"
                    | "CONFIG"
                    | "SEGURANCA"
                    | "DADOS"
                    | "BRASIL"
                    | "ESTATISTICA"
                    | "DAX"
                    | "PLANILHA"
                    | "BANCO"
                    | "MENSAGERIA"
                    | "LOG"
                    | "COBOL"
                    | "NATIVO"
                    | "VERSAO"
                    | "THZIO"
                    | "THZSECURITY"
                    | "THZCONFIG"
            ) {
                HighlightKind::Builtin
            } else {
                HighlightKind::Default
            };
            for k in &mut kinds[start..i] {
                *k = kind;
            }
            continue;
        }
        i += 1;
    }
    kinds
}
