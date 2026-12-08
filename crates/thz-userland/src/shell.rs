//! POSIX / BSD `/bin/sh` shell interpreter with quotes, variables,
//! pipelines (`|`), redirections (`>`, `>>`, `<`), and command chaining (`;`, `&&`).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_abi::Syscall;
use thz_kernel::{Kernel, Vfs};

use crate::utils::run_utility;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppLaunch {
    Terminal,
    Files(Option<String>),
    Editor(Option<String>),
    Sysmon,
    Bench,
    Reverse(Option<String>),
    EscPos,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellAction {
    StartWayland,
    LaunchApp(AppLaunch),
    Reboot,
    Halt,
}

#[derive(Clone, Debug)]
pub struct ShellExecResult {
    pub exit_code: i32,
    pub output: String,
    pub action: Option<ShellAction>,
}

pub struct ShellSession {
    pub cwd: String,
    pub env: BTreeMap<String, String>,
    pub history: Vec<String>,
    pub last_status: i32,
}

impl ShellSession {
    pub fn new() -> Self {
        let mut env = BTreeMap::new();
        env.insert("PATH".into(), "/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/bin".into());
        env.insert("HOME".into(), "/home/root".into());
        env.insert("PWD".into(), "/home/root".into());
        env.insert("USER".into(), "root".into());
        env.insert("TERM".into(), "xterm-256color".into());
        env.insert("WAYLAND_DISPLAY".into(), "wayland-0".into());
        Self {
            cwd: "/home/root".into(),
            env,
            history: Vec::new(),
            last_status: 0,
        }
    }

    pub fn prompt(&self) -> String {
        let short_cwd = if self.cwd == "/home/root" {
            "~"
        } else {
            self.cwd.as_str()
        };
        format!("root@thz-bsd:{} # ", short_cwd)
    }

    pub fn execute_line(&mut self, line: &str, kernel: &mut Kernel) -> ShellExecResult {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return ShellExecResult {
                exit_code: 0,
                output: String::new(),
                action: None,
            };
        }
        if self.history.last().map(|s| s.as_str()) != Some(trimmed) {
            self.history.push(trimmed.to_string());
            if self.history.len() > 200 {
                self.history.remove(0);
            }
        }

        let mut total_output = String::new();
        let mut final_action = None;
        let chains = split_chains(trimmed);
        for (op, cmd_segment) in chains {
            if op == ChainOp::And && self.last_status != 0 {
                continue;
            }
            let res = self.execute_pipeline(cmd_segment.trim(), kernel);
            self.last_status = res.exit_code;
            total_output.push_str(&res.output);
            if res.action.is_some() {
                final_action = res.action;
            }
        }

        ShellExecResult {
            exit_code: self.last_status,
            output: total_output,
            action: final_action,
        }
    }

    pub fn execute_script(&mut self, script: &str, kernel: &mut Kernel) -> ShellExecResult {
        let mut out = String::new();
        let mut code = 0;
        let mut action = None;
        for line in script.lines() {
            let res = self.execute_line(line, kernel);
            code = res.exit_code;
            out.push_str(&res.output);
            if res.action.is_some() {
                action = res.action;
            }
        }
        ShellExecResult {
            exit_code: code,
            output: out,
            action,
        }
    }

    fn execute_pipeline(&mut self, segment: &str, kernel: &mut Kernel) -> ShellExecResult {
        let stages = split_outside_quotes(segment, '|');
        let mut pipe_data = String::new();
        let mut exit_code = 0;
        let mut err_accum = String::new();
        let mut action = None;

        for (idx, stage) in stages.iter().enumerate() {
            let tokens = tokenize(stage, &self.env, self.last_status);
            if tokens.is_empty() {
                continue;
            }

            // Parse redirections
            let mut argv = Vec::new();
            let mut stdout_file: Option<(String, bool)> = None;
            let mut stdin_file: Option<String> = None;

            let mut i = 0;
            while i < tokens.len() {
                match tokens[i].as_str() {
                    ">" if i + 1 < tokens.len() => {
                        stdout_file = Some((tokens[i + 1].clone(), false));
                        i += 2;
                    }
                    ">>" if i + 1 < tokens.len() => {
                        stdout_file = Some((tokens[i + 1].clone(), true));
                        i += 2;
                    }
                    "<" if i + 1 < tokens.len() => {
                        stdin_file = Some(tokens[i + 1].clone());
                        i += 2;
                    }
                    _ => {
                        argv.push(tokens[i].clone());
                        i += 1;
                    }
                }
            }

            if argv.is_empty() {
                continue;
            }

            let stage_stdin = if let Some(ref inf) = stdin_file {
                let abs = Vfs::normalize_path(&self.cwd, inf);
                match kernel.vfs.read_file(&abs) {
                    Ok(b) => String::from_utf8_lossy(&b).to_string(),
                    Err(e) => {
                        return ShellExecResult {
                            exit_code: 1,
                            output: format!("sh: {}: {}\n", inf, e),
                            action: None,
                        };
                    }
                }
            } else {
                pipe_data.clone()
            };

            // Handle `sh <script>`
            let (code, stdout, stderr, act) = if argv[0] == "sh" && argv.len() >= 2 {
                let abs = Vfs::normalize_path(&self.cwd, &argv[1]);
                match kernel.vfs.read_file(&abs) {
                    Ok(b) => {
                        let s = String::from_utf8_lossy(&b).to_string();
                        let r = self.execute_script(&s, kernel);
                        (r.exit_code, r.output, String::new(), r.action)
                    }
                    Err(e) => (1, String::new(), format!("sh: {}: {}\n", argv[1], e), None),
                }
            } else {
                let (c, out, err, a) = run_utility(&argv[0], &argv[1..], &stage_stdin, kernel, self);
                if c == 127 {
                    if let Some(script_path) = self.resolve_executable(&argv[0], kernel) {
                        if let Ok(bytes) = kernel.vfs.read_file(&script_path) {
                            let script = String::from_utf8_lossy(&bytes).to_string();
                            let prev_at = self.env.get("@").cloned();
                            self.env.insert("@".into(), argv[1..].join(" "));
                            for (idx, a_val) in argv[1..].iter().enumerate() {
                                self.env.insert(format!("{}", idx + 1), a_val.clone());
                            }
                            let r = self.execute_script(&script, kernel);
                            if let Some(p) = prev_at {
                                self.env.insert("@".into(), p);
                            } else {
                                self.env.remove("@");
                            }
                            (r.exit_code, r.output, String::new(), r.action)
                        } else {
                            (c, out, err, a)
                        }
                    } else {
                        (c, out, err, a)
                    }
                } else {
                    (c, out, err, a)
                }
            };

            exit_code = code;
            err_accum.push_str(&stderr);
            if act.is_some() {
                action = act;
            }

            if let Some((out_path, append)) = stdout_file {
                kernel.record_syscall(Syscall::Write);
                let abs = Vfs::normalize_path(&self.cwd, &out_path);
                let ts = kernel.epoch_secs() * 1000;
                let res = if append {
                    kernel.vfs.append_file(&abs, stdout.as_bytes(), ts)
                } else {
                    kernel.vfs.write_file(&abs, stdout.as_bytes(), 0o644, ts).map(|_| ())
                };
                if let Err(e) = res {
                    err_accum.push_str(&format!("sh: {}: {}\n", out_path, e));
                    exit_code = 1;
                }
                pipe_data.clear();
            } else {
                pipe_data = stdout;
            }

            if idx + 1 < stages.len() {
                kernel.record_syscall(Syscall::Pipe);
            }
        }

        let mut final_out = pipe_data;
        if !err_accum.is_empty() {
            final_out.push_str(&err_accum);
        }
        ShellExecResult {
            exit_code,
            output: final_out,
            action,
        }
    }

    fn resolve_executable(&self, cmd: &str, kernel: &Kernel) -> Option<String> {
        if cmd.contains('/') {
            let abs = Vfs::normalize_path(&self.cwd, cmd);
            if let Ok(st) = kernel.vfs.stat(&abs) {
                if st.kind == thz_kernel::NodeKind::File {
                    return Some(abs);
                }
            }
            return None;
        }
        let path_var = self
            .env
            .get("PATH")
            .map(|s| s.as_str())
            .unwrap_or("/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/bin");
        for dir in path_var.split(':') {
            if dir.is_empty() {
                continue;
            }
            let cand = format!("{}/{}", dir.trim_end_matches('/'), cmd);
            if let Ok(st) = kernel.vfs.stat(&cand) {
                if st.kind == thz_kernel::NodeKind::File {
                    return Some(cand);
                }
            }
        }
        None
    }
}

