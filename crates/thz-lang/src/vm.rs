//! Stack-machine Bytecode VM for THZ-LANG with contracts, arena scopes, and host syscalls.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{BinOp, UnOp};
use crate::bytecode::CompiledProgram;
use crate::bytecode::Op;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    Struct {
        name: String,
        fields: BTreeMap<String, Value>,
    },
}

impl Value {
    pub fn as_bool(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::Null => false,
            Value::Struct { .. } => true,
        }
    }

    pub fn display_str(&self) -> String {
        match self {
            Value::Int(n) => format!("{}", n),
            Value::Float(f) => format!("{:.4}", f),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => if *b { "VERDADEIRO".into() } else { "FALSO".into() },
            Value::Null => "NULO".into(),
            Value::Struct { name, fields } => {
                let mut parts = Vec::new();
                for (k, v) in fields {
                    parts.push(format!("{}: {}", k, v.display_str()));
                }
                format!("{}({})", name, parts.join(", "))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThzError {
    ParseError(String),
    RuntimeError(String),
    ContractViolation(String),
    ExecutionBudgetExceeded(u64),
}

impl core::fmt::Display for ThzError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ThzError::ParseError(s) => write!(f, "ParseError: {}", s),
            ThzError::RuntimeError(s) => write!(f, "RuntimeError: {}", s),
            ThzError::ContractViolation(s) => write!(f, "ContractViolation: {}", s),
            ThzError::ExecutionBudgetExceeded(n) => {
                write!(f, "ExecutionBudgetExceeded (limit={} steps)", n)
            }
        }
    }
}

pub trait ThzHost {
    fn read_file(&mut self, path: &str) -> Result<String, String>;
    fn write_file(&mut self, path: &str, data: &str) -> Result<usize, String>;
    fn file_exists(&self, path: &str) -> bool;
    fn sha256_hex(&self, text: &str) -> String;
    fn sysctl_get(&self, key: &str) -> Option<String>;
    fn uptime_secs(&self) -> u64;
}

pub struct NullHost;

impl ThzHost for NullHost {
    fn read_file(&mut self, path: &str) -> Result<String, String> {
        Err(format!("host VFS unavailable: {}", path))
    }
    fn write_file(&mut self, path: &str, _data: &str) -> Result<usize, String> {
        Err(format!("host VFS unavailable: {}", path))
    }
    fn file_exists(&self, _path: &str) -> bool {
        false
    }
    fn sha256_hex(&self, text: &str) -> String {
        // FNV-1a fallback when no crypto host is wired
        let mut h: u64 = 0xcbf29ce484222325;
        for b in text.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        format!("{:016x}", h)
    }
    fn sysctl_get(&self, _key: &str) -> Option<String> {
        None
    }
    fn uptime_secs(&self) -> u64 {
        0
    }
}

#[derive(Clone, Debug)]
pub struct VmRunReport {
    pub program_name: String,
    pub output: String,
    pub return_value: Value,
    pub steps_executed: u64,
    pub arenas_entered: u32,
}

struct Vm<'a, H: ThzHost> {
    prog: &'a CompiledProgram,
    host: &'a mut H,
    stack: Vec<Value>,
    output: String,
    steps: u64,
    max_steps: u64,
    arenas_entered: u32,
}

