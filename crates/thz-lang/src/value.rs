//! Runtime `ValorThz` representation (12 classes) with reference-shared
//! records & slices (`Rc<RefCell<...>>`).

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::ast::TypeSpec;
use crate::datetime::{DataHoraThz, DataThz};
use crate::decimal::{DecimalFixo, Monetario, RoundingMode};

#[derive(Clone, Debug)]
pub struct RecordInstance {
    pub struct_name: String,
    pub fields: Vec<(String, Value)>,
}

#[derive(Clone, Debug)]
pub struct SliceInstance {
    pub inner_type: String,
    pub elems: Vec<Value>,
}

#[derive(Clone, Debug)]
pub enum Value {
    Int(i128),
    Decimal(DecimalFixo),
    Monetario(Monetario),
    Str(String),
    Bool(bool),
    Null,
    Enum {
        enum_name: String,
        variant: String,
    },
    Result {
        ok: bool,
        val: Box<Value>,
    },
    Record(Rc<RefCell<RecordInstance>>),
    Slice(Rc<RefCell<SliceInstance>>),
    Date(DataThz),
    DateTime(DataHoraThz),
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Decimal(a), Value::Decimal(b)) => a == b,
            (Value::Int(a), Value::Decimal(b)) => DecimalFixo::from_int(*a, b.scale) == *b,
            (Value::Decimal(a), Value::Int(b)) => *a == DecimalFixo::from_int(*b, a.scale),
            (Value::Monetario(a), Value::Monetario(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Null, Value::Null) => true,
            (
                Value::Enum {
                    enum_name: e1,
                    variant: v1,
                },
                Value::Enum {
                    enum_name: e2,
                    variant: v2,
                },
            ) => e1.eq_ignore_ascii_case(e2) && v1.eq_ignore_ascii_case(v2),
            (Value::Result { ok: o1, val: v1 }, Value::Result { ok: o2, val: v2 }) => {
                o1 == o2 && v1 == v2
            }
            (Value::Date(a), Value::Date(b)) => a == b,
            (Value::DateTime(a), Value::DateTime(b)) => a == b,
            (Value::Record(a), Value::Record(b)) => {
                if Rc::ptr_eq(a, b) {
                    return true;
                }
                let ra = a.borrow();
                let rb = b.borrow();
                ra.struct_name.eq_ignore_ascii_case(&rb.struct_name) && ra.fields == rb.fields
            }
            (Value::Slice(a), Value::Slice(b)) => {
                Rc::ptr_eq(a, b) || a.borrow().elems == b.borrow().elems
            }
            _ => false,
        }
    }
}

impl Value {
    pub fn as_bool(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Decimal(d) => d.scaled != 0,
            Value::Monetario(m) => m.valor.scaled != 0,
            Value::Str(s) => !s.is_empty(),
            Value::Null => false,
            Value::Enum { .. } | Value::Date(_) | Value::DateTime(_) | Value::Record(_) => true,
            Value::Result { ok, .. } => *ok,
            Value::Slice(s) => !s.borrow().elems.is_empty(),
        }
    }

    pub fn display_str(&self) -> String {
        match self {
            Value::Int(n) => format!("{}", n),
            Value::Decimal(d) => d.format_str(),
            Value::Monetario(m) => m.format_str(),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => {
                if *b {
                    "VERDADEIRO".into()
                } else {
                    "FALSO".into()
                }
            }
            Value::Null => "NULO".into(),
            Value::Enum { variant, .. } => variant.clone(),
            Value::Result { ok, val } => {
                if *ok {
                    format!("SUCESSO({})", val.display_str())
                } else {
                    format!("ERRO({})", val.display_str())
                }
            }
            Value::Record(rc) => {
                let r = rc.borrow();
                let mut parts = Vec::new();
                for (k, v) in &r.fields {
                    parts.push(format!("{}: {}", k, v.display_str()));
                }
                format!("{}{{{}}}", r.struct_name, parts.join(", "))
            }
            Value::Slice(rc) => {
                let s = rc.borrow();
                let mut parts = Vec::new();
                for e in &s.elems {
                    parts.push(e.display_str());
                }
                format!("[{}]", parts.join(", "))
            }
            Value::Date(d) => d.format_iso(),
            Value::DateTime(dt) => dt.format_iso(),
        }
    }

    pub fn to_decimal(&self) -> Option<DecimalFixo> {
        match self {
            Value::Decimal(d) => Some(*d),
            Value::Int(n) => Some(DecimalFixo::from_int(*n, 0)),
            Value::Monetario(m) => Some(m.valor),
            Value::Str(s) => DecimalFixo::from_str_exact(s, None).ok(),
            _ => None,
        }
    }

    pub fn to_int(&self) -> Option<i128> {
        match self {
            Value::Int(n) => Some(*n),
            Value::Decimal(d) => {
                let res = d.rescale(0, RoundingMode::Truncate);
                Some(res.scaled)
            }
            Value::Bool(b) => Some(if *b { 1 } else { 0 }),
            Value::Str(s) => s.trim().parse::<i128>().ok(),
            _ => None,
        }
    }

    pub fn coerce_to_type(&self, ty: &TypeSpec) -> Value {
        match ty {
            TypeSpec::Decimal { scale, .. } => match self {
                Value::Decimal(d) => Value::Decimal(d.rescale(*scale, RoundingMode::BankersHalfEven)),
                Value::Int(n) => Value::Decimal(DecimalFixo::from_int(*n, *scale)),
                Value::Str(s) => DecimalFixo::from_str_exact(s, Some(*scale))
                    .map(Value::Decimal)
                    .unwrap_or_else(|_| self.clone()),
                _ => self.clone(),
            },
            TypeSpec::Monetario(cur) => match self {
                Value::Decimal(d) => Value::Monetario(Monetario::new(*d, cur)),
                Value::Int(n) => Value::Monetario(Monetario::new(DecimalFixo::from_int(*n, 2), cur)),
                Value::Monetario(m) => Value::Monetario(m.clone()),
                _ => self.clone(),
            },
            TypeSpec::Inteiro => match self {
                Value::Int(_) => self.clone(),
                Value::Decimal(d) => Value::Int(d.rescale(0, RoundingMode::Truncate).scaled),
                _ => self.clone(),
            },
            TypeSpec::Texto => Value::Str(self.display_str()),
            _ => self.clone(),
        }
    }
}
