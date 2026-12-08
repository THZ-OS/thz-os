#![cfg_attr(not(test), no_std)]

//! `thz-lang`: Pure-Rust `no_std` compiler, dual-syntax desugarizer, and execution
//! engine for THZ-LANG (v2.4 / v3.0 / v4 Enxuta & Dual-Dialect PT-BR/EN-US).

extern crate alloc;

pub mod ast;
pub mod bytecode;
pub mod cobol;
pub mod datetime;
pub mod decimal;
pub mod dialect;
pub mod enxuta;
pub mod lexer;
pub mod parser;
pub mod stdlib;
pub mod tooling;
pub mod value;
pub mod vm;

pub use bytecode::{compile_program, CompiledProgram};
pub use decimal::{DecimalFixo, Monetario, RoundingMode};
pub use dialect::Dialect;
pub use lexer::{classify_line_spans, tokenize, HighlightKind};
pub use parser::parse_tokens;
pub use value::Value;
pub use vm::{execute_program, NullHost, ThzError, ThzHost, VmRunReport};

pub fn check_source(src: &str) -> Result<CompiledProgram, ThzError> {
    let (dialect, stripped) = dialect::extract_dialect_pragma(src).map_err(ThzError::ParseError)?;
    let normalized = enxuta::normalize_if_needed(&stripped).map_err(ThzError::ParseError)?;
    let tokens = tokenize(&normalized).map_err(ThzError::ParseError)?;
    dialect::validate_dialect_tokens(dialect, &tokens).map_err(ThzError::ParseError)?;
    let ast = parse_tokens(tokens).map_err(ThzError::ParseError)?;
    Ok(compile_program(&ast))
}

pub fn run_source<H: ThzHost>(
    src: &str,
    host: &mut H,
    max_steps: u64,
) -> Result<VmRunReport, ThzError> {
    let compiled = check_source(src)?;
    execute_program(&compiled, host, max_steps)
}

pub fn format_source(src: &str, legacy: bool) -> Result<alloc::string::String, ThzError> {
    let compiled = check_source(src)?;
    Ok(tooling::format_program(&compiled.program, legacy))
}

pub fn audit_source(src: &str, json: bool) -> Result<alloc::string::String, ThzError> {
    let compiled = check_source(src)?;
    Ok(tooling::audit_program(&compiled.program, json))
}

pub fn doc_source(src: &str) -> Result<alloc::string::String, ThzError> {
    let compiled = check_source(src)?;
    Ok(tooling::doc_program(&compiled.program))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_and_executes_authentic_thz_program() {
        let src = r#"
PROGRAMA AuditoriaTeste

METADADOS_ARQUITETURA
    DOMINIO: "Seguranca"
    VERSAO: "1.0.0"
FIM_METADADOS

ESTRUTURA Relatorio
    itens : INTEIRO32
    ok    : LOGICO
FIM_ESTRUTURA

REGRA_NEGOCIO ChecarLimite
    IDENTIFICADOR_REGRA: "BR-SEC-01"
    CONTRATO_ENTRADA
        EXIGE limite > 0
    FIM_CONTRATO_ENTRADA
    OPERACAO Executar(limite: INTEIRO32) : Relatorio
    INICIO
        VARIAVEL soma : INTEIRO32 <- 0
        USAR_BLOCO_MEMORIA arena_tmp
            PARA i DE 1 ATE limite FACA
                soma <- soma + i
            FIM_PARA
        FIM_BLOCO_MEMORIA
        EXIBA "Soma=" + soma
        RETORNE CRIAR Relatorio(itens: soma, ok: VERDADEIRO)
    FIM
FIM_REGRA_NEGOCIO

VARIAVEL res <- Executar(4)
EXIBA "Resultado: " + res
FIM_PROGRAMA
"#;
        let mut host = NullHost;
        let rep = run_source(src, &mut host, 50_000).unwrap();
        assert_eq!(rep.program_name, "AuditoriaTeste");
        assert!(rep.output.contains("Soma=10"));
        assert_eq!(rep.arenas_entered, 1);
    }

    #[test]
    fn enforces_contract_and_step_budget() {
        let src_contract = r#"
OPERACAO Positivo(x: INTEIRO32)
CONTRATO_ENTRADA
    EXIGE x > 0
FIM_CONTRATO_ENTRADA
INICIO
    RETORNE x
FIM
Positivo(-5)
"#;
        let mut host = NullHost;
        assert!(matches!(
            run_source(src_contract, &mut host, 10_000),
            Err(ThzError::ContractViolation(_))
        ));

        let src_loop = "ENQUANTO VERDADEIRO FACA\n VARIAVEL a <- 1\nFIM_ENQUANTO";
        assert!(matches!(
            run_source(src_loop, &mut host, 100),
            Err(ThzError::ExecutionBudgetExceeded(100))
        ));
    }
}
