//! Dialect detection (`lang ptbr` / `lang enus`) and strict keyword purity checks.

use alloc::format;
use alloc::string::String;

use crate::lexer::{Span, Tok};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Auto,
    PtBr,
    EnUs,
}

/// Inspects leading `lang <dialect>` / `LINGUAGEM` / `LANGUAGE` pragma.
/// Replaces the pragma line with a blank line to preserve line numbers.
pub fn extract_dialect_pragma(src: &str) -> Result<(Dialect, String), String> {
    let mut out_lines = alloc::vec::Vec::new();
    let mut dialect = Dialect::Auto;
    let mut checked = false;

    for (idx, line) in src.lines().enumerate() {
        let trimmed = line.trim();
        if !checked && !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with("//") {
            checked = true;
            let low = trimmed.to_ascii_lowercase();
            if let Some(arg) = low.strip_prefix("lang ") {
                let d = arg.trim().trim_matches('"');
                match d {
                    "ptbr" | "pt-br" | "pt_br" => {
                        dialect = Dialect::PtBr;
                        out_lines.push("");
                        continue;
                    }
                    "enus" | "en-us" | "en_us" => {
                        dialect = Dialect::EnUs;
                        out_lines.push("");
                        continue;
                    }
                    _ => {
                        return Err(format!(
                            "[Erro Sintático][Linha {}:1] Idioma ou dialeto não reconhecido: '{}'.",
                            idx + 1,
                            arg.trim()
                        ));
                    }
                }
            }
        }
        out_lines.push(line);
    }

    Ok((dialect, out_lines.join("\n")))
}

fn is_exclusive_en_us(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "PROGRAM"
            | "ARCHITECTURE_METADATA"
            | "METADATA"
            | "STRUCTURE"
            | "BUSINESS_RULE"
            | "RULE"
            | "PROCEDURE"
            | "FUNCTION"
            | "OPERATION"
            | "VARIABLE"
            | "END_PROGRAM"
            | "END_METADATA"
            | "END_STRUCTURE"
            | "END_ENUM"
            | "END_BUSINESS_RULE"
            | "END_RULE"
            | "END_FUNCTION"
            | "END_OPERATION"
            | "END_IF"
            | "END_WHILE"
            | "END_FOR"
            | "END_MEMORY_BLOCK"
            | "END_TRY"
            | "END_MATCH"
            | "END"
            | "IF"
            | "ELSE"
            | "WHILE"
            | "RETURN"
            | "DISPLAY"
            | "REQUIRES"
            | "ENSURES"
            | "INVARIANT"
            | "INPUT_CONTRACT"
            | "END_INPUT_CONTRACT"
            | "OUTPUT_CONTRACT"
            | "END_OUTPUT_CONTRACT"
            | "TRUE"
            | "FALSE"
            | "NULL"
            | "AND"
            | "OR"
            | "NOT"
            | "CREATE"
            | "COBOL_BLOCK"
            | "END_COBOL_BLOCK"
            | "IMPORT_COPYBOOK"
            | "FAIL_WITH"
            | "MATCH_RESULT"
            | "SUCCESS"
            | "ERROR"
    )
}

fn is_exclusive_pt_br(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "PROGRAMA"
            | "METADADOS_ARQUITETURA"
            | "METADADOS"
            | "ESTRUTURA"
            | "ENUMERACAO"
            | "REGRA_NEGOCIO"
            | "REGRA"
            | "PROCEDIMENTO"
            | "FUNCAO"
            | "OPERACAO"
            | "VARIAVEL"
            | "FIM_PROGRAMA"
            | "FIM_METADADOS"
            | "FIM_ESTRUTURA"
            | "FIM_ENUMERACAO"
            | "FIM_REGRA_NEGOCIO"
            | "FIM_REGRA"
            | "FIM_FUNCAO"
            | "FIM_OPERACAO"
            | "FIM_SE"
            | "FIM_ENQUANTO"
            | "FIM_PARA"
            | "FIM_BLOCO_MEMORIA"
            | "FIM_TENTE"
            | "FIM_ESCOLHA"
            | "FIM_CASO"
            | "FIM"
            | "SE"
            | "SENAO"
            | "ENQUANTO"
            | "PARA"
            | "RETORNE"
            | "RETORNAR"
            | "EXIBA"
            | "EXIGE"
            | "GARANTE"
            | "INVARIANTE"
            | "CONTRATO_ENTRADA"
            | "FIM_CONTRATO_ENTRADA"
            | "CONTRATO_SAIDA"
            | "FIM_CONTRATO_SAIDA"
            | "VERDADEIRO"
            | "FALSO"
            | "NULO"
            | "NAO"
            | "CRIAR"
            | "BLOCO_COBOL"
            | "FIM_BLOCO_COBOL"
            | "IMPORTAR_COPYBOOK"
            | "FALHAR_COM"
            | "CASO_RESULTADO"
            | "SUCESSO"
            | "FALHA"
            | "ERRO"
    )
}

pub fn validate_dialect_tokens(dialect: Dialect, spans: &[Span]) -> Result<(), String> {
    if dialect == Dialect::Auto {
        return Ok(());
    }
    for sp in spans {
        if let Tok::Ident(ref w) = sp.tok {
            match dialect {
                Dialect::PtBr => {
                    if is_exclusive_en_us(w) {
                        return Err(format!(
                            "[Erro Sintático][Linha {}:1] Palavra-chave '{}' pertence ao dialeto [en-US], incompatível com 'lang ptbr'.",
                            sp.line, w
                        ));
                    }
                }
                Dialect::EnUs => {
                    if is_exclusive_pt_br(w) {
                        return Err(format!(
                            "[Erro Sintático][Linha {}:1] Palavra-chave '{}' pertence ao dialeto [pt-BR], incompatível com 'lang enus'.",
                            sp.line, w
                        ));
                    }
                }
                Dialect::Auto => {}
            }
        }
    }
    Ok(())
}
