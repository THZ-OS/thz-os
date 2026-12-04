#![cfg_attr(not(test), no_std)]

//! `thz-lang`: Pure-Rust `no_std` compiler and bytecode stack VM for THZ-LANG.

extern crate alloc;

pub mod ast;
pub mod bytecode;
pub mod lexer;
pub mod parser;
pub mod vm;

pub use bytecode::{compile_program, CompiledOp, CompiledProgram, Op};
pub use lexer::{classify_line_spans, tokenize, HighlightKind};
pub use parser::parse_tokens;
pub use vm::{execute_program, NullHost, ThzError, ThzHost, Value, VmRunReport};

pub fn check_source(src: &str) -> Result<CompiledProgram, ThzError> {
    let tokens = tokenize(src).map_err(ThzError::ParseError)?;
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
