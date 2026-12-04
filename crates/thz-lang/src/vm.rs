//! THZ-LANG Execution Engine (`no_std` + `alloc`):
//! Contracts (`EXIGE`/`GARANTE`/`INVARIANTE` with `∀` slice quantification),
//! `IDEMPOTENTE` O(1) cache, `RESULTADO`/`FALHAR_COM`/`ESCOLHA`, `CONSULTAR` (LINQ),
//! `USAR_BLOCO_MEMORIA` arenas, `BLOCO_COBOL` interop, and `ThzHost` syscalls.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::ast::*;
use crate::bytecode::CompiledProgram;
use crate::cobol::{execute_cobol, normalize_cobol_id, parse_cobol_block, CobolProgram};
use crate::decimal::DecimalFixo;
use crate::stdlib::{eval_stdlib, StdlibState};
use crate::value::{RecordInstance, SliceInstance, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThzError {
    ParseError(String),
    RuntimeError(String),
    ContractViolation(String),
    ExecutionBudgetExceeded(u64),
    PlatformLimitation(String),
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
            ThzError::PlatformLimitation(s) => write!(f, "PlatformLimitation: {}", s),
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

    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn append_file(&mut self, path: &str, data: &str) -> Result<usize, String> {
        let prev = self.read_file(path).unwrap_or_default();
        let mut next = prev;
        next.push_str(data);
        self.write_file(path, &next)
    }
    fn remove_file(&mut self, path: &str) -> Result<(), String> {
        Err(format!("remove_file unavailable: {}", path))
    }
    fn list_dir(&self, _path: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn mkdir_p(&mut self, _path: &str) -> Result<(), String> {
        Ok(())
    }
    fn epoch_secs(&self) -> u64 {
        1_796_393_000
    }
    fn random_u64(&mut self) -> u64 {
        0x5448_5A42_5344_0001
    }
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
        let h = crate::stdlib::sha256_raw(text.as_bytes());
        let mut s = String::with_capacity(64);
        for b in h {
            s.push_str(&format!("{:02x}", b));
        }
        s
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

enum Flow {
    None,
    Return(Value),
    Fail(Value),
}

struct Env {
    vars: BTreeMap<String, Value>,
}

impl Env {
    fn new() -> Self {
        Self {
            vars: BTreeMap::new(),
        }
    }
}

struct Interpreter<'a, H: ThzHost> {
    prog: Program,
    host: &'a mut H,
    stdlib: StdlibState,
    cobols: BTreeMap<String, CobolProgram>,
    idemp_cache: BTreeMap<String, Value>,
    globals: BTreeMap<String, Value>,
    output: String,
    steps: u64,
    max_steps: u64,
    arenas_entered: u32,
}

impl<'a, H: ThzHost> Interpreter<'a, H> {
    fn step(&mut self) -> Result<(), ThzError> {
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(ThzError::ExecutionBudgetExceeded(self.max_steps));
        }
        Ok(())
    }

    fn lookup_var(&self, env: &Env, name: &str) -> Option<Value> {
        let low = name.to_ascii_lowercase();
        env.vars
            .get(&low)
            .cloned()
            .or_else(|| self.globals.get(&low).cloned())
    }

    fn set_var(&mut self, env: &mut Env, name: &str, val: Value) {
        env.vars.insert(name.to_ascii_lowercase(), val);
    }

    fn check_struct_invariants(&mut self, struct_name: &str, rec: &Value) -> Result<(), ThzError> {
        let invariants = self
            .prog
            .structs
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(struct_name))
            .map(|s| s.invariants.clone())
            .unwrap_or_default();
        if invariants.is_empty() {
            return Ok(());
        }
        let mut inv_env = Env::new();
        if let Value::Record(rc) = rec {
            for (k, v) in &rc.borrow().fields {
                inv_env.vars.insert(k.to_ascii_lowercase(), v.clone());
            }
        }
        for inv in invariants {
            let ok = self.eval_expr(&inv, &mut inv_env)?.as_bool();
            if !ok {
                return Err(ThzError::ContractViolation(format!(
                    "Invariante violado em ESTRUTURA '{}'",
                    struct_name
                )));
            }
        }
        Ok(())
    }

    fn eval_contract_expr(&mut self, expr: &Expr, env: &mut Env) -> Result<bool, ThzError> {
        // Universal quantification ∀ over FATIA[Registro] parameters:
        // If `expr` accesses `<slice_var>.<field>`, check `expr` for every element of `<slice_var>`.
        let mut slice_var: Option<String> = None;
        find_first_slice_field_var(expr, env, &mut slice_var);
        if let Some(sv) = slice_var {
            if let Some(Value::Slice(rc)) = self.lookup_var(env, &sv) {
                let elems = rc.borrow().elems.clone();
                for elem in elems {
                    let mut sub_env = Env {
                        vars: env.vars.clone(),
                    };
                    sub_env.vars.insert(sv.to_ascii_lowercase(), elem);
                    if !self.eval_expr(expr, &mut sub_env)?.as_bool() {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
        }
        Ok(self.eval_expr(expr, env)?.as_bool())
    }

    fn call_operation(
        &mut self,
        op_name: &str,
        rule_hint: Option<&str>,
        arg_vals: Vec<Value>,
        arg_var_names: &[Option<String>],
        caller_env: Option<&mut Env>,
    ) -> Result<Value, ThzError> {
        self.step()?;

        // Check embedded COBOL: COBOL.<ID>(...)
        if rule_hint.map(|r| r.eq_ignore_ascii_case("COBOL")).unwrap_or(false) {
            let key = normalize_cobol_id(op_name);
            let cobol_prog = self
                .cobols
                .get(&key)
                .cloned()
                .ok_or_else(|| ThzError::RuntimeError(format!("PROGRAM-ID COBOL '{}' não encontrado", op_name)))?;
            let (ret, updated) =
                execute_cobol(&cobol_prog, &arg_vals, &mut self.output).map_err(ThzError::RuntimeError)?;
            if let Some(c_env) = caller_env {
                for (idx, val) in updated {
                    if let Some(Some(vname)) = arg_var_names.get(idx) {
                        self.set_var(c_env, vname, val);
                    }
                }
            }
            return Ok(ret);
        }

        let op_def = self
            .prog
            .operations
            .iter()
            .find(|o| {
                o.name.eq_ignore_ascii_case(op_name)
                    && match (rule_hint, &o.rule_name) {
                        (Some(rh), Some(rn)) => rn.eq_ignore_ascii_case(rh),
                        (Some(_), None) => false,
                        (None, _) => true,
                    }
            })
            .cloned()
            .ok_or_else(|| ThzError::RuntimeError(format!("operação desconhecida '{}'", op_name)))?;

        // Idempotency O(1) cache lookup
        let cache_key = if op_def.idempotent {
            let args_sig: Vec<String> = arg_vals.iter().map(|v| v.display_str()).collect();
            let k = format!(
                "{}:{}:({})",
                op_def.idempotency_key.as_deref().unwrap_or(""),
                op_def.name.to_ascii_lowercase(),
                args_sig.join(",")
            );
            if let Some(cached) = self.idemp_cache.get(&k) {
                return Ok(cached.clone());
            }
            Some(k)
        } else {
            None
        };

        let mut fn_env = Env::new();
        for (idx, (pname, pty)) in op_def.params.iter().enumerate() {
            let raw = arg_vals.get(idx).cloned().unwrap_or(Value::Null);
            fn_env
                .vars
                .insert(pname.to_ascii_lowercase(), raw.coerce_to_type(pty));
        }

        // Preconditions (EXIGE)
        for req in &op_def.requires {
            if !self.eval_contract_expr(req, &mut fn_env)? {
                return Err(ThzError::ContractViolation(format!(
                    "EXIGE falhou em '{}'",
                    op_def.name
                )));
            }
        }

        let mut ret_val = Value::Null;
        let mut is_failure = false;
        match self.exec_stmts(&op_def.body, &mut fn_env)? {
            Flow::Return(v) => ret_val = v,
            Flow::Fail(err_v) => {
                is_failure = true;
                ret_val = Value::Result {
                    ok: false,
                    val: Box::new(err_v),
                };
            }
            Flow::None => {}
        }

        let declares_result = matches!(op_def.return_type, Some(TypeSpec::Resultado(_, _)));
        if !is_failure {
            // Postconditions (GARANTE) evaluated on success path with `RESULTADO` bound
            fn_env.vars.insert("resultado".into(), ret_val.clone());
            for ens in &op_def.ensures {
                if !self.eval_contract_expr(ens, &mut fn_env)? {
                    return Err(ThzError::ContractViolation(format!(
                        "GARANTE falhou em '{}'",
                        op_def.name
                    )));
                }
            }
            if declares_result && !matches!(ret_val, Value::Result { .. }) {
                ret_val = Value::Result {
                    ok: true,
                    val: Box::new(ret_val),
                };
            } else if let Some(ref rt) = op_def.return_type {
                ret_val = ret_val.coerce_to_type(rt);
            }
        }

        if let Some(ck) = cache_key {
            self.idemp_cache.insert(ck, ret_val.clone());
        }
        Ok(ret_val)
    }

    fn exec_stmts(&mut self, stmts: &[Stmt], env: &mut Env) -> Result<Flow, ThzError> {
        for st in stmts {
            match self.exec_stmt(st, env)? {
                Flow::None => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::None)
    }

    fn exec_stmt(&mut self, st: &Stmt, env: &mut Env) -> Result<Flow, ThzError> {
        self.step()?;
        match st {
            Stmt::VarDecl { name, ty, value } => {
                let mut v = self.eval_expr(value, env)?;
                if let Some(t) = ty {
                    v = v.coerce_to_type(t);
                }
                self.set_var(env, name, v);
            }
            Stmt::Assign { target, value } => {
                let v = self.eval_expr(value, env)?;
                match target {
                    AssignTarget::Var(n) => {
                        self.set_var(env, n, v);
                    }
                    AssignTarget::Field(tgt_expr, field) => {
                        let rec = self.eval_expr(tgt_expr, env)?;
                        if let Value::Record(ref rc) = rec {
                            let sname = {
                                let mut r = rc.borrow_mut();
                                let low = field.to_ascii_lowercase();
                                if let Some((_, slot)) =
                                    r.fields.iter_mut().find(|(k, _)| k.to_ascii_lowercase() == low)
                                {
                                    *slot = v;
                                } else {
                                    r.fields.push((field.clone(), v));
                                }
                                r.struct_name.clone()
                            };
                            self.check_struct_invariants(&sname, &rec)?;
                        } else {
                            return Err(ThzError::RuntimeError(format!(
                                "não é possível atribuir ao campo '{}'",
                                field
                            )));
                        }
                    }
                    AssignTarget::Index(tgt_expr, idx_expr) => {
                        let sl = self.eval_expr(tgt_expr, env)?;
                        let idx = self.eval_expr(idx_expr, env)?.to_int().unwrap_or(0) as usize;
                        if let Value::Slice(ref rc) = sl {
                            let mut s = rc.borrow_mut();
                            if idx < s.elems.len() {
                                s.elems[idx] = v;
                            } else {
                                return Err(ThzError::RuntimeError("índice fora dos limites da FATIA".into()));
                            }
                        }
                    }
                }
            }
            Stmt::Print(e) => {
                let v = self.eval_expr(e, env)?;
                self.output.push_str(&v.display_str());
                self.output.push('\n');
            }
            Stmt::Read(var) => {
                let line = self.host.read_line().unwrap_or_default();
                let cur = self.lookup_var(env, var).unwrap_or(Value::Str(String::new()));
                let val = match cur {
                    Value::Int(_) => Value::Int(line.trim().parse::<i128>().unwrap_or(0)),
                    Value::Decimal(d) => DecimalFixo::from_str_exact(line.trim(), Some(d.scale))
                        .map(Value::Decimal)
                        .unwrap_or(Value::Decimal(DecimalFixo::ZERO)),
                    _ => Value::Str(line.trim_end_matches(&['\r', '\n'][..]).to_string()),
                };
                self.set_var(env, var, val);
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let ok = self.eval_expr(cond, env)?.as_bool();
                let branch = if ok { then_body } else { else_body };
                match self.exec_stmts(branch, env)? {
                    Flow::None => {}
                    flow => return Ok(flow),
                }
            }
            Stmt::While { cond, body } => {
                while self.eval_expr(cond, env)?.as_bool() {
                    self.step()?;
                    match self.exec_stmts(body, env)? {
                        Flow::None => {}
                        flow => return Ok(flow),
                    }
                }
            }
            Stmt::ForRange {
                var,
                start,
                end,
                step,
                body,
                ..
            } => {
                let mut cur = self.eval_expr(start, env)?.to_int().unwrap_or(0);
                let end_v = self.eval_expr(end, env)?.to_int().unwrap_or(0);
                let st_v = match step {
                    Some(s) => self.eval_expr(s, env)?.to_int().unwrap_or(1),
                    None => 1,
                };
                if st_v == 0 {
                    return Err(ThzError::RuntimeError("PASSO não pode ser zero".into()));
                }
                while (st_v > 0 && cur <= end_v) || (st_v < 0 && cur >= end_v) {
                    self.step()?;
                    self.set_var(env, var, Value::Int(cur));
                    match self.exec_stmts(body, env)? {
                        Flow::None => {}
                        flow => return Ok(flow),
                    }
                    cur = cur.saturating_add(st_v);
                }
            }
            Stmt::ForEach { var, iter, body, .. } => {
                let col = self.eval_expr(iter, env)?;
                let elems = match col {
                    Value::Slice(rc) => rc.borrow().elems.clone(),
                    _ => Vec::new(),
                };
                for item in elems {
                    self.step()?;
                    self.set_var(env, var, item);
                    match self.exec_stmts(body, env)? {
                        Flow::None => {}
                        flow => return Ok(flow),
                    }
                }
            }
            Stmt::Arena { body, .. } => {
                self.arenas_entered += 1;
                match self.exec_stmts(body, env)? {
                    Flow::None => {}
                    flow => return Ok(flow),
                }
            }
            Stmt::Return(opt) => {
                let v = match opt {
                    Some(e) => self.eval_expr(e, env)?,
                    None => Value::Null,
                };
                return Ok(Flow::Return(v));
            }
            Stmt::Fail(e) => {
                let v = self.eval_expr(e, env)?;
                return Ok(Flow::Fail(v));
            }
            Stmt::Match { expr, arms } => {
                let val = self.eval_expr(expr, env)?;
                for arm in arms {
                    match arm {
                        MatchArm::Success(bind, body) => {
                            if let Value::Result { ok: true, val: inner } = &val {
                                self.set_var(env, bind, (**inner).clone());
                                return self.exec_stmts(body, env);
                            }
                        }
                        MatchArm::Error(bind, body) => {
                            if let Value::Result { ok: false, val: inner } = &val {
                                self.set_var(env, bind, (**inner).clone());
                                return self.exec_stmts(body, env);
                            }
                        }
                        MatchArm::Value(pat, body) => {
                            let pv = self.eval_expr(pat, env)?;
                            if val == pv {
                                return self.exec_stmts(body, env);
                            }
                        }
                        MatchArm::Else(body) => {
                            return self.exec_stmts(body, env);
                        }
                    }
                }
            }
            Stmt::TryCatch {
                try_body,
                err_var,
                catch_body,
            } => {
                match self.exec_stmts(try_body, env) {
                    Ok(Flow::None) => {}
                    Ok(flow) => return Ok(flow),
                    Err(e) => {
                        self.set_var(env, err_var, Value::Str(format!("{}", e)));
                        return self.exec_stmts(catch_body, env);
                    }
                }
            }
            Stmt::ExprStmt(e) => {
                let _ = self.eval_expr(e, env)?;
            }
        }
        Ok(Flow::None)
    }

    fn eval_expr(&mut self, expr: &Expr, env: &mut Env) -> Result<Value, ThzError> {
        self.step()?;
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Decimal(s) => DecimalFixo::from_str_exact(s, None)
                .map(Value::Decimal)
                .map_err(ThzError::RuntimeError),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Null => Ok(Value::Null),
            Expr::Ident(id) => Ok(self.lookup_var(env, id).unwrap_or(Value::Null)),
            Expr::Unary(op, inner) => {
                let v = self.eval_expr(inner, env)?;
                match (op, v) {
                    (UnOp::Neg, Value::Int(n)) => Ok(Value::Int(-n)),
                    (UnOp::Neg, Value::Decimal(d)) => Ok(Value::Decimal(d.neg())),
                    (UnOp::Not, other) => Ok(Value::Bool(!other.as_bool())),
                    _ => Err(ThzError::RuntimeError("operando unário inválido".into())),
                }
            }
            Expr::Binary(BinOp::And, l, r) => {
                let lv = self.eval_expr(l, env)?;
                if !lv.as_bool() {
                    Ok(Value::Bool(false))
                } else {
                    Ok(Value::Bool(self.eval_expr(r, env)?.as_bool()))
                }
            }
            Expr::Binary(BinOp::Or, l, r) => {
                let lv = self.eval_expr(l, env)?;
                if lv.as_bool() {
                    Ok(Value::Bool(true))
                } else {
                    Ok(Value::Bool(self.eval_expr(r, env)?.as_bool()))
                }
            }
            Expr::Binary(op, l, r) => {
                let lv = self.eval_expr(l, env)?;
                let rv = self.eval_expr(r, env)?;
                eval_binary(*op, lv, rv)
            }
            Expr::SliceLit(items) => {
                let mut vals = Vec::with_capacity(items.len());
                for it in items {
                    vals.push(self.eval_expr(it, env)?);
                }
                Ok(Value::Slice(Rc::new(RefCell::new(SliceInstance {
                    inner_type: "QUALQUER".into(),
                    elems: vals,
                }))))
            }
            Expr::CreateStruct {
                struct_name,
                fields,
            } => {
                let struct_def = self
                    .prog
                    .structs
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case(struct_name))
                    .cloned();
                let mut map_fields: Vec<(String, Value)> = Vec::new();
                for (idx, (fname_opt, fexpr)) in fields.iter().enumerate() {
                    let mut v = self.eval_expr(fexpr, env)?;
                    let resolved_name = match fname_opt {
                        Some(n) => n.clone(),
                        None => struct_def
                            .as_ref()
                            .and_then(|sd| sd.fields.get(idx).map(|(n, _)| n.clone()))
                            .unwrap_or_else(|| format!("field_{}", idx)),
                    };
                    if let Some(ref sd) = struct_def {
                        if let Some((_, ty)) = sd
                            .fields
                            .iter()
                            .find(|(fnm, _)| fnm.eq_ignore_ascii_case(&resolved_name))
                        {
                            v = v.coerce_to_type(ty);
                        }
                    }
                    map_fields.push((resolved_name, v));
                }
                let rec = Value::Record(Rc::new(RefCell::new(RecordInstance {
                    struct_name: struct_name.clone(),
                    fields: map_fields,
                })));
                self.check_struct_invariants(struct_name, &rec)?;
                Ok(rec)
            }
            Expr::ResultWrap { ok, inner } => {
                let iv = self.eval_expr(inner, env)?;
                Ok(Value::Result {
                    ok: *ok,
                    val: Box::new(iv),
                })
            }
            Expr::FieldAccess { target, field } => {
                let tv = self.eval_expr(target, env)?;
                match tv {
                    Value::Record(rc) => {
                        let low = field.to_ascii_lowercase();
                        Ok(rc
                            .borrow()
                            .fields
                            .iter()
                            .find(|(k, _)| k.to_ascii_lowercase() == low)
                            .map(|(_, v)| v.clone())
                            .unwrap_or(Value::Null))
                    }
                    _ => Err(ThzError::RuntimeError(format!(
                        "não é possível ler campo '{}'",
                        field
                    ))),
                }
            }
            Expr::Index { target, index } => {
                let tv = self.eval_expr(target, env)?;
                let idx = self.eval_expr(index, env)?.to_int().unwrap_or(0) as usize;
                match tv {
                    Value::Slice(rc) => Ok(rc.borrow().elems.get(idx).cloned().unwrap_or(Value::Null)),
                    Value::Str(s) => Ok(s
                        .chars()
                        .nth(idx)
                        .map(|c| Value::Str(c.to_string()))
                        .unwrap_or(Value::Null)),
                    _ => Err(ThzError::RuntimeError("indexação requer FATIA ou TEXTO".into())),
                }
            }
            Expr::Call { name, args } => {
                let mut vals = Vec::with_capacity(args.len());
                let mut var_names = Vec::with_capacity(args.len());
                for a in args {
                    var_names.push(if let Expr::Ident(id) = a {
                        Some(id.clone())
                    } else {
                        None
                    });
                    vals.push(self.eval_expr(a, env)?);
                }
                self.call_operation(name, None, vals, &var_names, Some(env))
            }
            Expr::MethodCall {
                target,
                method,
                args,
            } => {
                let mut vals = Vec::with_capacity(args.len());
                let mut var_names = Vec::with_capacity(args.len());
                for a in args {
                    var_names.push(if let Expr::Ident(id) = a {
                        Some(id.clone())
                    } else {
                        None
                    });
                    vals.push(self.eval_expr(a, env)?);
                }

                // RuleName.OpName(...) or COBOL.PROC(...) or StdlibNamespace.fn(...)
                if let Expr::Ident(ns) = target.as_ref() {
                    if ns.eq_ignore_ascii_case("COBOL") {
                        return self.call_operation(method, Some("COBOL"), vals, &var_names, Some(env));
                    }
                    let is_rule_op = self.prog.operations.iter().any(|o| {
                        o.name.eq_ignore_ascii_case(method)
                            && o.rule_name
                                .as_ref()
                                .map(|r| r.eq_ignore_ascii_case(ns))
                                .unwrap_or(false)
                    });
                    if is_rule_op {
                        return self.call_operation(method, Some(ns), vals, &var_names, Some(env));
                    }
                    return eval_stdlib(ns, method, &vals, self.host, &mut self.stdlib);
                }
                Err(ThzError::RuntimeError(format!(
                    "chamada de método não suportada: .{}()",
                    method
                )))
            }
            Expr::Query {
                source,
                filter,
                order_by,
                skip,
                limit,
                ..
            } => {
                let src_val = self.eval_expr(source, env)?;
                let mut items = match src_val {
                    Value::Slice(rc) => rc.borrow().elems.clone(),
                    _ => return Err(ThzError::RuntimeError("CONSULTAR exige FATIA".into())),
                };

                if let Some(pred) = filter {
                    let mut filtered = Vec::new();
                    for item in items {
                        let mut q_env = Env {
                            vars: env.vars.clone(),
                        };
                        if let Value::Record(ref rc) = item {
                            for (k, v) in &rc.borrow().fields {
                                q_env.vars.insert(k.to_ascii_lowercase(), v.clone());
                            }
                        } else {
                            q_env.vars.insert("item".into(), item.clone());
                        }
                        if self.eval_expr(pred, &mut q_env)?.as_bool() {
                            filtered.push(item);
                        }
                    }
                    items = filtered;
                }

                if let Some((field, desc)) = order_by {
                    let fl = field.to_ascii_lowercase();
                    items.sort_by(|a, b| {
                        let fa = extract_field(a, &fl);
                        let fb = extract_field(b, &fl);
                        let ord = compare_values(&fa, &fb);
                        if *desc { ord.reverse() } else { ord }
                    });
                }

                if let Some(sk) = skip {
                    let n = self.eval_expr(sk, env)?.to_int().unwrap_or(0).max(0) as usize;
                    if n >= items.len() {
                        items.clear();
                    } else {
                        items = items.split_off(n);
                    }
                }

                if let Some(lim) = limit {
                    let n = self.eval_expr(lim, env)?.to_int().unwrap_or(0).max(0) as usize;
                    items.truncate(n);
                }

                Ok(Value::Slice(Rc::new(RefCell::new(SliceInstance {
                    inner_type: "QUERY".into(),
                    elems: items,
                }))))
            }
        }
    }
}

fn find_first_slice_field_var(expr: &Expr, env: &Env, found: &mut Option<String>) {
    if found.is_some() {
        return;
    }
    match expr {
        Expr::FieldAccess { target, .. } => {
            if let Expr::Ident(id) = target.as_ref() {
                if matches!(env.vars.get(&id.to_ascii_lowercase()), Some(Value::Slice(_))) {
                    *found = Some(id.clone());
                    return;
                }
            }
            find_first_slice_field_var(target, env, found);
        }
        Expr::Unary(_, e) => find_first_slice_field_var(e, env, found),
        Expr::Binary(_, l, r) => {
            find_first_slice_field_var(l, env, found);
            find_first_slice_field_var(r, env, found);
        }
        _ => {}
    }
}

fn extract_field(v: &Value, field_low: &str) -> Value {
    match v {
        Value::Record(rc) => rc
            .borrow()
            .fields
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == field_low)
            .map(|(_, fv)| fv.clone())
            .unwrap_or(Value::Null),
        _ => v.clone(),
    }
}

fn compare_values(a: &Value, b: &Value) -> core::cmp::Ordering {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(y),
        (Value::Decimal(x), Value::Decimal(y)) => x.cmp_math(*y),
        (Value::Int(x), Value::Decimal(y)) => DecimalFixo::from_int(*x, y.scale).cmp_math(*y),
        (Value::Decimal(x), Value::Int(y)) => x.cmp_math(DecimalFixo::from_int(*y, x.scale)),
        (Value::Str(x), Value::Str(y)) => x.cmp(y),
        (Value::Date(x), Value::Date(y)) => x.cmp(y),
        _ => a.display_str().cmp(&b.display_str()),
    }
}

