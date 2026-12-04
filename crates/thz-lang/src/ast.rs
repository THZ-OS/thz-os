//! Full AST types for THZ-LANG (v2.4 / v3.0 / v4 Enxuta & Dual-Dialect).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleKind {
    Programa,
    Biblioteca,
    Extensao,
    Ferramenta,
    Teste,
    Tela,
    PipelineDados,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeSpec {
    Inteiro,
    Decimal { prec: u32, scale: u32 },
    Monetario(String),
    Texto,
    Logico,
    Data,
    DataHora,
    Uuid,
    Fatia(Box<TypeSpec>),
    Resultado(Box<TypeSpec>, Box<TypeSpec>),
    Named(String),
    Any,
}

#[derive(Clone, Debug)]
pub struct ImportDecl {
    pub items: Vec<String>,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub name: String,
    pub kind: ModuleKind,
    pub metadata: Vec<(String, String)>,
    pub imports: Vec<ImportDecl>,
    pub copybooks: Vec<String>,
    pub cobol_blocks: Vec<String>,
    pub rust_blocks: Vec<String>,
    pub structs: Vec<StructDef>,
    pub enums: Vec<EnumDef>,
    pub rules: Vec<RuleDef>,
    pub operations: Vec<OperationDef>,
    pub top_stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct StructDef {
    pub name: String,
    pub columnar: bool,
    pub fields: Vec<(String, TypeSpec)>,
    pub invariants: Vec<Expr>,
}

#[derive(Clone, Debug)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct RuleDef {
    pub name: String,
    pub rule_id: Option<String>,
    pub req_trace: Option<String>,
    pub description: Option<String>,
    pub idempotent: bool,
    pub idempotency_key: Option<String>,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    pub invariants: Vec<Expr>,
}

#[derive(Clone, Debug)]
pub struct OperationDef {
    pub name: String,
    pub rule_name: Option<String>,
    pub idempotent: bool,
    pub idempotency_key: Option<String>,
    pub params: Vec<(String, TypeSpec)>,
    pub return_type: Option<TypeSpec>,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub enum AssignTarget {
    Var(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
pub enum MatchArm {
    Success(String, Vec<Stmt>),
    Error(String, Vec<Stmt>),
    Value(Expr, Vec<Stmt>),
    Else(Vec<Stmt>),
}

#[derive(Clone, Debug)]
pub enum Stmt {
    VarDecl {
        name: String,
        ty: Option<TypeSpec>,
        value: Expr,
    },
    Assign {
        target: AssignTarget,
        value: Expr,
    },
    Print(Expr),
    Read(String),
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    ForRange {
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
        simd_width: Option<u32>,
        body: Vec<Stmt>,
    },
    ForEach {
        var: String,
        iter: Expr,
        simd_width: Option<u32>,
        body: Vec<Stmt>,
    },
    Arena {
        name: String,
        capacity: Option<Expr>,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Fail(Expr),
    Match {
        expr: Expr,
        arms: Vec<MatchArm>,
    },
    TryCatch {
        try_body: Vec<Stmt>,
        err_var: String,
        catch_body: Vec<Stmt>,
    },
    ExprStmt(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Int(i128),
    Decimal(String),
    Str(String),
    Bool(bool),
    Null,
    Ident(String),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call {
        name: String,
        args: Vec<Expr>,
    },
    MethodCall {
        target: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    FieldAccess {
        target: Box<Expr>,
        field: String,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    SliceLit(Vec<Expr>),
    CreateStruct {
        struct_name: String,
        fields: Vec<(Option<String>, Expr)>,
    },
    ResultWrap {
        ok: bool,
        inner: Box<Expr>,
    },
    Query {
        source: Box<Expr>,
        filter: Option<Box<Expr>>,
        order_by: Option<(String, bool)>,
        group_by: Option<String>,
        skip: Option<Box<Expr>>,
        limit: Option<Box<Expr>>,
    },
}
