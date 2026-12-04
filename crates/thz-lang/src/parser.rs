//! Recursive-descent parser for THZ-LANG.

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

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Ident(s)) => Ok(s),
            other => Err(format!("line {}: expected identifier, got {:?}", self.line(), other)),
        }
    }

    fn expect_tok(&mut self, expected: &Tok) -> Result<(), String> {
        match self.next() {
            Some(ref t) if t == expected => Ok(()),
            other => Err(format!("line {}: expected {:?}, got {:?}", self.line(), expected, other)),
        }
    }

    fn parse_program(&mut self) -> Result<Program, String> {
        let mut name = String::from("Main");
        let mut metadata = Vec::new();
        let mut structs = Vec::new();
        let mut operations = Vec::new();
        let mut top_stmts = Vec::new();

        self.skip_nl();
        if self.is_any_kw(&["PROGRAMA", "BIBLIOTECA", "FERRAMENTA", "TESTE"]) {
            self.next();
            if self.is_any_kw(&["NEGOCIO", "VISUAL", "ARQUITETURA"]) {
                self.next();
            }
            if matches!(self.peek(), Some(Tok::Ident(_))) {
                name = self.expect_ident()?;
            }
        }

        let mut pending_requires = Vec::new();
        let mut pending_ensures = Vec::new();

        loop {
            self.skip_nl();
            if self.peek().is_none()
                || self.is_any_kw(&["FIM_PROGRAMA", "FIM_BIBLIOTECA", "FIM_FERRAMENTA", "FIM_TESTE"])
            {
                break;
            }
            if self.eat_kw("METADADOS_ARQUITETURA") || self.eat_kw("METADADOS") {
                self.parse_metadata(&mut metadata)?;
            } else if self.eat_kw("ESTRUTURA") || self.eat_kw("STRUCT") {
                structs.push(self.parse_struct()?);
            } else if self.eat_kw("REGRA_NEGOCIO") || self.eat_kw("REGRA") {
                self.parse_business_rule(&mut operations)?;
            } else if self.eat_kw("CONTRATO_ENTRADA") {
                self.parse_contract_block(&mut pending_requires, "FIM_CONTRATO_ENTRADA", "EXIGE")?;
            } else if self.eat_kw("CONTRATO_SAIDA") {
                self.parse_contract_block(&mut pending_ensures, "FIM_CONTRATO_SAIDA", "GARANTE")?;
            } else if self.is_any_kw(&["OPERACAO", "FUNCAO", "PROCEDIMENTO", "FN", "FUNC", "OP"]) {
                let mut op = self.parse_operation()?;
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
            metadata,
            structs,
            operations,
            top_stmts,
        })
    }

    fn parse_metadata(&mut self, out: &mut Vec<(String, String)>) -> Result<(), String> {
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.eat_kw("FIM_METADADOS") {
                break;
            }
            let key = self.expect_ident()?;
            self.expect_tok(&Tok::Colon)?;
            let val = match self.next() {
                Some(Tok::Str(s)) => s,
                Some(Tok::Ident(s)) => s,
                Some(Tok::Int(n)) => format!("{}", n),
                other => return Err(format!("line {}: invalid metadata value {:?}", self.line(), other)),
            };
            out.push((key, val));
        }
        Ok(())
    }

    fn parse_struct(&mut self) -> Result<StructDef, String> {
        let name = self.expect_ident()?;
        let mut fields = Vec::new();
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.eat_kw("FIM_ESTRUTURA") {
                break;
            }
            let fname = self.expect_ident()?;
            self.expect_tok(&Tok::Colon)?;
            let ftype = self.expect_ident()?;
            fields.push((fname, ftype));
        }
        Ok(StructDef { name, fields })
    }

    fn parse_contract_block(
        &mut self,
        out: &mut Vec<Expr>,
        end_kw: &str,
        clause_kw: &str,
    ) -> Result<(), String> {
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.eat_kw(end_kw) {
                break;
            }
            self.eat_kw(clause_kw);
            self.eat_kw("REQUIRE");
            self.eat_kw("ENSURE");
            out.push(self.parse_expr()?);
        }
        Ok(())
    }

    fn parse_business_rule(&mut self, ops: &mut Vec<OperationDef>) -> Result<(), String> {
        let _rule_name = self.expect_ident()?;
        let mut rule_requires = Vec::new();
        let mut rule_ensures = Vec::new();
        loop {
            self.skip_nl();
            if self.peek().is_none() || self.eat_kw("FIM_REGRA_NEGOCIO") || self.eat_kw("FIM_REGRA") {
                break;
            }
            if self.is_any_kw(&["IDENTIFICADOR_REGRA", "RASTREIO_REQUISITO", "DESCRICAO"]) {
                self.next();
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                    let _ = self.next();
                }
            } else if self.eat_kw("CONTRATO_ENTRADA") {
                self.parse_contract_block(&mut rule_requires, "FIM_CONTRATO_ENTRADA", "EXIGE")?;
            } else if self.eat_kw("CONTRATO_SAIDA") {
                self.parse_contract_block(&mut rule_ensures, "FIM_CONTRATO_SAIDA", "GARANTE")?;
            } else if self.is_any_kw(&["OPERACAO", "FUNCAO", "PROCEDIMENTO", "FN", "FUNC", "OP"]) {
                let mut op = self.parse_operation()?;
                let mut reqs = core::mem::take(&mut rule_requires);
                reqs.extend(op.requires);
                op.requires = reqs;
                let mut ens = core::mem::take(&mut rule_ensures);
                ens.extend(op.ensures);
                op.ensures = ens;
                ops.push(op);
            } else {
                // Skip unknown metadata lines inside rule
                self.next();
            }
        }
        Ok(())
    }

    fn parse_operation(&mut self) -> Result<OperationDef, String> {
        self.next(); // consume OPERACAO/FUNCAO/etc.
        let name = self.expect_ident()?;
        let mut params = Vec::new();
        if matches!(self.peek(), Some(Tok::LParen)) {
            self.next();
            while !matches!(self.peek(), Some(Tok::RParen) | None) {
                let pname = self.expect_ident()?;
                let ptype = if matches!(self.peek(), Some(Tok::Colon)) {
                    self.next();
                    self.expect_ident()?
                } else {
                    "ANY".into()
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
        if matches!(self.peek(), Some(Tok::Colon)) {
            self.next();
            let _ = self.expect_ident()?;
        }

        let mut requires = Vec::new();
        let mut ensures = Vec::new();
        loop {
            self.skip_nl();
            if self.eat_kw("CONTRATO_ENTRADA") {
                self.parse_contract_block(&mut requires, "FIM_CONTRATO_ENTRADA", "EXIGE")?;
            } else if self.eat_kw("CONTRATO_SAIDA") {
                self.parse_contract_block(&mut ensures, "FIM_CONTRATO_SAIDA", "GARANTE")?;
            } else if self.eat_kw("EXIGE") {
                requires.push(self.parse_expr()?);
            } else if self.eat_kw("GARANTE") {
                ensures.push(self.parse_expr()?);
            } else {
                break;
            }
        }

        self.skip_nl();
        self.eat_kw("INICIO");
        let body = self.parse_block(&["FIM", "FIM_OPERACAO", "FIM_FUNCAO", "FIM_PROCEDIMENTO"])?;
        if self.is_any_kw(&["FIM", "FIM_OPERACAO", "FIM_FUNCAO", "FIM_PROCEDIMENTO"]) {
            self.next();
        }
        Ok(OperationDef {
            name,
            params,
            requires,
            ensures,
            body,
        })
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
        if self.is_any_kw(&["VARIAVEL", "VAR", "LET", "CONST", "VAL"]) {
            self.next();
            let name = self.expect_ident()?;
            if matches!(self.peek(), Some(Tok::Colon)) {
                self.next();
                let _ = self.expect_ident()?;
            }
            match self.next() {
                Some(Tok::ArrowAssign | Tok::ColonAssign | Tok::Eq) => {}
                other => return Err(format!("line {}: expected <-, := or =, got {:?}", self.line(), other)),
            }
            let value = self.parse_expr()?;
            return Ok(Stmt::VarDecl { name, value });
        }
        if self.eat_kw("EXIBA") || self.eat_kw("PRINT") {
            let expr = self.parse_expr()?;
            return Ok(Stmt::Print(expr));
        }
        if self.eat_kw("RETORNE") || self.eat_kw("RETORNA") || self.eat_kw("RETURN") {
            if matches!(self.peek(), Some(Tok::Newline) | None)
                || self.is_any_kw(&["FIM", "FIM_OPERACAO", "FIM_FUNCAO", "FIM_SE", "SENAO"])
            {
                return Ok(Stmt::Return(None));
            }
            let e = self.parse_expr()?;
            return Ok(Stmt::Return(Some(e)));
        }
        if self.eat_kw("SE") || self.eat_kw("IF") {
            let cond = self.parse_expr()?;
            self.skip_nl();
            self.eat_kw("ENTAO");
            let then_body = self.parse_block(&["SENAO", "ELSE", "FIM_SE"])?;
            let else_body = if self.eat_kw("SENAO") || self.eat_kw("ELSE") {
                self.parse_block(&["FIM_SE"])?
            } else {
                Vec::new()
            };
            self.eat_kw("FIM_SE");
            return Ok(Stmt::If {
                cond,
                then_body,
                else_body,
            });
        }
        if self.eat_kw("ENQUANTO") || self.eat_kw("WHILE") {
            let cond = self.parse_expr()?;
            self.skip_nl();
            self.eat_kw("FACA");
            let body = self.parse_block(&["FIM_ENQUANTO"])?;
            self.eat_kw("FIM_ENQUANTO");
            return Ok(Stmt::While { cond, body });
        }
        if self.eat_kw("PARA") {
            let var = self.expect_ident()?;
            self.eat_kw("DE");
            let start = self.parse_expr()?;
            self.eat_kw("ATE");
            let end = self.parse_expr()?;
            let step = if self.eat_kw("PASSO") {
                Some(self.parse_expr()?)
            } else {
                None
            };
            self.skip_nl();
            self.eat_kw("FACA");
            let body = self.parse_block(&["FIM_PARA"])?;
            self.eat_kw("FIM_PARA");
            return Ok(Stmt::For {
                var,
                start,
                end,
                step,
                body,
            });
        }
        if self.eat_kw("USAR_BLOCO_MEMORIA") {
            let name = self.expect_ident()?;
            let body = self.parse_block(&["FIM_BLOCO_MEMORIA"])?;
            self.eat_kw("FIM_BLOCO_MEMORIA");
            return Ok(Stmt::ArenaBlock { name, body });
        }

        // Check assignment: Ident (<- | := | =) expr
        if let Some(Tok::Ident(ident)) = self.peek().cloned() {
            if matches!(
                self.spans.get(self.pos + 1).map(|s| &s.tok),
                Some(Tok::ArrowAssign | Tok::ColonAssign | Tok::Eq)
            ) {
                self.pos += 2;
                let value = self.parse_expr()?;
                return Ok(Stmt::Assign { name: ident, value });
            }
        }

        let expr = self.parse_expr()?;
        Ok(Stmt::ExprStmt(expr))
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Some(Tok::OrOr)) || self.is_any_kw(&["OU", "OR"]) {
            self.next();
            let rhs = self.parse_and()?;
            lhs = Expr::Binary(BinOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_eq()?;
        while matches!(self.peek(), Some(Tok::AndAnd)) || self.is_any_kw(&["E", "AND"]) {
            self.next();
            let rhs = self.parse_eq()?;
            lhs = Expr::Binary(BinOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_eq(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_cmp()?;
        loop {
            let op = match self.peek() {
                Some(Tok::EqEq | Tok::Eq) => BinOp::Eq,
                Some(Tok::Neq) => BinOp::Neq,
                _ => break,
            };
            self.next();
            let rhs = self.parse_cmp()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Lt) => BinOp::Lt,
                Some(Tok::Le) => BinOp::Le,
                Some(Tok::Gt) => BinOp::Gt,
                Some(Tok::Ge) => BinOp::Ge,
                _ => break,
            };
            self.next();
            let rhs = self.parse_add()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => BinOp::Add,
                Some(Tok::Minus) => BinOp::Sub,
                _ => break,
            };
            self.next();
            let rhs = self.parse_mul()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => BinOp::Mul,
                Some(Tok::Slash) => BinOp::Div,
                Some(Tok::Percent) => BinOp::Mod,
                _ => break,
            };
            self.next();
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Some(Tok::Minus)) {
            self.next();
            return Ok(Expr::Unary(UnOp::Neg, Box::new(self.parse_unary()?)));
        }
        if matches!(self.peek(), Some(Tok::Bang)) || self.is_any_kw(&["NAO", "NOT"]) {
            self.next();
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
                    if let Expr::Ident(recv) = expr {
                        expr = Expr::MethodCall {
                            receiver: recv,
                            method: member,
                            args,
                        };
                    } else {
                        return Err(format!("line {}: method call requires identifier receiver", self.line()));
                    }
                } else {
                    expr = Expr::FieldAccess {
                        target: Box::new(expr),
                        field: member,
                    };
                }
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expr>, String> {
        self.expect_tok(&Tok::LParen)?;
        let mut args = Vec::new();
        loop {
            self.skip_nl();
            if matches!(self.peek(), Some(Tok::RParen) | None) {
                break;
            }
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
        if self.eat_kw("CRIAR") || self.eat_kw("NEW") {
            let struct_name = self.expect_ident()?;
            self.expect_tok(&Tok::LParen)?;
            let mut fields = Vec::new();
            loop {
                self.skip_nl();
                if matches!(self.peek(), Some(Tok::RParen) | None) {
                    break;
                }
                let fname = self.expect_ident()?;
                self.expect_tok(&Tok::Colon)?;
                let val = self.parse_expr()?;
                fields.push((fname, val));
                self.skip_nl();
                if matches!(self.peek(), Some(Tok::Comma)) {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect_tok(&Tok::RParen)?;
            return Ok(Expr::CreateStruct { struct_name, fields });
        }

        match self.next() {
            Some(Tok::Int(v)) => Ok(Expr::Int(v)),
            Some(Tok::Float(v)) => Ok(Expr::Float(v)),
            Some(Tok::Str(s)) => Ok(Expr::Str(s)),
            Some(Tok::Bool(b)) => Ok(Expr::Bool(b)),
            Some(Tok::Null) => Ok(Expr::Null),
            Some(Tok::LParen) => {
                let e = self.parse_expr()?;
                self.expect_tok(&Tok::RParen)?;
                Ok(e)
            }
            Some(Tok::Ident(name)) => {
                if matches!(self.peek(), Some(Tok::LParen)) {
                    let args = self.parse_arg_list()?;
                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            other => Err(format!("line {}: unexpected token in expression: {:?}", self.line(), other)),
        }
    }
}

pub fn parse_tokens(spans: Vec<Span>) -> Result<Program, String> {
    Parser::new(spans).parse_program()
}