fn eval_binary(op: BinOp, l: Value, r: Value) -> Result<Value, ThzError> {
    if op == BinOp::Add && (matches!(l, Value::Str(_)) || matches!(r, Value::Str(_))) {
        return Ok(Value::Str(format!("{}{}", l.display_str(), r.display_str())));
    }
    match op {
        BinOp::Eq => Ok(Value::Bool(l == r)),
        BinOp::Neq => Ok(Value::Bool(l != r)),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let ord = compare_values(&l, &r);
            let b = match op {
                BinOp::Lt => ord == core::cmp::Ordering::Less,
                BinOp::Le => ord != core::cmp::Ordering::Greater,
                BinOp::Gt => ord == core::cmp::Ordering::Greater,
                BinOp::Ge => ord != core::cmp::Ordering::Less,
                _ => false,
            };
            Ok(Value::Bool(b))
        }
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
            if let (Value::Int(a), Value::Int(b)) = (&l, &r) {
                return match op {
                    BinOp::Add => Ok(Value::Int(a.saturating_add(*b))),
                    BinOp::Sub => Ok(Value::Int(a.saturating_sub(*b))),
                    BinOp::Mul => Ok(Value::Int(a.saturating_mul(*b))),
                    BinOp::Div => {
                        if *b == 0 {
                            Err(ThzError::RuntimeError("divisão por zero".into()))
                        } else {
                            Ok(Value::Int(a / b))
                        }
                    }
                    BinOp::Mod => {
                        if *b == 0 {
                            Err(ThzError::RuntimeError("módulo por zero".into()))
                        } else {
                            Ok(Value::Int(a % b))
                        }
                    }
                    _ => unreachable!(),
                };
            }
            if let (Some(da), Some(db)) = (l.to_decimal(), r.to_decimal()) {
                return match op {
                    BinOp::Add => Ok(Value::Decimal(da.add(db))),
                    BinOp::Sub => Ok(Value::Decimal(da.sub(db))),
                    BinOp::Mul => Ok(Value::Decimal(da.mul(db))),
                    BinOp::Div => da.div(db).map(Value::Decimal).map_err(ThzError::RuntimeError),
                    BinOp::Mod => Err(ThzError::RuntimeError("módulo não suportado em DECIMAL".into())),
                    _ => unreachable!(),
                };
            }
            Err(ThzError::RuntimeError("operandos incompatíveis para operador aritmético".into()))
        }
        BinOp::And | BinOp::Or => unreachable!(),
    }
}