impl<'a, H: ThzHost> Vm<'a, H> {
    fn exec_chunk(
        &mut self,
        code: &[Op],
        locals: &mut BTreeMap<String, Value>,
    ) -> Result<Value, ThzError> {
        let mut ip = 0usize;
        while ip < code.len() {
            self.steps += 1;
            if self.steps > self.max_steps {
                return Err(ThzError::ExecutionBudgetExceeded(self.max_steps));
            }
            match &code[ip] {
                Op::PushInt(v) => self.stack.push(Value::Int(*v)),
                Op::PushFloat(v) => self.stack.push(Value::Float(*v)),
                Op::PushStr(s) => self.stack.push(Value::Str(s.clone())),
                Op::PushBool(b) => self.stack.push(Value::Bool(*b)),
                Op::PushNull => self.stack.push(Value::Null),
                Op::Load(name) => {
                    let v = locals
                        .get(&name.to_ascii_lowercase())
                        .cloned()
                        .unwrap_or(Value::Null);
                    self.stack.push(v);
                }
                Op::Store(name) => {
                    let v = self.stack.pop().unwrap_or(Value::Null);
                    locals.insert(name.to_ascii_lowercase(), v);
                }
                Op::Un(op) => {
                    let v = self.stack.pop().unwrap_or(Value::Null);
                    let res = match (op, v) {
                        (UnOp::Neg, Value::Int(n)) => Value::Int(-n),
                        (UnOp::Neg, Value::Float(f)) => Value::Float(-f),
                        (UnOp::Not, other) => Value::Bool(!other.as_bool()),
                        _ => return Err(ThzError::RuntimeError("invalid unary operand".into())),
                    };
                    self.stack.push(res);
                }
                Op::Bin(op) => {
                    let r = self.stack.pop().unwrap_or(Value::Null);
                    let l = self.stack.pop().unwrap_or(Value::Null);
                    let res = eval_bin(*op, l, r)?;
                    self.stack.push(res);
                }
                Op::Jump(target) => {
                    ip = *target;
                    continue;
                }
                Op::JumpIfFalse(target) => {
                    let cond = self.stack.pop().unwrap_or(Value::Null);
                    if !cond.as_bool() {
                        ip = *target;
                        continue;
                    }
                }
                Op::Print => {
                    let v = self.stack.pop().unwrap_or(Value::Null);
                    self.output.push_str(&v.display_str());
                    self.output.push('\n');
                }
                Op::CallOp { name, argc } => {
                    let mut args = Vec::with_capacity(*argc);
                    for _ in 0..*argc {
                        args.push(self.stack.pop().unwrap_or(Value::Null));
                    }
                    args.reverse();
                    let op_def = self
                        .prog
                        .ops
                        .iter()
                        .find(|o| o.name.eq_ignore_ascii_case(name))
                        .ok_or_else(|| ThzError::RuntimeError(format!("unknown operation '{}'", name)))?;
                    let mut fn_locals = BTreeMap::new();
                    for (idx, pname) in op_def.params.iter().enumerate() {
                        let val = args.get(idx).cloned().unwrap_or(Value::Null);
                        fn_locals.insert(pname.to_ascii_lowercase(), val);
                    }
                    let ret = self.exec_chunk(&op_def.code, &mut fn_locals)?;
                    self.stack.push(ret);
                }
                Op::CallMethod {
                    receiver,
                    method,
                    argc,
                } => {
                    let mut args = Vec::with_capacity(*argc);
                    for _ in 0..*argc {
                        args.push(self.stack.pop().unwrap_or(Value::Null));
                    }
                    args.reverse();
                    let ret = self.eval_stdlib(receiver, method, &args)?;
                    self.stack.push(ret);
                }
                Op::CreateStruct { name, fields } => {
                    let mut vals = Vec::with_capacity(fields.len());
                    for _ in 0..fields.len() {
                        vals.push(self.stack.pop().unwrap_or(Value::Null));
                    }
                    vals.reverse();
                    let mut map = BTreeMap::new();
                    for (fname, val) in fields.iter().zip(vals.into_iter()) {
                        map.insert(fname.to_ascii_lowercase(), val);
                    }
                    self.stack.push(Value::Struct {
                        name: name.clone(),
                        fields: map,
                    });
                }
                Op::GetField(field) => {
                    let target = self.stack.pop().unwrap_or(Value::Null);
                    match target {
                        Value::Struct { fields, .. } => {
                            let val = fields
                                .get(&field.to_ascii_lowercase())
                                .cloned()
                                .unwrap_or(Value::Null);
                            self.stack.push(val);
                        }
                        _ => return Err(ThzError::RuntimeError(format!("cannot read field '{}'", field))),
                    }
                }
                Op::CheckRequire(msg) | Op::CheckEnsure(msg) => {
                    let ok = self.stack.pop().unwrap_or(Value::Bool(false)).as_bool();
                    if !ok {
                        return Err(ThzError::ContractViolation(msg.clone()));
                    }
                }
                Op::EnterArena(_) => {
                    self.arenas_entered += 1;
                }
                Op::ExitArena => {}
                Op::ReturnVal => {
                    return Ok(self.stack.pop().unwrap_or(Value::Null));
                }
                Op::ReturnNull => {
                    return Ok(Value::Null);
                }
                Op::Pop => {
                    self.stack.pop();
                }
            }
            ip += 1;
        }
        Ok(Value::Null)
    }