impl Default for ShellSession {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChainOp {
    Seq,
    And,
}

fn split_chains(input: &str) -> Vec<(ChainOp, String)> {
    let mut result = Vec::new();
    let mut cur = String::new();
    let mut next_op = ChainOp::Seq;
    let mut in_sq = false;
    let mut in_dq = false;
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\'' if !in_dq => {
                in_sq = !in_sq;
                cur.push(c);
            }
            '"' if !in_sq => {
                in_dq = !in_dq;
                cur.push(c);
            }
            ';' if !in_sq && !in_dq => {
                result.push((next_op, cur.clone()));
                cur.clear();
                next_op = ChainOp::Seq;
            }
            '&' if !in_sq && !in_dq && i + 1 < chars.len() && chars[i + 1] == '&' => {
                result.push((next_op, cur.clone()));
                cur.clear();
                next_op = ChainOp::And;
                i += 1;
            }
            _ => cur.push(c),
        }
        i += 1;
    }
    if !cur.trim().is_empty() {
        result.push((next_op, cur));
    }
    result
}

fn split_outside_quotes(input: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_sq = false;
    let mut in_dq = false;
    for c in input.chars() {
        match c {
            '\'' if !in_dq => {
                in_sq = !in_sq;
                cur.push(c);
            }
            '"' if !in_sq => {
                in_dq = !in_dq;
                cur.push(c);
            }
            c2 if c2 == delim && !in_sq && !in_dq => {
                out.push(cur.clone());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn tokenize(input: &str, env: &BTreeMap<String, String>, last_status: i32) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut has_token = false;
    let mut in_sq = false;
    let mut in_dq = false;
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if in_sq {
            if c == '\'' {
                in_sq = false;
            } else {
                cur.push(c);
            }
            has_token = true;
            i += 1;
            continue;
        }
        if in_dq {
            if c == '"' {
                in_dq = false;
            } else if c == '$' {
                let (val, consumed) = expand_var(&chars[i + 1..], env, last_status);
                cur.push_str(&val);
                i += consumed;
            } else {
                cur.push(c);
            }
            has_token = true;
            i += 1;
            continue;
        }

        match c {
            '\'' => {
                in_sq = true;
                has_token = true;
            }
            '"' => {
                in_dq = true;
                has_token = true;
            }
            ' ' | '\t' => {
                if has_token {
                    tokens.push(cur.clone());
                    cur.clear();
                    has_token = false;
                }
            }
            '>' => {
                if has_token {
                    tokens.push(cur.clone());
                    cur.clear();
                    has_token = false;
                }
                if i + 1 < chars.len() && chars[i + 1] == '>' {
                    tokens.push(">>".into());
                    i += 1;
                } else {
                    tokens.push(">".into());
                }
            }
            '<' => {
                if has_token {
                    tokens.push(cur.clone());
                    cur.clear();
                    has_token = false;
                }
                tokens.push("<".into());
            }
            '$' => {
                let (val, consumed) = expand_var(&chars[i + 1..], env, last_status);
                cur.push_str(&val);
                has_token = true;
                i += consumed;
            }
            _ => {
                cur.push(c);
                has_token = true;
            }
        }
        i += 1;
    }

    if has_token {
        tokens.push(cur);
    }
    tokens
}

fn expand_var(rest: &[char], env: &BTreeMap<String, String>, last_status: i32) -> (String, usize) {
    if rest.is_empty() {
        return ("$".into(), 0);
    }
    if rest[0] == '?' {
        return (last_status.to_string(), 1);
    }
    let mut name = String::new();
    let mut count = 0;
    for &c in rest {
        if c.is_ascii_alphanumeric() || c == '_' {
            name.push(c);
            count += 1;
        } else {
            break;
        }
    }
    if name.is_empty() {
        ("$".into(), 0)
    } else {
        (env.get(&name).cloned().unwrap_or_default(), count)
    }
}