pub fn execute_program<H: ThzHost>(
    compiled: &CompiledProgram,
    host: &mut H,
    max_steps: u64,
) -> Result<VmRunReport, ThzError> {
    let mut prog = compiled.program.clone();

    // Resolve IMPORTAR ... DE "path.thz"
    let imports = prog.imports.clone();
    for imp in imports {
        if let Ok(imp_src) = host.read_file(&imp.path) {
            if let Ok(imp_comp) = crate::check_source(&imp_src) {
                prog.structs.extend(imp_comp.program.structs);
                prog.enums.extend(imp_comp.program.enums);
                prog.rules.extend(imp_comp.program.rules);
                prog.operations.extend(imp_comp.program.operations);
                prog.cobol_blocks.extend(imp_comp.program.cobol_blocks);
            }
        }
    }

    let mut globals = BTreeMap::new();
    for en in &prog.enums {
        for var in &en.variants {
            globals.insert(
                var.to_ascii_lowercase(),
                Value::Enum {
                    enum_name: en.name.clone(),
                    variant: var.clone(),
                },
            );
        }
    }

    let mut cobols = BTreeMap::new();
    for raw in &prog.cobol_blocks {
        if let Some(cp) = parse_cobol_block(raw) {
            cobols.insert(cp.normalized_id.clone(), cp);
        }
    }

    let version = prog
        .metadata
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("VERSAO") || k.eq_ignore_ascii_case("VERSION"))
        .map(|(_, v)| v.as_str())
        .unwrap_or("1.0.0")
        .to_string();
    let author = prog
        .metadata
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("AUTOR") || k.eq_ignore_ascii_case("AUTHOR"))
        .map(|(_, v)| v.as_str())
        .unwrap_or("THZ-LANG")
        .to_string();

    let stdlib = StdlibState::new(&prog.name, &version, &author, "pt-BR");
    let prog_name = prog.name.clone();
    let top_stmts = prog.top_stmts.clone();
    let has_principal = prog
        .operations
        .iter()
        .find(|o| o.name.eq_ignore_ascii_case("Principal") || o.name.eq_ignore_ascii_case("Main"))
        .map(|o| o.name.clone());

    let mut interp = Interpreter {
        prog,
        host,
        stdlib,
        cobols,
        idemp_cache: BTreeMap::new(),
        globals,
        output: String::new(),
        steps: 0,
        max_steps,
        arenas_entered: 0,
    };

    let mut top_env = Env::new();
    let mut ret = Value::Null;
    if !top_stmts.is_empty() {
        match interp.exec_stmts(&top_stmts, &mut top_env)? {
            Flow::Return(v) | Flow::Fail(v) => ret = v,
            Flow::None => {}
        }
    } else if let Some(entry) = has_principal {
        ret = interp.call_operation(&entry, None, Vec::new(), &[], None)?;
    }

    Ok(VmRunReport {
        program_name: prog_name,
        output: interp.output,
        return_value: ret,
        steps_executed: interp.steps,
        arenas_entered: interp.arenas_entered,
    })
}