    fn eval_stdlib(&mut self, recv: &str, method: &str, args: &[Value]) -> Result<Value, ThzError> {
        let r = recv.to_ascii_uppercase();
        let m = method.to_ascii_lowercase();
        match (r.as_str(), m.as_str()) {
            ("THZIO", "ler_arquivo") | ("THZIO", "read_file") => {
                let p = args.first().map(|v| v.display_str()).unwrap_or_default();
                let txt = self.host.read_file(&p).map_err(ThzError::RuntimeError)?;
                Ok(Value::Str(txt))
            }
            ("THZIO", "escrever_arquivo") | ("THZIO", "write_file") => {
                let p = args.first().map(|v| v.display_str()).unwrap_or_default();
                let d = args.get(1).map(|v| v.display_str()).unwrap_or_default();
                let n = self.host.write_file(&p, &d).map_err(ThzError::RuntimeError)?;
                Ok(Value::Int(n as i64))
            }
            ("THZIO", "existe") | ("THZIO", "exists") => {
                let p = args.first().map(|v| v.display_str()).unwrap_or_default();
                Ok(Value::Bool(self.host.file_exists(&p)))
            }
            ("THZSECURITY", "sha256") => {
                let txt = args.first().map(|v| v.display_str()).unwrap_or_default();
                Ok(Value::Str(self.host.sha256_hex(&txt)))
            }
            ("THZCONFIG", "sysctl") => {
                let key = args.first().map(|v| v.display_str()).unwrap_or_default();
                Ok(Value::Str(self.host.sysctl_get(&key).unwrap_or_default()))
            }
            ("THZCONFIG", "uptime") => Ok(Value::Int(self.host.uptime_secs() as i64)),
            ("TEXTO", "tamanho") | ("TEXTO", "len") => {
                let s = args.first().map(|v| v.display_str()).unwrap_or_default();
                Ok(Value::Int(s.chars().count() as i64))
            }
            ("TEXTO", "maiusculo") | ("TEXTO", "upper") => {
                let s = args.first().map(|v| v.display_str()).unwrap_or_default();
                Ok(Value::Str(s.to_uppercase()))
            }
            ("TEXTO", "minusculo") | ("TEXTO", "lower") => {
                let s = args.first().map(|v| v.display_str()).unwrap_or_default();
                Ok(Value::Str(s.to_lowercase()))
            }
            ("MATEMATICA", "abs") => match args.first() {
                Some(Value::Int(n)) => Ok(Value::Int(n.abs())),
                Some(Value::Float(f)) => Ok(Value::Float(f.abs())),
                _ => Ok(Value::Int(0)),
            },
            ("MATEMATICA", "max") => match (args.first(), args.get(1)) {
                (Some(Value::Int(a)), Some(Value::Int(b))) => Ok(Value::Int((*a).max(*b))),
                _ => Ok(Value::Int(0)),
            },
            ("MATEMATICA", "min") => match (args.first(), args.get(1)) {
                (Some(Value::Int(a)), Some(Value::Int(b))) => Ok(Value::Int((*a).min(*b))),
                _ => Ok(Value::Int(0)),
            },
            _ => Err(ThzError::RuntimeError(format!("unknown stdlib call {}.{}", recv, method))),
        }
    }
}

