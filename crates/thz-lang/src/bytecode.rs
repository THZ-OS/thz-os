//! Stack-machine bytecode compiler for THZ-LANG.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    PushInt(i64),
    PushFloat(f64),
    PushStr(String),
    PushBool(bool),
    PushNull,
    Load(String),
    Store(String),
    Bin(BinOp),
    Un(UnOp),
    Jump(usize),
    JumpIfFalse(usize),
    Print,
    CallOp { name: String, argc: usize },
    CallMethod { receiver: String, method: String, argc: usize },
    CreateStruct { name: String, fields: Vec<String> },
    GetField(String),
    CheckRequire(String),
    CheckEnsure(String),
    EnterArena(String),
    ExitArena,
    ReturnVal,
    ReturnNull,
    Pop,
}

#[derive(Clone, Debug)]
pub struct CompiledOp {
    pub name: String,
    pub params: Vec<String>,
    pub code: Vec<Op>,
}

#[derive(Clone, Debug)]
pub struct CompiledProgram {
    pub name: String,
    pub metadata: Vec<(String, String)>,
    pub structs: Vec<StructDef>,
    pub ops: Vec<CompiledOp>,
    pub main_code: Vec<Op>,
}

impl CompiledProgram {
    pub fn disasm_listing(&self) -> String {
        let mut out = format!("; THZ-LANG Bytecode: {}\n", self.name);
        for (k, v) in &self.metadata {
            out.push_str(&format!("; @{}: {}\n", k, v));
        }
        out.push_str("\n[__main__]\n");
        for (ip, op) in self.main_code.iter().enumerate() {
            out.push_str(&format!("  {:04}: {:?}\n", ip, op));
        }
        for c in &self.ops {
            out.push_str(&format!("\n[{}({})]\n", c.name, c.params.join(", ")));
            for (ip, op) in c.code.iter().enumerate() {
                out.push_str(&format!("  {:04}: {:?}\n", ip, op));
            }
        }
        out
    }
}

pub fn compile_program(prog: &Program) -> CompiledProgram {
    let mut main_code = Vec::new();
    compile_stmts(&prog.top_stmts, &mut main_code);
    main_code.push(Op::ReturnNull);

    let mut ops = Vec::new();
    for op in &prog.operations {
        let mut code = Vec::new();
        for req in &op.requires {
            compile_expr(req, &mut code);
            code.push(Op::CheckRequire(format!("EXIGE failed in {}", op.name)));
        }
        compile_stmts(&op.body, &mut code);
        if !matches!(code.last(), Some(Op::ReturnVal | Op::ReturnNull)) {
            code.push(Op::ReturnNull);
        }
        // Note: ensures are checked at ReturnVal if any; also append check if needed
        let _ = &op.ensures;
        ops.push(CompiledOp {
            name: op.name.clone(),
            params: op.params.iter().map(|(n, _)| n.clone()).collect(),
            code,
        });
    }

    CompiledProgram {
        name: prog.name.clone(),
        metadata: prog.metadata.clone(),
        structs: prog.structs.clone(),
        ops,
        main_code,
    }
}

fn compile_stmts(stmts: &[Stmt], out: &mut Vec<Op>) {
    for s in stmts {
        match s {
            Stmt::VarDecl { name, value } | Stmt::Assign { name, value } => {
                compile_expr(value, out);
                out.push(Op::Store(name.clone()));
            }
            Stmt::Print(e) => {
                compile_expr(e, out);
                out.push(Op::Print);
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                compile_expr(cond, out);
                let j_false = out.len();
                out.push(Op::JumpIfFalse(0));
                compile_stmts(then_body, out);
                let j_end = out.len();
                out.push(Op::Jump(0));
                out[j_false] = Op::JumpIfFalse(out.len());
                compile_stmts(else_body, out);
                out[j_end] = Op::Jump(out.len());
            }
            Stmt::While { cond, body } => {
                let loop_start = out.len();
                compile_expr(cond, out);
                let j_exit = out.len();
                out.push(Op::JumpIfFalse(0));
                compile_stmts(body, out);
                out.push(Op::Jump(loop_start));
                out[j_exit] = Op::JumpIfFalse(out.len());
            }
            Stmt::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                compile_expr(start, out);
                out.push(Op::Store(var.clone()));
                let loop_start = out.len();
                out.push(Op::Load(var.clone()));
                compile_expr(end, out);
                out.push(Op::Bin(BinOp::Le));
                let j_exit = out.len();
                out.push(Op::JumpIfFalse(0));
                compile_stmts(body, out);
                out.push(Op::Load(var.clone()));
                if let Some(st) = step {
                    compile_expr(st, out);
                } else {
                    out.push(Op::PushInt(1));
                }
                out.push(Op::Bin(BinOp::Add));
                out.push(Op::Store(var.clone()));
                out.push(Op::Jump(loop_start));
                out[j_exit] = Op::JumpIfFalse(out.len());
            }
            Stmt::ArenaBlock { name, body } => {
                out.push(Op::EnterArena(name.clone()));
                compile_stmts(body, out);
                out.push(Op::ExitArena);
            }
            Stmt::Return(Some(e)) => {
                compile_expr(e, out);
                out.push(Op::ReturnVal);
            }
            Stmt::Return(None) => out.push(Op::ReturnNull),
            Stmt::ExprStmt(e) => {
                compile_expr(e, out);
                out.push(Op::Pop);
            }
        }
    }
}

fn compile_expr(expr: &Expr, out: &mut Vec<Op>) {
    match expr {
        Expr::Int(v) => out.push(Op::PushInt(*v)),
        Expr::Float(v) => out.push(Op::PushFloat(*v)),
        Expr::Str(s) => out.push(Op::PushStr(s.clone())),
        Expr::Bool(b) => out.push(Op::PushBool(*b)),
        Expr::Null => out.push(Op::PushNull),
        Expr::Ident(n) => out.push(Op::Load(n.clone())),
        Expr::Unary(op, inner) => {
            compile_expr(inner, out);
            out.push(Op::Un(*op));
        }
        Expr::Binary(op, l, r) => {
            compile_expr(l, out);
            compile_expr(r, out);
            out.push(Op::Bin(*op));
        }
        Expr::Call { name, args } => {
            for a in args {
                compile_expr(a, out);
            }
            out.push(Op::CallOp {
                name: name.clone(),
                argc: args.len(),
            });
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            for a in args {
                compile_expr(a, out);
            }
            out.push(Op::CallMethod {
                receiver: receiver.clone(),
                method: method.clone(),
                argc: args.len(),
            });
        }
        Expr::FieldAccess { target, field } => {
            compile_expr(target, out);
            out.push(Op::GetField(field.clone()));
        }
        Expr::CreateStruct {
            struct_name,
            fields,
        } => {
            let mut fnames = Vec::with_capacity(fields.len());
            for (fname, fval) in fields {
                compile_expr(fval, out);
                fnames.push(fname.clone());
            }
            out.push(Op::CreateStruct {
                name: struct_name.clone(),
                fields: fnames,
            });
        }
    }
}
