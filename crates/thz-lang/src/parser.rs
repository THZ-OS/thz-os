//! Unified recursive-descent parser for THZ-LANG (Structural, Curly-Brace, and Enxuta; PT-BR & EN-US).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::*;
use crate::lexer::{Span, Tok};

struct Parser {
    spans: Vec<Span>,
    pos: usize,
}

impl Parser {
    fn new(spans: Vec<Span>) -> Self {
        Self { spans, pos: 0 }
    }

    fn skip_nl(&mut self) {
        while matches!(self.peek(), Some(Tok::Newline)) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.spans.get(self.pos).map(|s| &s.tok)
    }

    fn peek_after_nl(&self) -> Option<&Tok> {
        let mut p = self.pos;
        while matches!(self.spans.get(p).map(|s| &s.tok), Some(Tok::Newline)) {
            p += 1;
        }
        self.spans.get(p).map(|s| &s.tok)
    }

    fn line(&self) -> usize {
        self.spans.get(self.pos).map(|s| s.line).unwrap_or(0)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.spans.get(self.pos).map(|s| s.tok.clone());
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s.eq_ignore_ascii_case(kw))
    }

    fn is_any_kw(&self, kws: &[&str]) -> bool {
        kws.iter().any(|k| self.is_kw(k))
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_any_kw(&mut self, kws: &[&str]) -> bool {
        for k in kws {
            if self.eat_kw(k) {
                return true;
            }
        }
        false
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Ident(s)) => Ok(s),
            other => Err(format!("line {}: expected identifier, got {:?}", self.line(), other)),
        }
    }

    fn expect_tok(&mut self, expected: &Tok) -> Result<(), String> {
        match self.next() {
            Some(ref t) if t == expected => Ok(()),
            other => Err(format!(
                "line {}: expected {:?}, got {:?}",
                self.line(),
                expected,
                other
            )),
        }
    }

    fn parse_type_spec(&mut self) -> Result<TypeSpec, String> {
        let base = self.expect_ident()?;
        let up = base.to_ascii_uppercase();
        match up.as_str() {
            "INTEIRO" | "INTEIRO8" | "INTEIRO16" | "INTEIRO32" | "INTEIRO64" | "NATURAL8"
            | "NATURAL16" | "NATURAL32" | "NATURAL64" | "INT" | "INTEGER" => Ok(TypeSpec::Inteiro),
            "TEXTO" | "TEXT" | "STRING" | "STR" => Ok(TypeSpec::Texto),
            "LOGICO" | "BOOL" | "BOOLEAN" => Ok(TypeSpec::Logico),
            "DATA" | "DATE" => Ok(TypeSpec::Data),
            "DATA_HORA" | "DATETIME" => Ok(TypeSpec::DataHora),
            "UUID" => Ok(TypeSpec::Uuid),
            "DECIMAL" => {
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.next();
                    let prec = match self.next() {
                        Some(Tok::Int(n)) => n.max(1) as u32,
                        _ => 18,
                    };
                    let scale = if matches!(self.peek(), Some(Tok::Comma)) {
                        self.next();
                        match self.next() {
                            Some(Tok::Int(n)) => n.max(0) as u32,
                            _ => 4,
                        }
                    } else {
                        4
                    };
                    let _ = self.expect_tok(&Tok::RParen);
                    Ok(TypeSpec::Decimal { prec, scale })
                } else {
                    Ok(TypeSpec::Decimal { prec: 18, scale: 4 })
                }
            }
            "MONETARIO" | "MONETARY" => {
                let cur = if matches!(self.peek(), Some(Tok::LParen)) {
                    self.next();
                    let c = self.expect_ident().unwrap_or_else(|_| "BRL".into());
                    let _ = self.expect_tok(&Tok::RParen);
                    c
                } else {
                    "BRL".into()
                };
                Ok(TypeSpec::Monetario(cur))
            }
            "FATIA" | "LISTA" | "SLICE" | "LIST" => {
                if matches!(self.peek(), Some(Tok::LBracket)) {
                    self.next();
                    let inner = self.parse_type_spec()?;
                    self.expect_tok(&Tok::RBracket)?;
                    Ok(TypeSpec::Fatia(Box::new(inner)))
                } else {
                    Ok(TypeSpec::Fatia(Box::new(TypeSpec::Any)))
                }
            }
            "RESULTADO" | "RESULT" => {
                if matches!(self.peek(), Some(Tok::LBracket)) {
                    self.next();
                    let ok_t = self.parse_type_spec()?;
                    let err_t = if matches!(self.peek(), Some(Tok::Comma)) {
                        self.next();
                        self.parse_type_spec()?
                    } else {
                        TypeSpec::Texto
                    };
                    self.expect_tok(&Tok::RBracket)?;
                    Ok(TypeSpec::Resultado(Box::new(ok_t), Box::new(err_t)))
                } else {
                    Ok(TypeSpec::Resultado(
                        Box::new(TypeSpec::Any),
                        Box::new(TypeSpec::Texto),
                    ))
                }
            }
            _ => Ok(TypeSpec::Named(base)),
        }
    }

    fn parse_program(&mut self) -> Result<Program, String> {
        let mut name = String::from("Main");
        let mut kind = ModuleKind::Programa;
        let mut metadata = Vec::new();
        let mut imports = Vec::new();
        let mut copybooks = Vec::new();
        let mut cobol_blocks = Vec::new();
        let mut rust_blocks = Vec::new();
        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut rules = Vec::new();
        let mut operations = Vec::new();
        let mut top_stmts = Vec::new();

        self.skip_nl();
        if self.eat_any_kw(&["VERSAO_LINGUAGEM", "LANGUAGE_VERSION"]) {
            let _ = self.next();
            self.skip_nl();
        }

        let mut curly_module = false;
        if let Some(Tok::Ident(hdr)) = self.peek().cloned() {
            let up = hdr.to_ascii_uppercase();
            let matched_kind = match up.as_str() {
                "PROGRAMA" | "PROGRAM" => Some(ModuleKind::Programa),
                "BIBLIOTECA" | "LIBRARY" => Some(ModuleKind::Biblioteca),
                "EXTENSAO" | "EXTENSION" => Some(ModuleKind::Extensao),
                "FERRAMENTA" | "TOOL" => Some(ModuleKind::Ferramenta),
                "TESTE" | "TEST" => Some(ModuleKind::Teste),
                "TELA" | "SCREEN" => Some(ModuleKind::Tela),
                "PIPELINE_DADOS" | "DATA_PIPELINE" => Some(ModuleKind::PipelineDados),
                _ => None,
            };
            if let Some(k) = matched_kind {
                kind = k;
                self.next();
                let _ = self.eat_any_kw(&[
                    "NEGOCIO",
                    "BUSINESS",
                    "VISUAL",
                    "ARQUITETURA",
                    "ARCHITECTURE",
                ]);
                if matches!(self.peek(), Some(Tok::Ident(_))) {
                    name = self.expect_ident()?;
                }
                if matches!(self.peek(), Some(Tok::LBrace)) {
                    self.next();
                    curly_module = true;
                }
            }
        }

        let mut pending_requires = Vec::new();
        let mut pending_ensures = Vec::new();

        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if curly_module && matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            if self.eat_any_kw(&[
                "FIM_PROGRAMA",
                "END_PROGRAM",
                "FIM_BIBLIOTECA",
                "END_LIBRARY",
                "FIM_EXTENSAO",
                "END_EXTENSION",
                "FIM_FERRAMENTA",
                "END_TOOL",
                "FIM_TESTE",
                "END_TEST",
                "FIM_TELA",
                "END_SCREEN",
                "FIM_PIPELINE",
                "END_PIPELINE",
            ]) {
                break;
            }

            if let Some(Tok::CobolBlock(raw)) = self.peek().cloned() {
                self.next();
                cobol_blocks.push(raw);
                continue;
            }
            if let Some(Tok::RustBlock(raw)) = self.peek().cloned() {
                self.next();
                rust_blocks.push(raw);
                continue;
            }

            if self.eat_any_kw(&[
                "METADADOS_ARQUITETURA",
                "METADADOS",
                "ARCHITECTURE_METADATA",
                "METADATA",
            ]) {
                self.parse_metadata(&mut metadata)?;
            } else if self.eat_any_kw(&["IMPORTAR", "IMPORT"]) {
                imports.push(self.parse_import()?);
            } else if self.eat_any_kw(&["IMPORTAR_COPYBOOK", "IMPORT_COPYBOOK"]) {
                if let Some(Tok::Str(p)) = self.next() {
                    copybooks.push(p);
                }
            } else if self.eat_any_kw(&["ESTRUTURA", "STRUCTURE", "STRUCT"]) {
                structs.push(self.parse_struct()?);
            } else if self.eat_any_kw(&["ENUMERACAO", "ENUM"]) {
                enums.push(self.parse_enum()?);
            } else if self.eat_any_kw(&["REGRA_NEGOCIO", "REGRA", "BUSINESS_RULE", "RULE"]) {
                let (rule, rule_ops) = self.parse_business_rule()?;
                rules.push(rule);
                operations.extend(rule_ops);
            } else if self.eat_any_kw(&["FONTE_ENTRADA", "INPUT_SOURCE"]) {
                self.skip_property_block(&["FIM_FONTE", "END_SOURCE"]);
            } else if self.eat_any_kw(&["DESTINO_SAIDA", "OUTPUT_TARGET"]) {
                self.skip_property_block(&["FIM_DESTINO", "END_TARGET"]);
            } else if self.eat_any_kw(&["TRANSFORMACAO", "TRANSFORMATION"]) {
                let op = self.parse_transformation()?;
                operations.push(op);
            } else if self.eat_any_kw(&["CONTRATO_ENTRADA", "INPUT_CONTRACT"]) {
                self.parse_contract_block(
                    &mut pending_requires,
                    &["FIM_CONTRATO_ENTRADA", "END_INPUT_CONTRACT"],
                    &["EXIGE", "REQUIRES"],
                )?;
            } else if self.eat_any_kw(&["CONTRATO_SAIDA", "OUTPUT_CONTRACT"]) {
                self.parse_contract_block(
                    &mut pending_ensures,
                    &["FIM_CONTRATO_SAIDA", "END_OUTPUT_CONTRACT"],
                    &["GARANTE", "ENSURES"],
                )?;
            } else if self.is_any_kw(&[
                "OPERACAO",
                "OPERATION",
                "FUNCAO",
                "FUNCTION",
                "PROCEDIMENTO",
                "PROCEDURE",
                "FN",
                "FUN",
                "FUNC",
                "PROC",
                "OP",
            ]) {
                let mut op = self.parse_operation(None)?;
                if !pending_requires.is_empty() {
                    let mut reqs = core::mem::take(&mut pending_requires);
                    reqs.extend(op.requires);
                    op.requires = reqs;
                }
                if !pending_ensures.is_empty() {
                    let mut ens = core::mem::take(&mut pending_ensures);
                    ens.extend(op.ensures);
                    op.ensures = ens;
                }
                operations.push(op);
            } else {
                top_stmts.push(self.parse_stmt()?);
            }
        }

        Ok(Program {
            name,
            kind,
            metadata,
            imports,
            copybooks,
            cobol_blocks,
            rust_blocks,
            structs,
            enums,
            rules,
            operations,
            top_stmts,
        })
    }

    fn parse_import(&mut self) -> Result<ImportDecl, String> {
        let mut items = Vec::new();
        while let Some(Tok::Ident(id)) = self.peek().cloned() {
            if id.eq_ignore_ascii_case("DE") || id.eq_ignore_ascii_case("FROM") {
                break;
            }
            self.next();
            items.push(id);
            if matches!(self.peek(), Some(Tok::Comma)) {
                self.next();
            } else {
                break;
            }
        }
        let _ = self.eat_any_kw(&["DE", "FROM"]);
        let path = match self.next() {
            Some(Tok::Str(s)) => s,
            other => return Err(format!("line {}: expected import path string, got {:?}", self.line(), other)),
        };
        Ok(ImportDecl { items, path })
    }

    fn skip_property_block(&mut self, terminators: &[&str]) {
        let _ = self.expect_ident();
        let curly = if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            true
        } else {
            false
        };
        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if curly && matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            if self.eat_any_kw(terminators) {
                break;
            }
            self.next();
        }
    }

    fn parse_transformation(&mut self) -> Result<OperationDef, String> {
        let name = self.expect_ident()?;
        let mut body = Vec::new();
        self.skip_nl();
        let _ = self.eat_any_kw(&["INICIO", "START", "BEGIN"]);
        body.extend(self.parse_block(&["FIM_TRANSFORMACAO", "END_TRANSFORMATION", "FIM", "END"])?);
        let _ = self.eat_any_kw(&["FIM_TRANSFORMACAO", "END_TRANSFORMATION", "FIM", "END"]);
        Ok(OperationDef {
            name,
            rule_name: None,
            idempotent: false,
            idempotency_key: None,
            params: Vec::new(),
            return_type: None,
            requires: Vec::new(),
            ensures: Vec::new(),
            body,
        })
    }

    fn parse_metadata(&mut self, out: &mut Vec<(String, String)>) -> Result<(), String> {
        let curly = if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            true
        } else {
            false
        };
        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if curly && matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            if self.eat_any_kw(&["FIM_METADADOS", "END_METADATA"]) {
                break;
            }
            let key = self.expect_ident()?;
            self.expect_tok(&Tok::Colon)?;
            let mut vals = Vec::new();
            loop {
                let val = match self.next() {
                    Some(Tok::Str(s)) => s,
                    Some(Tok::Ident(s)) => s,
                    Some(Tok::Int(n)) => format!("{}", n),
                    Some(Tok::Decimal(s)) => s,
                    other => {
                        return Err(format!(
                            "line {}: invalid metadata value {:?}",
                            self.line(),
                            other
                        ))
                    }
                };
                vals.push(val);
                if matches!(self.peek(), Some(Tok::Comma)) {
                    self.next();
                } else {
                    break;
                }
            }
            out.push((key, vals.join(", ")));
        }
        Ok(())
    }

    fn parse_struct(&mut self) -> Result<StructDef, String> {
        let name = self.expect_ident()?;
        let columnar = self.eat_any_kw(&["LAYOUT_COLUNAR", "COLUMNAR_LAYOUT"]);
        let curly = if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            true
        } else {
            false
        };
        let mut fields = Vec::new();
        let mut invariants = Vec::new();
        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if curly && matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            if self.eat_any_kw(&["FIM_ESTRUTURA", "END_STRUCTURE"]) {
                break;
            }
            if self.eat_any_kw(&["INVARIANTE", "INVARIANT"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                invariants.push(self.parse_expr()?);
                continue;
            }
            let fname = self.expect_ident()?;
            self.expect_tok(&Tok::Colon)?;
            let ftype = self.parse_type_spec()?;
            fields.push((fname, ftype));
        }
        Ok(StructDef {
            name,
            columnar,
            fields,
            invariants,
        })
    }

    fn parse_enum(&mut self) -> Result<EnumDef, String> {
        let name = self.expect_ident()?;
        let curly = if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            true
        } else {
            false
        };
        let mut variants = Vec::new();
        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if curly && matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            if self.eat_any_kw(&["FIM_ENUMERACAO", "END_ENUM"]) {
                break;
            }
            variants.push(self.expect_ident()?);
            if matches!(self.peek(), Some(Tok::Comma)) {
                self.next();
            }
        }
        Ok(EnumDef { name, variants })
    }

    fn parse_contract_block(
        &mut self,
        out: &mut Vec<Expr>,
        end_kws: &[&str],
        clause_kws: &[&str],
    ) -> Result<(), String> {
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.eat_any_kw(end_kws) {
                break;
            }
            self.eat_any_kw(clause_kws);
            if matches!(self.peek(), Some(Tok::Colon)) {
                self.next();
            }
            out.push(self.parse_expr()?);
        }
        Ok(())
    }

    fn parse_business_rule(&mut self) -> Result<(RuleDef, Vec<OperationDef>), String> {
        let rule_name = self.expect_ident()?;
        let curly = if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            true
        } else {
            false
        };

        let mut rule_id = None;
        let mut req_trace = None;
        let mut description = None;
        let mut idempotent = false;
        let mut idempotency_key = None;
        let mut rule_requires = Vec::new();
        let mut rule_ensures = Vec::new();
        let mut rule_invariants = Vec::new();
        let mut ops = Vec::new();

        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if curly && matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            if self.eat_any_kw(&["FIM_REGRA_NEGOCIO", "FIM_REGRA", "END_BUSINESS_RULE", "END_RULE"]) {
                break;
            }

            if self.eat_any_kw(&["IDENTIFICADOR_REGRA", "RULE_ID"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                if let Some(Tok::Str(s)) = self.next() {
                    rule_id = Some(s);
                }
            } else if self.eat_any_kw(&["RASTREIO_REQUISITO", "REQUIREMENT_TRACE"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                if let Some(Tok::Str(s)) = self.next() {
                    req_trace = Some(s);
                }
            } else if self.eat_any_kw(&["DESCRICAO", "DESCRIPTION"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                if let Some(Tok::Str(s)) = self.next() {
                    description = Some(s);
                }
            } else if self.eat_any_kw(&["IDEMPOTENTE", "IDEMPOTENT"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                    let _ = self.next();
                }
                idempotent = true;
            } else if self.eat_any_kw(&["CHAVE_IDEMPOTENCIA", "IDEMPOTENCY_KEY"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                if let Some(Tok::Str(s)) = self.next() {
                    idempotency_key = Some(s);
                }
            } else if self.eat_any_kw(&["CONTRATO_ENTRADA", "INPUT_CONTRACT"]) {
                self.parse_contract_block(
                    &mut rule_requires,
                    &["FIM_CONTRATO_ENTRADA", "END_INPUT_CONTRACT"],
                    &["EXIGE", "REQUIRES"],
                )?;
            } else if self.eat_any_kw(&["CONTRATO_SAIDA", "OUTPUT_CONTRACT"]) {
                self.parse_contract_block(
                    &mut rule_ensures,
                    &["FIM_CONTRATO_SAIDA", "END_OUTPUT_CONTRACT"],
                    &["GARANTE", "ENSURES"],
                )?;
            } else if self.eat_any_kw(&["EXIGE", "REQUIRES"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                rule_requires.push(self.parse_expr()?);
            } else if self.eat_any_kw(&["GARANTE", "ENSURES"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                rule_ensures.push(self.parse_expr()?);
            } else if self.eat_any_kw(&["INVARIANTE", "INVARIANT"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                rule_invariants.push(self.parse_expr()?);
            } else if self.is_any_kw(&[
                "OPERACAO",
                "OPERATION",
                "FUNCAO",
                "FUNCTION",
                "PROCEDIMENTO",
                "PROCEDURE",
                "FN",
                "FUN",
                "FUNC",
                "PROC",
                "OP",
            ]) {
                let mut op = self.parse_operation(Some(rule_name.clone()))?;
                if idempotent {
                    op.idempotent = true;
                }
                if op.idempotency_key.is_none() {
                    op.idempotency_key = idempotency_key.clone();
                }
                let mut reqs = rule_requires.clone();
                reqs.extend(op.requires);
                op.requires = reqs;
                let mut ens = rule_ensures.clone();
                ens.extend(op.ensures);
                op.ensures = ens;
                ops.push(op);
            } else {
                self.next();
            }
        }

        let rule = RuleDef {
            name: rule_name,
            rule_id,
            req_trace,
            description,
            idempotent,
            idempotency_key,
            requires: rule_requires,
            ensures: rule_ensures,
            invariants: rule_invariants,
        };
        Ok((rule, ops))
    }

    fn parse_operation(&mut self, rule_name: Option<String>) -> Result<OperationDef, String> {
        self.next(); // OPERACAO/FUNCAO/PROCEDIMENTO/etc.
        let idempotent = self.eat_any_kw(&["IDEMPOTENTE", "IDEMPOTENT"]);
        let name = self.expect_ident()?;
        let mut params = Vec::new();
        if matches!(self.peek(), Some(Tok::LParen)) {
            self.next();
            while !matches!(self.peek(), Some(Tok::RParen) | None) {
                let pname = self.expect_ident()?;
                let ptype = if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                    self.parse_type_spec()?
                } else {
                    TypeSpec::Any
                };
                params.push((pname, ptype));
                if matches!(self.peek(), Some(Tok::Comma)) {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect_tok(&Tok::RParen)?;
        }
        let return_type = if matches!(self.peek(), Some(Tok::Colon) | Some(Tok::Arrow)) {
            self.next();
            Some(self.parse_type_spec()?)
        } else {
            None
        };

        // Expression-bodied FUNCAO f(x: INTEIRO) : INTEIRO = expr
        if matches!(self.peek(), Some(Tok::Eq)) {
            self.next();
            let expr = self.parse_expr()?;
            return Ok(OperationDef {
                name,
                rule_name,
                idempotent,
                idempotency_key: None,
                params,
                return_type,
                requires: Vec::new(),
                ensures: Vec::new(),
                body: alloc::vec![Stmt::Return(Some(expr))],
            });
        }

        let mut requires = Vec::new();
        let mut ensures = Vec::new();
        loop {
            self.skip_nl();
            if self.eat_any_kw(&["CONTRATO_ENTRADA", "INPUT_CONTRACT"]) {
                self.parse_contract_block(
                    &mut requires,
                    &["FIM_CONTRATO_ENTRADA", "END_INPUT_CONTRACT"],
                    &["EXIGE", "REQUIRES"],
                )?;
            } else if self.eat_any_kw(&["CONTRATO_SAIDA", "OUTPUT_CONTRACT"]) {
                self.parse_contract_block(
                    &mut ensures,
                    &["FIM_CONTRATO_SAIDA", "END_OUTPUT_CONTRACT"],
                    &["GARANTE", "ENSURES"],
                )?;
            } else if self.eat_any_kw(&["EXIGE", "REQUIRES"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                requires.push(self.parse_expr()?);
            } else if self.eat_any_kw(&["GARANTE", "ENSURES"]) {
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                }
                ensures.push(self.parse_expr()?);
            } else {
                break;
            }
        }

        self.skip_nl();
        let body = if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            let b = self.parse_curly_block()?;
            b
        } else {
            let _ = self.eat_any_kw(&["INICIO", "START", "BEGIN"]);
            let terms = [
                "FIM",
                "FIM_OPERACAO",
                "FIM_FUNCAO",
                "FIM_PROCEDIMENTO",
                "END",
                "END_OPERATION",
                "END_FUNCTION",
                "END_PROCEDURE",
            ];
            let b = self.parse_block(&terms)?;
            let _ = self.eat_any_kw(&terms);
            b
        };

        Ok(OperationDef {
            name,
            rule_name,
            idempotent,
            idempotency_key: None,
            params,
            return_type,
            requires,
            ensures,
            body,
        })
    }

    fn parse_curly_block(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        loop {
            self.skip_nl();
            if self.peek().is_none() {
                break;
            }
            if matches!(self.peek(), Some(Tok::RBrace)) {
                self.next();
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_block(&mut self, terminators: &[&str]) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.is_any_kw(terminators) {
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        self.skip_nl();
        if self.eat_any_kw(&["VARIAVEL", "VARIABLE", "VAR", "LET", "CONST", "VAL"]) {
            let name = self.expect_ident()?;
            let ty = if matches!(self.peek(), Some(Tok::Colon)) {
                self.next();
                Some(self.parse_type_spec()?)
            } else {
                None
            };
            if matches!(
                self.peek(),
                Some(Tok::Assign) | Some(Tok::ColonAssign) | Some(Tok::Eq)
            ) {
                self.next();
            } else {
                return Err(format!("line {}: expected assignment operator in variable declaration", self.line()));
            }
            let value = self.parse_expr()?;
            let _ = matches!(self.peek(), Some(Tok::Semi)) && {
                self.next();
                true
            };
            return Ok(Stmt::VarDecl { name, ty, value });
        }

        if self.eat_any_kw(&["EXIBA", "PRINT", "DISPLAY"]) {
            let expr = self.parse_expr()?;
            return Ok(Stmt::Print(expr));
        }

        if self.eat_any_kw(&["LER", "READ"]) {
            let var = self.expect_ident()?;
            return Ok(Stmt::Read(var));
        }

        if self.eat_any_kw(&["SE", "IF"]) {
            return self.parse_if_stmt();
        }

        if self.eat_any_kw(&["ENQUANTO", "WHILE"]) {
            let cond = self.parse_expr()?;
            let _ = self.eat_any_kw(&["FACA", "DO"]);
            let body = if matches!(self.peek(), Some(Tok::LBrace)) {
                self.next();
                self.parse_curly_block()?
            } else {
                let b = self.parse_block(&["FIM_ENQUANTO", "END_WHILE"])?;
                self.eat_any_kw(&["FIM_ENQUANTO", "END_WHILE"]);
                b
            };
            return Ok(Stmt::While { cond, body });
        }

        if self.eat_any_kw(&["PARA", "FOR", "VETORIZAR_PARA", "VECTORIZE_FOR"]) {
            let var = self.expect_ident()?;
            if self.eat_any_kw(&["EM", "IN"]) {
                let iter = self.parse_expr()?;
                let simd_width = if self.eat_any_kw(&["PASSO_SIMD", "SIMD_STEP"]) {
                    match self.next() {
                        Some(Tok::Int(n)) => Some(n.max(1) as u32),
                        _ => Some(8),
                    }
                } else {
                    None
                };
                let _ = self.eat_any_kw(&["FACA", "DO"]);
                let body = if matches!(self.peek(), Some(Tok::LBrace)) {
                    self.next();
                    self.parse_curly_block()?
                } else {
                    let terms = ["FIM_PARA", "FIM_VETORIZAR", "END_FOR", "END_VECTORIZE"];
                    let b = self.parse_block(&terms)?;
                    self.eat_any_kw(&terms);
                    b
                };
                return Ok(Stmt::ForEach {
                    var,
                    iter,
                    simd_width,
                    body,
                });
            }

            let _ = self.eat_any_kw(&["DE", "FROM"]);
            let start = self.parse_expr()?;
            if !self.eat_any_kw(&["ATE", "TO"]) {
                return Err(format!("line {}: expected ATE/TO in PARA loop", self.line()));
            }
            let end = self.parse_expr()?;
            let step = if self.eat_any_kw(&["PASSO", "STEP"]) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            let simd_width = if self.eat_any_kw(&["PASSO_SIMD", "SIMD_STEP"]) {
                match self.next() {
                    Some(Tok::Int(n)) => Some(n.max(1) as u32),
                    _ => Some(8),
                }
            } else {
                None
            };
            let _ = self.eat_any_kw(&["FACA", "DO"]);
            let body = if matches!(self.peek(), Some(Tok::LBrace)) {
                self.next();
                self.parse_curly_block()?
            } else {
                let terms = ["FIM_PARA", "FIM_VETORIZAR", "END_FOR", "END_VECTORIZE"];
                let b = self.parse_block(&terms)?;
                self.eat_any_kw(&terms);
                b
            };
            return Ok(Stmt::ForRange {
                var,
                start,
                end,
                step,
                simd_width,
                body,
            });
        }

        if self.eat_any_kw(&["USAR_BLOCO_MEMORIA", "USE_MEMORY_BLOCK"]) {
            let name = match self.next() {
                Some(Tok::Ident(s)) | Some(Tok::Str(s)) => s,
                other => return Err(format!("line {}: expected arena name, got {:?}", self.line(), other)),
            };
            let capacity = if matches!(self.peek(), Some(Tok::Comma)) {
                self.next();
                Some(self.parse_expr()?)
            } else {
                None
            };
            let _ = self.eat_any_kw(&["FACA", "DO"]);
            let body = if matches!(self.peek(), Some(Tok::LBrace)) {
                self.next();
                self.parse_curly_block()?
            } else {
                let b = self.parse_block(&["FIM_BLOCO_MEMORIA", "END_MEMORY_BLOCK"])?;
                self.eat_any_kw(&["FIM_BLOCO_MEMORIA", "END_MEMORY_BLOCK"]);
                b
            };
            return Ok(Stmt::Arena {
                name,
                capacity,
                body,
            });
        }

        if self.eat_any_kw(&["RETORNE", "RETORNAR", "RETURN", "RET"]) {
            if matches!(self.peek(), Some(Tok::Newline) | Some(Tok::RBrace) | None)
                || self.is_any_kw(&["FIM", "FIM_SE", "FIM_OPERACAO", "FIM_FUNCAO", "END", "END_IF"])
            {
                return Ok(Stmt::Return(None));
            }
            if self.eat_any_kw(&["RESULTADO", "RESULT"]) && matches!(self.peek(), Some(Tok::LParen)) {
                self.next();
                let inner = self.parse_expr()?;
                self.expect_tok(&Tok::RParen)?;
                return Ok(Stmt::Return(Some(inner)));
            }
            let expr = self.parse_expr()?;
            return Ok(Stmt::Return(Some(expr)));
        }

        if self.eat_any_kw(&["FALHAR_COM", "FAIL_WITH"]) {
            let expr = self.parse_expr()?;
            return Ok(Stmt::Fail(expr));
        }

        if self.eat_any_kw(&["ESCOLHA", "CASO_RESULTADO", "MATCH_RESULT"]) {
            return self.parse_match_stmt();
        }

        if self.eat_any_kw(&["TENTE", "TRY"]) {
            let try_body = if matches!(self.peek(), Some(Tok::LBrace)) {
                self.next();
                self.parse_curly_block()?
            } else {
                self.parse_block(&["CAPTURE", "CATCH", "FIM_TENTE", "END_TRY"])?
            };
            let mut err_var = String::from("erro");
            let mut catch_body = Vec::new();
            if self.eat_any_kw(&["CAPTURE", "CATCH"]) {
                let had_paren = matches!(self.peek(), Some(Tok::LParen));
                if had_paren {
                    self.next();
                }
                if matches!(self.peek(), Some(Tok::Ident(_))) {
                    err_var = self.expect_ident()?;
                }
                if had_paren {
                    let _ = self.expect_tok(&Tok::RParen);
                }
                catch_body = if matches!(self.peek(), Some(Tok::LBrace)) {
                    self.next();
                    self.parse_curly_block()?
                } else {
                    let b = self.parse_block(&["FIM_TENTE", "END_TRY"])?;
                    self.eat_any_kw(&["FIM_TENTE", "END_TRY"]);
                    b
                };
            } else {
                self.eat_any_kw(&["FIM_TENTE", "END_TRY"]);
            }
            return Ok(Stmt::TryCatch {
                try_body,
                err_var,
                catch_body,
            });
        }

        // Assignment (`target <- expr` / `target := expr`) or expression statement
        let lhs = self.parse_expr()?;
        if matches!(self.peek(), Some(Tok::Assign) | Some(Tok::ColonAssign)) {
            self.next();
            let value = self.parse_expr()?;
            let target = match lhs {
                Expr::Ident(n) => AssignTarget::Var(n),
                Expr::FieldAccess { target, field } => AssignTarget::Field(target, field),
                Expr::Index { target, index } => AssignTarget::Index(target, index),
                _ => return Err(format!("line {}: invalid assignment target", self.line())),
            };
            return Ok(Stmt::Assign { target, value });
        }
        Ok(Stmt::ExprStmt(lhs))
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, String> {
        let cond = self.parse_expr()?;
        let _ = self.eat_any_kw(&["ENTAO", "THEN"]);
        if matches!(self.peek(), Some(Tok::LBrace)) {
            self.next();
            let then_body = self.parse_curly_block()?;
            self.skip_nl();
            let else_body = if self.eat_any_kw(&["SENAO", "ELSE"]) {
                self.skip_nl();
                if self.eat_any_kw(&["SE", "IF"]) {
                    alloc::vec![self.parse_if_stmt()?]
                } else if matches!(self.peek(), Some(Tok::LBrace)) {
                    self.next();
                    self.parse_curly_block()?
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            return Ok(Stmt::If {
                cond,
                then_body,
                else_body,
            });
        }

        let then_body = self.parse_block(&["SENAO", "ELSE", "FIM_SE", "END_IF"])?;
        let else_body = if self.eat_any_kw(&["SENAO", "ELSE"]) {
            if self.eat_any_kw(&["SE", "IF"]) {
                let nested = self.parse_if_stmt()?;
                alloc::vec![nested]
            } else {
                let eb = self.parse_block(&["FIM_SE", "END_IF"])?;
                self.eat_any_kw(&["FIM_SE", "END_IF"]);
                eb
            }
        } else {
            self.eat_any_kw(&["FIM_SE", "END_IF"]);
            Vec::new()
        };
        Ok(Stmt::If {
            cond,
            then_body,
            else_body,
        })
    }

    fn parse_match_stmt(&mut self) -> Result<Stmt, String> {
        let expr = self.parse_expr()?;
        let mut arms = Vec::new();
        let terms = ["FIM_CASO", "FIM_ESCOLHA", "END_MATCH"];
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.eat_any_kw(&terms) {
                break;
            }
            if self.eat_any_kw(&["SENAO", "ELSE"]) {
                let _ = matches!(self.peek(), Some(Tok::Arrow)) && {
                    self.next();
                    true
                };
                let body = self.parse_block(&terms)?;
                arms.push(MatchArm::Else(body));
                continue;
            }
            let _ = self.eat_any_kw(&["CASO", "CASE"]);
            let is_ok = self.eat_any_kw(&["SUCESSO", "SUCCESS"]);
            let is_err = !is_ok && self.eat_any_kw(&["FALHA", "ERRO", "ERROR"]);
            if is_ok || is_err {
                self.expect_tok(&Tok::LParen)?;
                let bind = self.expect_ident()?;
                self.expect_tok(&Tok::RParen)?;
                let _ = matches!(self.peek(), Some(Tok::Arrow)) && {
                    self.next();
                    true
                };
                let body = self.parse_block(&[
                    "CASO",
                    "CASE",
                    "SUCESSO",
                    "SUCCESS",
                    "FALHA",
                    "ERRO",
                    "ERROR",
                    "SENAO",
                    "ELSE",
                    "FIM_CASO",
                    "FIM_ESCOLHA",
                    "END_MATCH",
                ])?;
                if is_ok {
                    arms.push(MatchArm::Success(bind, body));
                } else {
                    arms.push(MatchArm::Error(bind, body));
                }
            } else {
                let val_expr = self.parse_expr()?;
                let _ = matches!(self.peek(), Some(Tok::Arrow)) && {
                    self.next();
                    true
                };
                let body = self.parse_block(&[
                    "CASO",
                    "CASE",
                    "SENAO",
                    "ELSE",
                    "FIM_CASO",
                    "FIM_ESCOLHA",
                    "END_MATCH",
                ])?;
                arms.push(MatchArm::Value(val_expr, body));
            }
        }
        Ok(Stmt::Match { expr, arms })
    }

    // ---- Expressions ----

    fn parse_expr(&mut self) -> Result<Expr, String> {
        if self.eat_any_kw(&["CONSULTAR", "QUERY"]) {
            return self.parse_query_expr();
        }
        self.parse_or()
    }

    fn parse_query_expr(&mut self) -> Result<Expr, String> {
        let _ = self.eat_any_kw(&["DE", "FROM"]);
        let source = Box::new(self.parse_or()?);
        let mut filter = None;
        let mut order_by = None;
        let mut group_by = None;
        let mut skip = None;
        let mut limit = None;
        loop {
            if self.eat_any_kw(&["ONDE", "WHERE"]) {
                filter = Some(Box::new(self.parse_or()?));
            } else if self.eat_any_kw(&["ORDENAR_POR", "ORDER_BY"]) {
                let field = self.expect_ident()?;
                let desc = if self.eat_kw("DESC") {
                    true
                } else {
                    self.eat_kw("ASC");
                    false
                };
                order_by = Some((field, desc));
            } else if self.eat_any_kw(&["AGRUPAR_POR", "GROUP_BY"]) {
                group_by = Some(self.expect_ident()?);
            } else if self.eat_any_kw(&["PULAR", "SKIP", "OFFSET"]) {
                skip = Some(Box::new(self.parse_or()?));
            } else if self.eat_any_kw(&["LIMITE", "LIMIT"]) {
                limit = Some(Box::new(self.parse_or()?));
            } else {
                break;
            }
        }
        Ok(Expr::Query {
            source,
            filter,
            order_by,
            group_by,
            skip,
            limit,
        })
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while self.eat_any_kw(&["OU", "OR"]) || matches!(self.peek(), Some(Tok::OrOr)) {
            if matches!(self.peek(), Some(Tok::OrOr)) {
                self.next();
            }
            let right = self.parse_and()?;
            left = Expr::Binary(BinOp::Or, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_cmp()?;
        while self.eat_any_kw(&["E", "AND"]) || matches!(self.peek(), Some(Tok::AndAnd)) {
            if matches!(self.peek(), Some(Tok::AndAnd)) {
                self.next();
            }
            let right = self.parse_cmp()?;
            left = Expr::Binary(BinOp::And, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_add()?;
        while let Some(op) = match self.peek() {
            Some(Tok::Eq) | Some(Tok::EqEq) => Some(BinOp::Eq),
            Some(Tok::Neq) => Some(BinOp::Neq),
            Some(Tok::Lt) => Some(BinOp::Lt),
            Some(Tok::Le) => Some(BinOp::Le),
            Some(Tok::Gt) => Some(BinOp::Gt),
            Some(Tok::Ge) => Some(BinOp::Ge),
            _ => None,
        } {
            self.next();
            let right = self.parse_add()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => Some(BinOp::Add),
                Some(Tok::Minus) => Some(BinOp::Sub),
                Some(Tok::Newline) if matches!(self.peek_after_nl(), Some(Tok::Plus)) => {
                    self.skip_nl();
                    Some(BinOp::Add)
                }
                _ => None,
            };
            let Some(op) = op else { break };
            self.next();
            self.skip_nl();
            let right = self.parse_mul()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        while let Some(op) = match self.peek() {
            Some(Tok::Star) => Some(BinOp::Mul),
            Some(Tok::Slash) => Some(BinOp::Div),
            Some(Tok::Percent) => Some(BinOp::Mod),
            _ => None,
        } {
            self.next();
            let right = self.parse_unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Some(Tok::Minus)) {
            self.next();
            return Ok(Expr::Unary(UnOp::Neg, Box::new(self.parse_unary()?)));
        }
        if matches!(self.peek(), Some(Tok::Bang)) || self.eat_any_kw(&["NAO", "NOT"]) {
            if matches!(self.peek(), Some(Tok::Bang)) {
                self.next();
            }
            return Ok(Expr::Unary(UnOp::Not, Box::new(self.parse_unary()?)));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            if matches!(self.peek(), Some(Tok::Dot)) {
                self.next();
                let member = self.expect_ident()?;
                if matches!(self.peek(), Some(Tok::LParen)) {
                    let args = self.parse_arg_list()?;
                    expr = Expr::MethodCall {
                        target: Box::new(expr),
                        method: member,
                        args,
                    };
                } else {
                    expr = Expr::FieldAccess {
                        target: Box::new(expr),
                        field: member,
                    };
                }
            } else if matches!(self.peek(), Some(Tok::LBracket)) {
                self.next();
                let idx = self.parse_expr()?;
                self.expect_tok(&Tok::RBracket)?;
                expr = Expr::Index {
                    target: Box::new(expr),
                    index: Box::new(idx),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expr>, String> {
        self.expect_tok(&Tok::LParen)?;
        let mut args = Vec::new();
        while !matches!(self.peek(), Some(Tok::RParen) | None) {
            self.skip_nl();
            args.push(self.parse_expr()?);
            self.skip_nl();
            if matches!(self.peek(), Some(Tok::Comma)) {
                self.next();
            } else {
                break;
            }
        }
        self.expect_tok(&Tok::RParen)?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::Int(n)) => Ok(Expr::Int(n)),
            Some(Tok::Decimal(s)) => Ok(Expr::Decimal(s)),
            Some(Tok::Str(s)) => Ok(Expr::Str(s)),
            Some(Tok::LParen) => {
                let e = self.parse_expr()?;
                self.expect_tok(&Tok::RParen)?;
                Ok(e)
            }
            Some(Tok::LBracket) => {
                let mut elems = Vec::new();
                loop {
                    self.skip_nl();
                    if matches!(self.peek(), Some(Tok::RBracket) | None) {
                        break;
                    }
                    elems.push(self.parse_expr()?);
                    self.skip_nl();
                    if matches!(self.peek(), Some(Tok::Comma)) {
                        self.next();
                    } else {
                        break;
                    }
                }
                self.expect_tok(&Tok::RBracket)?;
                Ok(Expr::SliceLit(elems))
            }
            Some(Tok::Ident(id)) => {
                let up = id.to_ascii_uppercase();
                match up.as_str() {
                    "VERDADEIRO" | "TRUE" => Ok(Expr::Bool(true)),
                    "FALSO" | "FALSE" => Ok(Expr::Bool(false)),
                    "NULO" | "NULL" => Ok(Expr::Null),
                    "CRIAR" | "CREATE" | "NEW" => {
                        let sname = self.expect_ident()?;
                        let mut fields = Vec::new();
                        if matches!(self.peek(), Some(Tok::LParen)) {
                            self.next();
                            while !matches!(self.peek(), Some(Tok::RParen) | None) {
                                self.skip_nl();
                                let named = matches!(self.peek(), Some(Tok::Ident(_)))
                                    && matches!(self.spans.get(self.pos + 1).map(|s| &s.tok), Some(Tok::Colon));
                                if named {
                                    let fname = self.expect_ident()?;
                                    self.expect_tok(&Tok::Colon)?;
                                    let fval = self.parse_expr()?;
                                    fields.push((Some(fname), fval));
                                } else {
                                    let fval = self.parse_expr()?;
                                    fields.push((None, fval));
                                }
                                self.skip_nl();
                                if matches!(self.peek(), Some(Tok::Comma)) {
                                    self.next();
                                } else {
                                    break;
                                }
                            }
                            self.expect_tok(&Tok::RParen)?;
                        }
                        Ok(Expr::CreateStruct {
                            struct_name: sname,
                            fields,
                        })
                    }
                    "SUCESSO" | "SUCCESS" if matches!(self.peek(), Some(Tok::LParen)) => {
                        self.next();
                        let inner = self.parse_expr()?;
                        self.expect_tok(&Tok::RParen)?;
                        Ok(Expr::ResultWrap {
                            ok: true,
                            inner: Box::new(inner),
                        })
                    }
                    "FALHA" | "ERRO" | "ERROR" if matches!(self.peek(), Some(Tok::LParen)) => {
                        self.next();
                        let inner = self.parse_expr()?;
                        self.expect_tok(&Tok::RParen)?;
                        Ok(Expr::ResultWrap {
                            ok: false,
                            inner: Box::new(inner),
                        })
                    }
                    _ => {
                        if matches!(self.peek(), Some(Tok::LParen)) {
                            let args = self.parse_arg_list()?;
                            Ok(Expr::Call { name: id, args })
                        } else {
                            Ok(Expr::Ident(id))
                        }
                    }
                }
            }
            other => Err(format!("line {}: unexpected token {:?}", self.line(), other)),
        }
    }
}

pub fn parse_tokens(spans: Vec<Span>) -> Result<Program, String> {
    Parser::new(spans).parse_program()
}