fn eval_bin(op: BinOp, l: Value, r: Value) -> Result<Value, ThzError> {
    match op {
        BinOp::Add => match (l, r) {
            (Value::Str(a), b) => Ok(Value::Str(format!("{}{}", a, b.display_str()))),
            (a, Value::Str(b)) => Ok(Value::Str(format!("{}{}", a.display_str(), b))),
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_add(b))),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float((a as f64) + b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + (b as f64))),
            _ => Err(ThzError::RuntimeError("invalid '+' operands".into())),
        },
        BinOp::Sub => match (l, r) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_sub(b))),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
            _ => Err(ThzError::RuntimeError("invalid '-' operands".into())),
        },
        BinOp::Mul => match (l, r) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_mul(b))),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
            _ => Err(ThzError::RuntimeError("invalid '*' operands".into())),
        },
        BinOp::Div => match (l, r) {
            (Value::Int(_), Value::Int(0)) => Err(ThzError::RuntimeError("division by zero".into())),
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a / b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a / b)),
            _ => Err(ThzError::RuntimeError("invalid '/' operands".into())),
        },
        BinOp::Mod => match (l, r) {
            (Value::Int(_), Value::Int(0)) => Err(ThzError::RuntimeError("modulo by zero".into())),
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a % b)),
            _ => Err(ThzError::RuntimeError("invalid '%' operands".into())),
        },
        BinOp::Eq => Ok(Value::Bool(l == r)),
        BinOp::Neq => Ok(Value::Bool(l != r)),
        BinOp::Lt => Ok(Value::Bool(cmp_ord(&l, &r)? < 0)),
        BinOp::Le => Ok(Value::Bool(cmp_ord(&l, &r)? <= 0)),
        BinOp::Gt => Ok(Value::Bool(cmp_ord(&l, &r)? > 0)),
        BinOp::Ge => Ok(Value::Bool(cmp_ord(&l, &r)? >= 0)),
        BinOp::And => Ok(Value::Bool(l.as_bool() && r.as_bool())),
        BinOp::Or => Ok(Value::Bool(l.as_bool() || r.as_bool())),
    }
}

fn cmp_ord(l: &Value, r: &Value) -> Result<i8, ThzError> {
    match (l, r) {
        (Value::Int(a), Value::Int(b)) => Ok(if a < b { -1 } else if a > b { 1 } else { 0 }),
        (Value::Float(a), Value::Float(b)) => Ok(if a < b { -1 } else if a > b { 1 } else { 0 }),
        (Value::Str(a), Value::Str(b)) => Ok(if a < b { -1 } else if a > b { 1 } else { 0 }),
        _ => Err(ThzError::RuntimeError("incomparable types".into())),
    }
}

pub fn execute_program<H: ThzHost>(
    prog: &CompiledProgram,
    host: &mut H,
    max_steps: u64,
) -> Result<VmRunReport, ThzError> {
    let mut vm = Vm {
        prog,
        host,
        stack: Vec::new(),
        output: String::new(),
        steps: 0,
        max_steps,
        arenas_entered: 0,
    };
    let mut locals = BTreeMap::new();
    let mut ret = vm.exec_chunk(&prog.main_code, &mut locals)?;

    // If top-level had no statements (only return), auto-run Principal / Main / first 0-arg op
    if prog.main_code.len() <= 1 {
        if let Some(entry) = prog
            .ops
            .iter()
            .find(|o| o.name.eq_ignore_ascii_case("Principal") || o.name.eq_ignore_ascii_case("Main"))
            .or_else(|| prog.ops.iter().find(|o| o.params.is_empty()))
        {
            let mut fn_locals = BTreeMap::new();
            ret = vm.exec_chunk(&entry.code, &mut fn_locals)?;
        }
    }

    Ok(VmRunReport {
        program_name: prog.name.clone(),
        output: vm.output,
        return_value: ret,
        steps_executed: vm.steps,
        arenas_entered: vm.arenas_entered,
    })
}
