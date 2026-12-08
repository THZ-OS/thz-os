//! POSIX / BSD userland utilities operating on `Kernel`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_abi::Syscall;
use thz_kernel::{Kernel, NodeKind, Signal, Vfs};

use crate::manpages::get_manpage;
use crate::shell::{AppLaunch, ShellAction, ShellSession};

pub fn run_utility(
    cmd: &str,
    args: &[String],
    stdin: &str,
    kernel: &mut Kernel,
    session: &mut ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let ts = kernel.epoch_secs() * 1000;
    match cmd {
        "echo" => {
            let mut no_nl = false;
            let mut start = 0;
            if args.first().map(|s| s.as_str()) == Some("-n") {
                no_nl = true;
                start = 1;
            }
            let joined = args[start..].join(" ");
            let out = if no_nl { joined } else { format!("{}\n", joined) };
            (0, out, String::new(), None)
        }
        "pwd" => (0, format!("{}\n", session.cwd), String::new(), None),
        "cd" => {
            let target = args
                .first()
                .map(|s| s.as_str())
                .unwrap_or_else(|| session.env.get("HOME").map(|s| s.as_str()).unwrap_or("/home/root"));
            let abs = Vfs::normalize_path(&session.cwd, target);
            match kernel.vfs.stat(&abs) {
                Ok(st) if st.kind == NodeKind::Directory => {
                    session.cwd = abs.clone();
                    session.env.insert("PWD".into(), abs);
                    (0, String::new(), String::new(), None)
                }
                Ok(_) => (1, String::new(), format!("cd: {}: Not a directory\n", target), None),
                Err(e) => (1, String::new(), format!("cd: {}: {}\n", target, e), None),
            }
        }
        "ls" => {
            kernel.record_syscall(Syscall::Getdents);
            let mut long = false;
            let mut all = false;
            let mut paths = Vec::new();
            for a in args {
                if a.starts_with('-') && a.len() > 1 {
                    for c in a[1..].chars() {
                        match c {
                            'l' => long = true,
                            'a' => all = true,
                            _ => {}
                        }
                    }
                } else {
                    paths.push(a.clone());
                }
            }
            if paths.is_empty() {
                paths.push(".".into());
            }
            let mut out = String::new();
            let mut err = String::new();
            let mut code = 0;
            for p in paths {
                let abs = Vfs::normalize_path(&session.cwd, &p);
                match kernel.vfs.stat(&abs) {
                    Ok(st) if st.kind == NodeKind::Directory => {
                        match kernel.vfs.readdir(&abs) {
                            Ok(entries) => {
                                if all {
                                    if long {
                                        out.push_str("drwxr-xr-x  root  wheel      0 .\n");
                                        out.push_str("drwxr-xr-x  root  wheel      0 ..\n");
                                    } else {
                                        out.push_str(".  ..\n");
                                    }
                                }
                                for e in entries {
                                    if !all && e.name.starts_with('.') {
                                        continue;
                                    }
                                    if long {
                                        let kind_ch = match e.kind {
                                            NodeKind::Directory => 'd',
                                            NodeKind::Symlink => 'l',
                                            NodeKind::CharDev => 'c',
                                            NodeKind::File => '-',
                                        };
                                        out.push_str(&format!(
                                            "{}{}  root  wheel  {:>6} {}\n",
                                            kind_ch,
                                            fmt_mode(e.mode),
                                            e.size,
                                            e.name
                                        ));
                                    } else {
                                        let suffix = if e.kind == NodeKind::Directory { "/" } else { "" };
                                        out.push_str(&format!("{}{}\n", e.name, suffix));
                                    }
                                }
                            }
                            Err(e) => {
                                code = 1;
                                err.push_str(&format!("ls: {}: {}\n", p, e));
                            }
                        }
                    }
                    Ok(st) => {
                        if long {
                            out.push_str(&format!("-{}  root  wheel  {:>6} {}\n", fmt_mode(st.mode), st.size, p));
                        } else {
                            out.push_str(&format!("{}\n", p));
                        }
                    }
                    Err(e) => {
                        code = 1;
                        err.push_str(&format!("ls: {}: {}\n", p, e));
                    }
                }
            }
            (code, out, err, None)
        }
        "cat" => {
            kernel.record_syscall(Syscall::Read);
            if args.is_empty() {
                return (0, stdin.to_string(), String::new(), None);
            }
            let mut out = String::new();
            let mut err = String::new();
            let mut code = 0;
            for a in args {
                if a == "-" {
                    out.push_str(stdin);
                    continue;
                }
                let abs = Vfs::normalize_path(&session.cwd, a);
                match kernel.vfs.read_file(&abs) {
                    Ok(bytes) => out.push_str(&String::from_utf8_lossy(&bytes)),
                    Err(e) => {
                        code = 1;
                        err.push_str(&format!("cat: {}: {}\n", a, e));
                    }
                }
            }
            (code, out, err, None)
        }
        "mkdir" => {
            kernel.record_syscall(Syscall::Mkdir);
            let mut parents = false;
            let mut dirs = Vec::new();
            for a in args {
                if a == "-p" {
                    parents = true;
                } else {
                    dirs.push(a);
                }
            }
            let mut err = String::new();
            let mut code = 0;
            for d in dirs {
                let abs = Vfs::normalize_path(&session.cwd, d);
                let res = if parents {
                    kernel.vfs.mkdir_p(&abs, 0o755, ts)
                } else {
                    kernel.vfs.mkdir(&abs, 0o755, ts).map(|_| ())
                };
                if let Err(e) = res {
                    code = 1;
                    err.push_str(&format!("mkdir: {}: {}\n", d, e));
                }
            }
            (code, String::new(), err, None)
        }
        "rmdir" => {
            let mut err = String::new();
            let mut code = 0;
            for d in args {
                let abs = Vfs::normalize_path(&session.cwd, d);
                if let Err(e) = kernel.vfs.unlink(&abs, ts) {
                    code = 1;
                    err.push_str(&format!("rmdir: {}: {}\n", d, e));
                }
            }
            (code, String::new(), err, None)
        }
        "rm" => {
            kernel.record_syscall(Syscall::Unlink);
            let mut rec = false;
            let mut force = false;
            let mut targets = Vec::new();
            for a in args {
                if a.starts_with('-') {
                    if a.contains('r') || a.contains('R') {
                        rec = true;
                    }
                    if a.contains('f') {
                        force = true;
                    }
                } else {
                    targets.push(a);
                }
            }
            let mut err = String::new();
            let mut code = 0;
            for t in targets {
                let abs = Vfs::normalize_path(&session.cwd, t);
                let res = if rec {
                    kernel.vfs.remove_recursive(&abs, ts)
                } else {
                    kernel.vfs.unlink(&abs, ts)
                };
                if let Err(e) = res {
                    if !force {
                        code = 1;
                        err.push_str(&format!("rm: {}: {}\n", t, e));
                    }
                }
            }
            (code, String::new(), err, None)
        }
        "touch" => {
            let mut err = String::new();
            let mut code = 0;
            for a in args {
                let abs = Vfs::normalize_path(&session.cwd, a);
                if kernel.vfs.stat(&abs).is_err() {
                    if let Err(e) = kernel.vfs.write_file(&abs, b"", 0o644, ts) {
                        code = 1;
                        err.push_str(&format!("touch: {}: {}\n", a, e));
                    }
                }
            }
            (code, String::new(), err, None)
        }
        "cp" => {
            if args.len() < 2 {
                return (1, String::new(), "usage: cp source target\n".into(), None);
            }
            let src = Vfs::normalize_path(&session.cwd, &args[0]);
            let dst = Vfs::normalize_path(&session.cwd, &args[1]);
            match kernel.vfs.read_file(&src) {
                Ok(data) => match kernel.vfs.write_file(&dst, &data, 0o644, ts) {
                    Ok(_) => (0, String::new(), String::new(), None),
                    Err(e) => (1, String::new(), format!("cp: {}: {}\n", args[1], e), None),
                },
                Err(e) => (1, String::new(), format!("cp: {}: {}\n", args[0], e), None),
            }
        }
        "mv" => {
            if args.len() < 2 {
                return (1, String::new(), "usage: mv source target\n".into(), None);
            }
            let src = Vfs::normalize_path(&session.cwd, &args[0]);
            let dst = Vfs::normalize_path(&session.cwd, &args[1]);
            match kernel.vfs.rename(&src, &dst, ts) {
                Ok(()) => (0, String::new(), String::new(), None),
                Err(e) => (1, String::new(), format!("mv: {}\n", e), None),
            }
        }
        "stat" => {
            kernel.record_syscall(Syscall::Stat);
            let mut out = String::new();
            let mut err = String::new();
            let mut code = 0;
            for a in args {
                let abs = Vfs::normalize_path(&session.cwd, a);
                match kernel.vfs.stat(&abs) {
                    Ok(st) => {
                        out.push_str(&format!(
                            "File: {}\nInode: {}  Type: {:?}  Mode: {:04o}  Size: {}  Uid: {}  Gid: {}\n",
                            abs, st.ino, st.kind, st.mode, st.size, st.uid, st.gid
                        ));
                    }
                    Err(e) => {
                        code = 1;
                        err.push_str(&format!("stat: {}: {}\n", a, e));
                    }
                }
            }
            (code, out, err, None)
        }
        "chmod" => {
            if args.len() < 2 {
                return (1, String::new(), "usage: chmod mode file\n".into(), None);
            }
            let mode = u16::from_str_radix(&args[0], 8).unwrap_or(0o644);
            let abs = Vfs::normalize_path(&session.cwd, &args[1]);
            match kernel.vfs.chmod(&abs, mode) {
                Ok(()) => (0, String::new(), String::new(), None),
                Err(e) => (1, String::new(), format!("chmod: {}\n", e), None),
            }
        }
        "ln" => {
            let filtered: Vec<&String> = args.iter().filter(|a| *a != "-s").collect();
            if filtered.len() < 2 {
                return (1, String::new(), "usage: ln [-s] target link_name\n".into(), None);
            }
            let link_path = Vfs::normalize_path(&session.cwd, filtered[1]);
            match kernel.vfs.create_symlink(&link_path, filtered[0], ts) {
                Ok(_) => (0, String::new(), String::new(), None),
                Err(e) => (1, String::new(), format!("ln: {}\n", e), None),
            }
        }
        "grep" => {
            let mut ignore_case = false;
            let mut line_num = false;
            let mut positional = Vec::new();
            for a in args {
                if a.starts_with('-') {
                    if a.contains('i') {
                        ignore_case = true;
                    }
                    if a.contains('n') {
                        line_num = true;
                    }
                } else {
                    positional.push(a);
                }
            }
            if positional.is_empty() {
                return (1, String::new(), "usage: grep [-in] pattern [file]\n".into(), None);
            }
            let pat = positional[0];
            let content = if let Some(file) = positional.get(1) {
                let abs = Vfs::normalize_path(&session.cwd, file);
                match kernel.vfs.read_file(&abs) {
                    Ok(b) => String::from_utf8_lossy(&b).to_string(),
                    Err(e) => return (1, String::new(), format!("grep: {}: {}\n", file, e), None),
                }
            } else {
                stdin.to_string()
            };
            let pat_cmp = if ignore_case { pat.to_lowercase() } else { pat.to_string() };
            let mut out = String::new();
            let mut matched = false;
            for (idx, line) in content.lines().enumerate() {
                let hay = if ignore_case { line.to_lowercase() } else { line.to_string() };
                if hay.contains(&pat_cmp) {
                    matched = true;
                    if line_num {
                        out.push_str(&format!("{}:{}\n", idx + 1, line));
                    } else {
                        out.push_str(&format!("{}\n", line));
                    }
                }
            }
            (if matched { 0 } else { 1 }, out, String::new(), None)
        }
        "head" | "tail" => {
            let mut n = 10usize;
            let mut file = None;
            let mut i = 0;
            while i < args.len() {
                if args[i] == "-n" && i + 1 < args.len() {
                    n = args[i + 1].parse().unwrap_or(10);
                    i += 2;
                } else {
                    file = Some(args[i].as_str());
                    i += 1;
                }
            }
            let content = if let Some(f) = file {
                let abs = Vfs::normalize_path(&session.cwd, f);
                match kernel.vfs.read_file(&abs) {
                    Ok(b) => String::from_utf8_lossy(&b).to_string(),
                    Err(e) => return (1, String::new(), format!("{}: {}: {}\n", cmd, f, e), None),
                }
            } else {
                stdin.to_string()
            };
            let lines: Vec<&str> = content.lines().collect();
            let slice = if cmd == "head" {
                &lines[..n.min(lines.len())]
            } else {
                let start = lines.len().saturating_sub(n);
                &lines[start..]
            };
            let mut out = slice.join("\n");
            if !out.is_empty() {
                out.push('\n');
            }
            (0, out, String::new(), None)
        }
        "wc" => {
            let content = if let Some(f) = args.first() {
                let abs = Vfs::normalize_path(&session.cwd, f);
                match kernel.vfs.read_file(&abs) {
                    Ok(b) => String::from_utf8_lossy(&b).to_string(),
                    Err(e) => return (1, String::new(), format!("wc: {}: {}\n", f, e), None),
                }
            } else {
                stdin.to_string()
            };
            let lines = content.lines().count();
            let words = content.split_whitespace().count();
            let bytes = content.len();
            (0, format!(" {:>6} {:>6} {:>6}\n", lines, words, bytes), String::new(), None)
        }
        "sort" => {
            let mut lines: Vec<String> = stdin.lines().map(|s| s.to_string()).collect();
            lines.sort();
            let mut out = lines.join("\n");
            if !out.is_empty() {
                out.push('\n');
            }
            (0, out, String::new(), None)
        }
        "uniq" => {
            let mut out = String::new();
            let mut prev: Option<&str> = None;
            for line in stdin.lines() {
                if prev != Some(line) {
                    out.push_str(line);
                    out.push('\n');
                    prev = Some(line);
                }
            }
            (0, out, String::new(), None)
        }
        "find" => {
            let root = args
                .first()
                .map(|s| Vfs::normalize_path(&session.cwd, s))
                .unwrap_or_else(|| session.cwd.clone());
            let mut out = String::new();
            collect_find(&kernel.vfs, &root, &mut out);
            (0, out, String::new(), None)
        }
        "tree" => {
            let root = args
                .first()
                .map(|s| Vfs::normalize_path(&session.cwd, s))
                .unwrap_or_else(|| session.cwd.clone());
            let mut out = format!("{}\n", root);
            collect_tree(&kernel.vfs, &root, "", &mut out);
            (0, out, String::new(), None)
        }
        "df" => {
            let used_kb = kernel.vfs.total_used_bytes() / 1024;
            let total_kb = 65536usize;
            let avail = total_kb.saturating_sub(used_kb);
            let out = format!(
                "Filesystem     1K-blocks     Used    Avail Capacity  Mounted on\n\
                 /dev/md0       {:>9} {:>8} {:>8}    {:>3}%  /\n\
                 devfs                  1        1        0    100%  /dev\n\
                 procfs                 4        4        0    100%  /proc\n",
                total_kb,
                used_kb,
                avail,
                (used_kb * 100 / total_kb).min(100)
            );
            (0, out, String::new(), None)
        }
        "mount" => {
            let mut out = String::new();
            for m in &kernel.vfs.mounts {
                out.push_str(&format!("{} on {} ({}, {})\n", m.source, m.target, m.fs_type, m.flags));
            }
            (0, out, String::new(), None)
        }
        "uname" => {
            let all = args.iter().any(|a| a == "-a");
            let ostype = kernel.sysctl.get("kern.ostype").unwrap_or("THZ-BSD");
            let host = kernel.sysctl.get("kern.hostname").unwrap_or("thz-bsd.local");
            let rel = kernel.sysctl.get("kern.osrelease").unwrap_or("1.0-RELEASE");
            let ver = kernel.sysctl.get("kern.version").unwrap_or("THZ-BSD 1.0");
            let mach = kernel.sysctl.get("hw.machine").unwrap_or("wasm32");
            let out = if all {
                format!("{} {} {} {} {}\n", ostype, host, rel, ver, mach)
            } else if args.iter().any(|a| a == "-r") {
                format!("{}\n", rel)
            } else if args.iter().any(|a| a == "-m") {
                format!("{}\n", mach)
            } else {
                format!("{}\n", ostype)
            };
            (0, out, String::new(), None)
        }
        "sysctl" => {
            kernel.record_syscall(Syscall::Sysctl);
            if args.is_empty() || args.iter().any(|a| a == "-a") {
                let mut out = String::new();
                for (k, v) in kernel.sysctl.list("") {
                    out.push_str(&format!("{}: {}\n", k, v));
                }
                return (0, out, String::new(), None);
            }
            let mut out = String::new();
            let mut err = String::new();
            let mut code = 0;
            for a in args {
                if let Some((k, v)) = a.split_once('=') {
                    match kernel.sysctl.set(k, v) {
                        Ok(old) => out.push_str(&format!("{}: {} -> {}\n", k, old, v)),
                        Err(e) => {
                            code = 1;
                            err.push_str(&format!("sysctl: {}: {}\n", k, e));
                        }
                    }
                } else {
                    match kernel.sysctl.get(a) {
                        Ok(v) => out.push_str(&format!("{}: {}\n", a, v)),
                        Err(e) => {
                            code = 1;
                            err.push_str(&format!("sysctl: unknown oid '{}' ({})\n", a, e));
                        }
                    }
                }
            }
            (code, out, err, None)
        }
        "dmesg" => {
            let mut out = kernel.dmesg_buf.join("\n");
            if !out.is_empty() {
                out.push('\n');
            }
            (0, out, String::new(), None)
        }
        "ps" => {
            let mut out = String::from("  PID  PPID STAT   MEM_KB   TICKS TTY      COMMAND\n");
            for p in kernel.procs.list() {
                out.push_str(&format!(
                    "{:>5} {:>5} {:<4} {:>8} {:>7} {:<8} {}\n",
                    p.pid,
                    p.ppid,
                    p.state.code(),
                    p.mem_kb,
                    p.cpu_ticks,
                    p.tty,
                    p.command
                ));
            }
            (0, out, String::new(), None)
        }
        "top" | "vmstat" | "free" => {
            let mem = kernel
                .vfs
                .read_file("/proc/meminfo")
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_default();
            let out = format!(
                "Processes: {} total | Syscalls: {} | Uptime: {}s\n{}",
                kernel.procs.count(),
                kernel.syscalls_total,
                kernel.uptime_secs(),
                mem
            );
            (0, out, String::new(), None)
        }
        "kill" => {
            kernel.record_syscall(Syscall::Kill);
            if let Some(pid_str) = args.last() {
                if let Ok(pid) = pid_str.parse::<u32>() {
                    match kernel.procs.kill(pid, Signal::SIGTERM) {
                        Ok(()) => return (0, String::new(), String::new(), None),
                        Err(e) => return (1, String::new(), format!("kill: ({}) - {}\n", pid, e), None),
                    }
                }
            }
            (1, String::new(), "usage: kill [-9] pid\n".into(), None)
        }
        "uptime" => {
            let up = kernel.uptime_secs();
            let mins = up / 60;
            let secs = up % 60;
            (
                0,
                format!(
                    " up {:02}:{:02}, 1 user, load averages: 0.12, 0.08, 0.05\n",
                    mins, secs
                ),
                String::new(),
                None,
            )
        }
        "date" => {
            let secs = kernel.epoch_secs();
            (0, format!("THZ-BSD Epoch {}s (uptime {}s)\n", secs, kernel.uptime_secs()), String::new(), None)
        }
        "id" => (0, "uid=0(root) gid=0(wheel) groups=0(wheel),44(video)\n".into(), String::new(), None),
        "whoami" => (0, "root\n".into(), String::new(), None),
        "hostname" => {
            if let Some(new_name) = args.first() {
                let _ = kernel.sysctl.set("kern.hostname", new_name);
                (0, String::new(), String::new(), None)
            } else {
                let h = kernel.sysctl.get("kern.hostname").unwrap_or("thz-bsd.local");
                (0, format!("{}\n", h), String::new(), None)
            }
        }
        "env" => {
            let mut out = String::new();
            for (k, v) in &session.env {
                out.push_str(&format!("{}={}\n", k, v));
            }
            (0, out, String::new(), None)
        }
        "export" => {
            for a in args {
                if let Some((k, v)) = a.split_once('=') {
                    session.env.insert(k.to_string(), v.to_string());
                }
            }
            (0, String::new(), String::new(), None)
        }
        "unset" => {
            for a in args {
                session.env.remove(a);
            }
            (0, String::new(), String::new(), None)
        }
        "clear" => (0, "\x1b[2J\x1b[H".into(), String::new(), None),
        "history" => {
            let mut out = String::new();
            for (i, h) in session.history.iter().enumerate() {
                out.push_str(&format!("{:>4}  {}\n", i + 1, h));
            }
            (0, out, String::new(), None)
        }
        "man" => {
            let topic = args.first().map(|s| s.as_str()).unwrap_or("thz-bsd");
            match get_manpage(topic) {
                Some(txt) => (0, txt.to_string(), String::new(), None),
                None => (1, String::new(), format!("No manual entry for {}\n", topic), None),
            }
        }
        "startx" | "startwayland" | "wayland" => {
            if kernel.wayland_active && kernel.active_vt == 3 {
                (
                    0,
                    "THZ-BSD Wayland Desktop is already running on ttyv3 (VT4).\n\
                     Use the top bar ([THZ-BSD], [+Term], [+Files], [+Edit], [+Bench]) or desktop icons to launch apps, or press F1 for text console.\n".into(),
                    String::new(),
                    None,
                )
            } else {
                (
                    0,
                    "Starting THZ-BSD Wayland Desktop on ttyv3 (VT4)...\n".into(),
                    String::new(),
                    Some(ShellAction::StartWayland),
                )
            }
        }
        "reboot" => (0, "Rebooting THZ-BSD...\n".into(), String::new(), Some(ShellAction::Reboot)),
        "halt" | "poweroff" => (0, "Halting system.\n".into(), String::new(), Some(ShellAction::Halt)),
        "thzpkg" | "pkg" => run_thzpkg(args, kernel, session),
        "sha256sum" => {
            let Some(file) = args.first() else {
                return (1, String::new(), "usage: sha256sum <file>\n".into(), None);
            };
            let abs = Vfs::normalize_path(&session.cwd, file);
            match kernel.vfs.read_file(&abs) {
                Ok(b) => (0, format!("{}  {}\n", thz_forensics::sha256_hex(&b), file), String::new(), None),
                Err(e) => (1, String::new(), format!("sha256sum: {}: {}\n", file, e), None),
            }
        }
        "hexdump" | "xxd" => {
            let Some(file) = args.first() else {
                return (1, String::new(), format!("usage: {} <file>\n", cmd), None);
            };
            let abs = Vfs::normalize_path(&session.cwd, file);
            match kernel.vfs.read_file(&abs) {
                Ok(b) => (0, thz_forensics::hexdump(&b, 1024), String::new(), None),
                Err(e) => (1, String::new(), format!("{}: {}: {}\n", cmd, file, e), None),
            }
        }
        "strings" => {
            let Some(file) = args.first() else {
                return (1, String::new(), "usage: strings <file>\n".into(), None);
            };
            let abs = Vfs::normalize_path(&session.cwd, file);
            match kernel.vfs.read_file(&abs) {
                Ok(b) => {
                    let list = thz_forensics::extract_strings(&b, 4);
                    let mut out = list.join("\n");
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    (0, out, String::new(), None)
                }
                Err(e) => (1, String::new(), format!("strings: {}: {}\n", file, e), None),
            }
        }
        "base64" => {
            let decode = args.first().map(|s| s.as_str()) == Some("-d");
            let arg = if decode { args.get(1) } else { args.first() };
            let input_bytes = if let Some(a) = arg {
                let abs = Vfs::normalize_path(&session.cwd, a);
                kernel.vfs.read_file(&abs).unwrap_or_else(|_| a.as_bytes().to_vec())
            } else {
                stdin.as_bytes().to_vec()
            };
            if decode {
                let s = String::from_utf8_lossy(&input_bytes);
                match thz_forensics::base64_decode(&s) {
                    Ok(dec) => (0, String::from_utf8_lossy(&dec).to_string(), String::new(), None),
                    Err(e) => (1, String::new(), format!("base64: {}\n", e), None),
                }
            } else {
                (0, format!("{}\n", thz_forensics::base64_encode(&input_bytes)), String::new(), None)
            }
        }
        "forensics" | "triage" => (0, thz_forensics::forensic_triage(kernel), String::new(), None),
        "thz-re" => run_thz_re(args, kernel, session),
        "thz" => run_thz_lang(args, stdin, kernel, session),
        "thz-carve" => run_thz_carve(args, kernel, session),
        "thz-disk" => run_thz_disk(args, kernel, session),
        "thz-custody" => run_thz_custody(args, kernel, session),
        "cpuguardian" => run_cpuguardian(args, kernel),
        "thz-clean" => {
            let dry_run = args.iter().any(|a| a == "scan" || a == "--dry-run");
            let ts = kernel.epoch_secs() * 1000;
            (0, crate::clean::run_clean(&mut kernel.vfs, dry_run, ts), String::new(), None)
        }
        "thz-escpos" => run_thz_escpos(args, kernel, session),
        "ifconfig" => (
            0,
            "lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384\n\
             \tinet 127.0.0.1 netmask 0xff000000\n\
             \tstatus: virtualized (no external NIC attached in sandbox/UEFI)\n".into(),
            String::new(),
            None,
        ),
        "netstat" => (
            0,
            "Active local sockets (THZ-BSD):\n\
             Proto  Local Address         State\n\
             unix   /var/run/wayland-0    LISTENING\n\
             lo0    127.0.0.1:0           LOOPBACK\n".into(),
            String::new(),
            None,
        ),
        "wine" => run_wine(args, kernel, session),
        "thz-files" => {
            let dir = args.first().map(|p| Vfs::normalize_path(&session.cwd, p));
            (0, "Launching thz-files...\n".into(), String::new(), Some(ShellAction::LaunchApp(AppLaunch::Files(dir))))
        }
        "thz-edit" => {
            let file = args.first().map(|p| Vfs::normalize_path(&session.cwd, p));
            (0, "Launching thz-edit...\n".into(), String::new(), Some(ShellAction::LaunchApp(AppLaunch::Editor(file))))
        }
        "thz-term" => (
            0,
            "Launching thz-term...\n".into(),
            String::new(),
            Some(ShellAction::LaunchApp(AppLaunch::Terminal)),
        ),
        "thz-sysmon" => (
            0,
            "Launching thz-sysmon...\n".into(),
            String::new(),
            Some(ShellAction::LaunchApp(AppLaunch::Sysmon)),
        ),
        "thz-bench" => {
            let sub = args.first().map(|s| s.as_str()).unwrap_or("all");
            match sub {
                "gui" => (
                    0,
                    "Launching thz-bench...\n".into(),
                    String::new(),
                    Some(ShellAction::LaunchApp(AppLaunch::Bench)),
                ),
                "cpu" => {
                    let res = crate::bench::run_cpu_bench(kernel);
                    (0, crate::bench::format_cli_report(&[res]), String::new(), None)
                }
                "ram" => {
                    let res = crate::bench::run_ram_bench(kernel);
                    (0, crate::bench::format_cli_report(&[res]), String::new(), None)
                }
                "crypto" => {
                    let res = crate::bench::run_crypto_bench(kernel);
                    (0, crate::bench::format_cli_report(&[res]), String::new(), None)
                }
                "io" => {
                    let res = crate::bench::run_io_bench(kernel);
                    (0, crate::bench::format_cli_report(&[res]), String::new(), None)
                }
                _ => {
                    let res = crate::bench::run_all(kernel);
                    (0, crate::bench::format_cli_report(&res), String::new(), None)
                }
            }
        }
        "winecfg" => {
            let cfg = kernel
                .vfs
                .read_file("/home/root/.wine/wine.conf")
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_else(|_| "WINEPREFIX=/home/root/.wine (not initialized)\n".into());
            (0, cfg, String::new(), None)
        }
        "thz-wm" => {
            let arg = args.first().map(|s| s.as_str()).unwrap_or("status");
            match arg {
                "desktop" | "floating" | "tiling" | "compact" | "mate" | "openbox" | "i3" | "fluxbox" => {
                    let _ = kernel.vfs.write_file(
                        "/etc/thz-wm.conf",
                        format!("{}\n", arg).as_bytes(),
                        0o644,
                        ts,
                    );
                    (0, format!("Switched Wayland WM layout to '{}'\n", arg), String::new(), None)
                }
                _ => {
                    let cur = kernel
                        .vfs
                        .read_file("/etc/thz-wm.conf")
                        .map(|b| String::from_utf8_lossy(&b).trim().to_string())
                        .unwrap_or_else(|_| "desktop".into());
                    (0, format!("Active WM: {} (available: desktop, floating, tiling, compact)\n", cur), String::new(), None)
                }
            }
        }
        "kbdmap" => {
            let arg = args.first().map(|s| s.as_str()).unwrap_or("status");
            match arg {
                "us" | "br-abnt2" => {
                    let _ = kernel.vfs.write_file(
                        "/etc/kbdmap.conf",
                        format!("{}\n", arg).as_bytes(),
                        0o644,
                        ts,
                    );
                    (0, format!("Keyboard layout set to '{}'\n", arg), String::new(), None)
                }
                _ => {
                    let cur = kernel
                        .vfs
                        .read_file("/etc/kbdmap.conf")
                        .map(|b| String::from_utf8_lossy(&b).trim().to_string())
                        .unwrap_or_else(|_| "br-abnt2".into());
                    (0, format!("Active keymap: {} (available: br-abnt2, us)\n", cur), String::new(), None)
                }
            }
        }
        "help" => {
            let out = "THZ-BSD /bin/sh built-in & userland utilities:\n\
                       Files:    ls cd pwd cat echo mkdir rmdir rm cp mv touch stat chmod ln find tree grep head tail wc sort uniq df mount\n\
                       System:   uname sysctl dmesg ps top vmstat free kill uptime date id whoami hostname env export unset clear history\n\
                       System:   uname sysctl dmesg ps top vmstat free kill uptime date id whoami hostname env export unset clear history\n\
                       Sec/Dev:  sha256sum hexdump strings base64 forensics thz-re thz thz-carve thz-disk thz-custody\n\
                       System+:  cpuguardian thz-clean thz-escpos thz-bench ifconfig netstat wine winecfg\n\
                       Packages: thzpkg [avail|ports|build|search|install|convert|remove|list|info|verify|pack]\n\
                       Desktop:  thz-wm [mate|openbox|i3|fluxbox|status] | kbdmap [br-abnt2|us] | startx | reboot | halt\n\
                       Docs:     man [thz-bsd|sh|sysctl|wayland|hier|vt|loader|thzpkg|wine|forensics|re|thz|cpuguardian|escpos]\n";
            (0, out.into(), String::new(), None)
        }
        _ => (127, String::new(), format!("{}: command not found\n", cmd), None),
    }
}

fn fmt_mode(mode: u16) -> String {
    let mut s = String::with_capacity(9);
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

fn run_thzpkg(
    args: &[String],
    kernel: &mut Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let ts = kernel.epoch_secs() * 1000;
    let sub = args.first().map(|s| s.as_str()).unwrap_or("help");
    match sub {
        "list" | "ls" => {
            let pkgs = thz_pkg::list_installed(&kernel.vfs);
            if pkgs.is_empty() {
                return (0, "No packages installed.\n".into(), String::new(), None);
            }
            let mut out = String::new();
            for p in pkgs {
                out.push_str(&format!(
                    "{:<16} {:<10} {}\n",
                    p.manifest.name, p.manifest.version, p.manifest.description
                ));
            }
            (0, out, String::new(), None)
        }
        "avail" | "repo" => {
            let avail = thz_pkg::list_available(&kernel.vfs);
            let mut out = String::from("PACKAGE          VERSION    ARCH     DESCRIPTION\n");
            for (_fname, m) in avail {
                let mark = if thz_pkg::is_installed(&kernel.vfs, &m.name) {
                    " [installed]"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "{:<16} {:<10} {:<8} {}{}\n",
                    m.name, m.version, m.arch, m.description, mark
                ));
            }
            (0, out, String::new(), None)
        }
        "search" => {
            let q = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let matches = thz_pkg::search(&kernel.vfs, q);
            let mut out = String::new();
            for (_fname, m) in matches {
                out.push_str(&format!(
                    "{}-{} : {}\n",
                    m.name, m.version, m.description
                ));
            }
            (0, out, String::new(), None)
        }
        "info" => {
            let Some(name) = args.get(1) else {
                return (1, String::new(), "usage: thzpkg info <name>\n".into(), None);
            };
            match thz_pkg::info(&kernel.vfs, name) {
                Ok(p) => {
                    let mut out = format!(
                        "Name       : {}\nVersion    : {}\nArch       : {}\nOrigin     : {}\nLicense    : {}\nDepends    : {}\nDesc       : {}\nFiles ({}):\n",
                        p.manifest.name,
                        p.manifest.version,
                        p.manifest.arch,
                        p.origin.as_str(),
                        p.manifest.license,
                        if p.manifest.depends.is_empty() {
                            "none".into()
                        } else {
                            p.manifest.depends.join(", ")
                        },
                        p.manifest.description,
                        p.files.len()
                    );
                    for f in &p.files {
                        out.push_str(&format!("  {}\n", f));
                    }
                    (0, out, String::new(), None)
                }
                Err(e) => (1, String::new(), format!("thzpkg: {}\n", e), None),
            }
        }
        "install" | "add" => {
            let mut prefer_source = true;
            let mut target: Option<&String> = None;
            for a in &args[1..] {
                if a == "--bin" || a == "--binary" {
                    prefer_source = false;
                } else if target.is_none() {
                    target = Some(a);
                }
            }
            let Some(target) = target else {
                return (
                    1,
                    String::new(),
                    "usage: thzpkg install <name|file.thzpkg> [--bin]\n".into(),
                    None,
                );
            };
            let resolved = if thz_pkg::is_pkg_filename(target) {
                Vfs::normalize_path(&session.cwd, target)
            } else {
                target.clone()
            };
            match thz_pkg::install_from_repo_with_mode(&mut kernel.vfs, &resolved, prefer_source, ts) {
                Ok(installed) => {
                    let mut out = String::new();
                    for p in installed {
                        out.push_str(&format!(
                            "Installed {}-{} ({} file(s)) [{}]\n",
                            p.manifest.name,
                            p.manifest.version,
                            p.files.len(),
                            p.origin.as_str()
                        ));
                    }
                    (0, out, String::new(), None)
                }
                Err(e) => (1, String::new(), format!("thzpkg install: {}\n", e), None),
            }
        }
        "build" => {
            let Some(name) = args.get(1) else {
                return (1, String::new(), "usage: thzpkg build <port-name>\n".into(), None);
            };
            match thz_pkg::build_from_port(&mut kernel.vfs, name, ts) {
                Ok((pkg, out_path)) => (
                    0,
                    format!(
                        "Built {}-{} from /usr/ports/{}/{}.thzbuild -> {}\n",
                        pkg.manifest.name, pkg.manifest.version, name, name, out_path
                    ),
                    String::new(),
                    None,
                ),
                Err(e) => (1, String::new(), format!("thzpkg build: {}\n", e), None),
            }
        }
        "ports" => {
            let ports = thz_pkg::list_ports(&kernel.vfs);
            if ports.is_empty() {
                (0, "No .thzbuild ports found in /usr/ports/\n".into(), String::new(), None)
            } else {
                let mut out = format!("PORT             VERSION  SRC_AVAILABLE  DESCRIPTION\n");
                for r in ports {
                    let has_src = if kernel.vfs.stat(&r.src_file).is_ok() {
                        "yes"
                    } else {
                        "no (fallback)"
                    };
                    out.push_str(&format!(
                        "{:<16} {:<8} {:<14} {}\n",
                        r.prgnam, r.version, has_src, r.description
                    ));
                }
                (0, out, String::new(), None)
            }
        }
        "remove" | "rm" | "delete" => {
            let mut force = false;
            let mut name: Option<&str> = None;
            for a in &args[1..] {
                if a == "--force" || a == "-f" {
                    force = true;
                } else {
                    name = Some(a.as_str());
                }
            }
            let Some(pkg_name) = name else {
                return (1, String::new(), "usage: thzpkg remove <name> [--force]\n".into(), None);
            };
            match thz_pkg::remove(&mut kernel.vfs, pkg_name, force, ts) {
                Ok(p) => (
                    0,
                    format!("Removed {}-{}\n", p.manifest.name, p.manifest.version),
                    String::new(),
                    None,
                ),
                Err(e) => (1, String::new(), format!("thzpkg remove: {}\n", e), None),
            }
        }
        "verify" => {
            let Some(target) = args.get(1) else {
                return (1, String::new(), "usage: thzpkg verify <name|file.thzpkg>\n".into(), None);
            };
            if thz_pkg::is_pkg_filename(target) {
                let abs = Vfs::normalize_path(&session.cwd, target);
                match kernel.vfs.read_file(&abs) {
                    Ok(bytes) => match thz_pkg::decode_any(&bytes, target) {
                        Ok(pkg) => (
                            0,
                            format!("OK: {} (valid, {} file(s))\n", pkg.summary_line(), pkg.files.len()),
                            String::new(),
                            None,
                        ),
                        Err(e) => (1, String::new(), format!("thzpkg verify: {}\n", e), None),
                    },
                    Err(e) => (1, String::new(), format!("thzpkg verify: {}\n", e), None),
                }
            } else {
                match thz_pkg::verify_installed(&kernel.vfs, target) {
                    Ok(n) => (0, format!("OK: {} ({} file(s) intact)\n", target, n), String::new(), None),
                    Err(e) => (1, String::new(), format!("thzpkg verify: {}\n", e), None),
                }
            }
        }
        "pack" => {
            if args.len() < 5 {
                return (
                    1,
                    String::new(),
                    "usage: thzpkg pack <dir> <out.thzpkg> <name> <version>\n".into(),
                    None,
                );
            }
            let src_dir = Vfs::normalize_path(&session.cwd, &args[1]);
            let out_file = Vfs::normalize_path(&session.cwd, &args[2]);
            let manifest = thz_pkg::PkgManifest {
                name: args[3].clone(),
                version: args[4].clone(),
                arch: "noarch".into(),
                description: format!("Packed from {}", src_dir),
                maintainer: "root@thz-bsd".into(),
                license: "BSD-2-Clause".into(),
                depends: Vec::new(),
            };
            match thz_pkg::pack_from_vfs(&kernel.vfs, &src_dir, manifest) {
                Ok(bytes) => match kernel.vfs.write_file(&out_file, &bytes, 0o644, ts) {
                    Ok(_) => (
                        0,
                        format!("Packed {} ({} bytes)\n", out_file, bytes.len()),
                        String::new(),
                        None,
                    ),
                    Err(e) => (1, String::new(), format!("thzpkg pack: {}\n", e), None),
                },
                Err(e) => (1, String::new(), format!("thzpkg pack: {}\n", e), None),
            }
        }
        "convert" => {
            if args.len() < 3 {
                return (
                    1,
                    String::new(),
                    "usage: thzpkg convert <in.deb|rpm|tar> <out.thzpkg>\n".into(),
                    None,
                );
            }
            let src = Vfs::normalize_path(&session.cwd, &args[1]);
            let dst = Vfs::normalize_path(&session.cwd, &args[2]);
            match kernel.vfs.read_file(&src) {
                Ok(bytes) => match thz_pkg::convert_to_thzpkg(&bytes, &src) {
                    Ok(out_bytes) => match kernel.vfs.write_file(&dst, &out_bytes, 0o644, ts) {
                        Ok(_) => (
                            0,
                            format!("Converted {} -> {} ({} bytes)\n", src, dst, out_bytes.len()),
                            String::new(),
                            None,
                        ),
                        Err(e) => (1, String::new(), format!("thzpkg convert: {}\n", e), None),
                    },
                    Err(e) => (1, String::new(), format!("thzpkg convert: {}\n", e), None),
                },
                Err(e) => (1, String::new(), format!("thzpkg convert: {}\n", e), None),
            }
        }
        _ => {
            let help = "THZ-BSD Package Manager (thzpkg)\n\
                        Commands:\n\
                          thzpkg avail                        List packages (.thzpkg/.deb/.rpm/.tar)\n\
                          thzpkg ports                        List .thzbuild source ports (/usr/ports)\n\
                          thzpkg build <name>                 Build .thzpkg from .thzbuild source\n\
                          thzpkg search <query>               Search available packages\n\
                          thzpkg install <name|file> [--bin]  Build from source first, binary fallback\n\
                          thzpkg convert <in> <out.thzpkg>    Convert .deb/.rpm/.tar to .thzpkg\n\
                          thzpkg remove <name> [--force]      Remove installed package\n\
                          thzpkg list                         List installed packages\n\
                          thzpkg info <name>                  Show installed package details\n\
                          thzpkg verify <name|file>           Verify archive or installed files\n\
                          thzpkg pack <dir> <out> <n> <v>     Create .thzpkg archive from VFS dir\n";
            (0, help.into(), String::new(), None)
        }
    }
}

fn run_wine(
    args: &[String],
    kernel: &Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let info_only = args.first().map(|s| s.as_str()) == Some("--info");
    let target = if info_only { args.get(1) } else { args.first() };
    let Some(exe) = target else {
        return (
            1,
            String::new(),
            "usage: wine [--info] <program.exe>\nTry: wine /home/root/.wine/drive_c/windows/system32/hello.exe\n".into(),
            None,
        );
    };
    let abs = Vfs::normalize_path(&session.cwd, exe);
    match kernel.vfs.read_file(&abs) {
        Ok(bytes) => {
            let res = if info_only {
                thz_win32::inspect_pe(&bytes)
            } else {
                thz_win32::run_pe(&abs, &bytes)
            };
            match res {
                Ok(out) => (0, out, String::new(), None),
                Err(e) => (1, String::new(), format!("wine: {}: {}\n", exe, e), None),
            }
        }
        Err(e) => (1, String::new(), format!("wine: {}: {}\n", exe, e), None),
    }
}

fn collect_find(vfs: &Vfs, path: &str, out: &mut String) {
    out.push_str(path);
    out.push('\n');
    if let Ok(entries) = vfs.readdir(path) {
        for e in entries {
            let child = if path == "/" {
                format!("/{}", e.name)
            } else {
                format!("{}/{}", path, e.name)
            };
            if e.kind == NodeKind::Directory {
                collect_find(vfs, &child, out);
            } else {
                out.push_str(&child);
                out.push('\n');
            }
        }
    }
}

fn collect_tree(vfs: &Vfs, path: &str, prefix: &str, out: &mut String) {
    if let Ok(entries) = vfs.readdir(path) {
        let len = entries.len();
        for (i, e) in entries.into_iter().enumerate() {
            let is_last = i + 1 == len;
            let branch = if is_last { "└── " } else { "├── " };
            out.push_str(&format!("{}{}{}\n", prefix, branch, e.name));
            if e.kind == NodeKind::Directory {
                let child = if path == "/" {
                    format!("/{}", e.name)
                } else {
                    format!("{}/{}", path, e.name)
                };
                let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
                collect_tree(vfs, &child, &next_prefix, out);
            }
        }
    }
}

struct KernelThzHost<'a> {
    kernel: &'a mut Kernel,
    cwd: &'a str,
    stdin_lines: Vec<String>,
    stdin_pos: usize,
}

impl<'a> KernelThzHost<'a> {
    fn new(kernel: &'a mut Kernel, cwd: &'a str, stdin: &str) -> Self {
        let stdin_lines = stdin.lines().map(|l| l.to_string()).collect();
        Self {
            kernel,
            cwd,
            stdin_lines,
            stdin_pos: 0,
        }
    }
}

impl<'a> thz_lang::ThzHost for KernelThzHost<'a> {
    fn read_file(&mut self, path: &str) -> Result<String, String> {
        let abs = Vfs::normalize_path(self.cwd, path);
        self.kernel
            .vfs
            .read_file(&abs)
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .map_err(|e| format!("{}: {}", abs, e))
    }

    fn write_file(&mut self, path: &str, data: &str) -> Result<usize, String> {
        let abs = Vfs::normalize_path(self.cwd, path);
        let ts = self.kernel.epoch_secs() * 1000;
        self.kernel
            .vfs
            .write_file(&abs, data.as_bytes(), 0o644, ts)
            .map(|_| data.len())
            .map_err(|e| format!("{}: {}", abs, e))
    }

    fn file_exists(&self, path: &str) -> bool {
        let abs = Vfs::normalize_path(self.cwd, path);
        self.kernel.vfs.stat(&abs).is_ok()
    }

    fn sha256_hex(&self, text: &str) -> String {
        thz_forensics::sha256_hex(text.as_bytes())
    }

    fn sysctl_get(&self, key: &str) -> Option<String> {
        self.kernel.sysctl.get(key).ok().map(|s| s.to_string())
    }

    fn uptime_secs(&self) -> u64 {
        self.kernel.uptime_secs()
    }

    fn read_line(&mut self) -> Option<String> {
        if self.stdin_pos < self.stdin_lines.len() {
            let line = self.stdin_lines[self.stdin_pos].clone();
            self.stdin_pos += 1;
            Some(line)
        } else {
            None
        }
    }

    fn append_file(&mut self, path: &str, data: &str) -> Result<usize, String> {
        let abs = Vfs::normalize_path(self.cwd, path);
        let ts = self.kernel.epoch_secs() * 1000;
        self.kernel
            .vfs
            .append_file(&abs, data.as_bytes(), ts)
            .map(|_| data.len())
            .map_err(|e| format!("{}: {}", abs, e))
    }

    fn remove_file(&mut self, path: &str) -> Result<(), String> {
        let abs = Vfs::normalize_path(self.cwd, path);
        let ts = self.kernel.epoch_secs() * 1000;
        self.kernel
            .vfs
            .unlink(&abs, ts)
            .map_err(|e| format!("{}: {}", abs, e))
    }

    fn list_dir(&self, path: &str) -> Result<Vec<String>, String> {
        let abs = Vfs::normalize_path(self.cwd, path);
        self.kernel
            .vfs
            .readdir(&abs)
            .map(|ents| ents.into_iter().map(|e| e.name).collect())
            .map_err(|e| format!("{}: {}", abs, e))
    }

    fn mkdir_p(&mut self, path: &str) -> Result<(), String> {
        let abs = Vfs::normalize_path(self.cwd, path);
        let ts = self.kernel.epoch_secs() * 1000;
        self.kernel
            .vfs
            .mkdir_p(&abs, 0o755, ts)
            .map_err(|e| format!("{}: {}", abs, e))
    }

    fn epoch_secs(&self) -> u64 {
        self.kernel.epoch_secs()
    }

    fn random_u64(&mut self) -> u64 {
        let mut x = self.kernel.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.kernel.rng_state = x;
        x
    }
}

fn run_thz_lang(
    args: &[String],
    stdin: &str,
    kernel: &mut Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("help");
    let ts = kernel.epoch_secs() * 1000;
    match sub {
        "version" | "--version" | "-v" => (
            0,
            "THZ-LANG 3.0.0 (thz-core-no_std, conformance v2.4/v3.0/v4-enxuta)\n".into(),
            String::new(),
            None,
        ),
        "gui" => {
            let file = args
                .get(1)
                .map(|p| Vfs::normalize_path(&session.cwd, p))
                .or_else(|| Some("/home/root/auditoria.thz".into()));
            (
                0,
                "Launching thz-edit for THZ-LANG...\n".into(),
                String::new(),
                Some(ShellAction::LaunchApp(AppLaunch::Editor(file))),
            )
        }
        "build-aot" | "agent" => (
            1,
            String::new(),
            format!(
                "thz {}: PlatformLimitation: requer toolchain externa (LLVM Clang/GraalVM/API LLM) indisponível em kernel bare-metal/WASM.\n",
                sub
            ),
            None,
        ),
        "run" | "check" | "ir" | "disasm" | "fmt" | "audit" | "doc" | "test" => {
            let Some(file) = args.get(1) else {
                return (1, String::new(), format!("usage: thz {} <file.thz>\n", sub), None);
            };
            let abs = Vfs::normalize_path(&session.cwd, file);
            let bytes = match kernel.vfs.read_file(&abs) {
                Ok(b) => b,
                Err(e) => return (1, String::new(), format!("thz: {}: {}\n", file, e), None),
            };
            let src = String::from_utf8_lossy(&bytes).to_string();
            match sub {
                "check" => match thz_lang::check_source(&src) {
                    Ok(c) => (
                        0,
                        format!(
                            "OK: {} ({} structs, {} rules, {} ops)\n",
                            c.program.name,
                            c.program.structs.len(),
                            c.program.rules.len(),
                            c.program.operations.len()
                        ),
                        String::new(),
                        None,
                    ),
                    Err(e) => (1, String::new(), format!("thz check: {}\n", e), None),
                },
                "ir" | "disasm" => match thz_lang::check_source(&src) {
                    Ok(c) => (0, c.disasm_listing(), String::new(), None),
                    Err(e) => (1, String::new(), format!("thz {}: {}\n", sub, e), None),
                },
                "fmt" => {
                    let legacy = args.iter().any(|a| a == "--legado" || a == "--legacy");
                    let write = args.iter().any(|a| a == "--escrever" || a == "-w");
                    match thz_lang::format_source(&src, legacy) {
                        Ok(formatted) => {
                            if write {
                                let _ = kernel.vfs.write_file(&abs, formatted.as_bytes(), 0o644, ts);
                                (0, format!("Formatted {}\n", abs), String::new(), None)
                            } else {
                                (0, formatted, String::new(), None)
                            }
                        }
                        Err(e) => (1, String::new(), format!("thz fmt: {}\n", e), None),
                    }
                }
                "audit" => {
                    let json = args.iter().any(|a| a == "--json");
                    let out_path = args
                        .windows(2)
                        .find(|w| w[0] == "--saida" || w[0] == "-o")
                        .map(|w| Vfs::normalize_path(&session.cwd, &w[1]));
                    match thz_lang::audit_source(&src, json) {
                        Ok(rep) => {
                            if let Some(op) = out_path {
                                let _ = kernel.vfs.write_file(&op, rep.as_bytes(), 0o644, ts);
                                (0, format!("Audit written to {}\n", op), String::new(), None)
                            } else {
                                (0, rep, String::new(), None)
                            }
                        }
                        Err(e) => (1, String::new(), format!("thz audit: {}\n", e), None),
                    }
                }
                "doc" => {
                    let out_path = args
                        .windows(2)
                        .find(|w| w[0] == "--saida" || w[0] == "-o")
                        .map(|w| Vfs::normalize_path(&session.cwd, &w[1]));
                    match thz_lang::doc_source(&src) {
                        Ok(md) => {
                            if let Some(op) = out_path {
                                let _ = kernel.vfs.write_file(&op, md.as_bytes(), 0o644, ts);
                                (0, format!("Docs written to {}\n", op), String::new(), None)
                            } else {
                                (0, md, String::new(), None)
                            }
                        }
                        Err(e) => (1, String::new(), format!("thz doc: {}\n", e), None),
                    }
                }
                _ => {
                    let budget = kernel.guardian.lang_step_budget();
                    let mut host = KernelThzHost::new(kernel, &session.cwd, stdin);
                    match thz_lang::run_source(&src, &mut host, budget) {
                        Ok(rep) => {
                            let mut out = rep.output;
                            out.push_str(&format!(
                                "[thz-lang] {} finished in {} steps (arenas={})\n",
                                rep.program_name, rep.steps_executed, rep.arenas_entered
                            ));
                            (0, out, String::new(), None)
                        }
                        Err(e) => (1, String::new(), format!("thz {}: {}\n", sub, e), None),
                    }
                }
            }
        }
        "eval" => {
            let code = args[1..].join(" ");
            if code.is_empty() {
                return (1, String::new(), "usage: thz eval \"<code...>\"\n".into(), None);
            }
            let budget = kernel.guardian.lang_step_budget();
            let mut host = KernelThzHost::new(kernel, &session.cwd, stdin);
            match thz_lang::run_source(&code, &mut host, budget) {
                Ok(rep) => {
                    let out = if rep.output.is_empty() {
                        format!("{}\n", rep.return_value.display_str())
                    } else {
                        rep.output
                    };
                    (0, out, String::new(), None)
                }
                Err(e) => (1, String::new(), format!("thz eval: {}\n", e), None),
            }
        }
        _ => (
            0,
            "THZ-LANG 3.0 CLI (no_std):\n  thz run <file.thz>                  Execute THZ program\n  thz check <file.thz>                Parse & validate syntax/dialect\n  thz fmt <file.thz> [--legado] [-w]  Format (enxuta or --legado)\n  thz audit <file.thz> [--json]       Governance & contract traceability\n  thz doc <file.thz> [-o out.md]      Generate Markdown documentation\n  thz ir <file.thz> | disasm          Emit IR listing\n  thz eval \"<code...>\"                Evaluate THZ expression/script\n  thz gui [file.thz]                  Open in thz-edit\n  thz version                         Show compiler version\n".into(),
            String::new(),
            None,
        ),
    }
}

fn run_thz_re(
    args: &[String],
    kernel: &mut Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("gui");
    if sub == "gui" {
        let file = args.get(1).map(|p| Vfs::normalize_path(&session.cwd, p));
        return (
            0,
            "Launching thz-re...\n".into(),
            String::new(),
            Some(ShellAction::LaunchApp(AppLaunch::Reverse(file))),
        );
    }
    let Some(file) = args.get(1) else {
        return (
            1,
            String::new(),
            "usage: thz-re [gui|info|disasm|entropy|recomp] <file>\n".into(),
            None,
        );
    };
    let abs = Vfs::normalize_path(&session.cwd, file);
    let data = match kernel.vfs.read_file(&abs) {
        Ok(b) => b,
        Err(e) => return (1, String::new(), format!("thz-re: {}: {}\n", file, e), None),
    };
    let report = thz_re::analyze_binary(&data);
    match sub {
        "info" | "entropy" => {
            let mut out = format!(
                "=== THZ-RE Binary Report: {} ===\n\
                 Format  : {} ({}, {}-bit, {} endian)\n\
                 Entry   : {:#010x} | Size: {} B\n\
                 Entropy : {:.3} bits/byte {} {}\n",
                abs,
                report.format.name(),
                report.arch,
                report.bits,
                report.endian,
                report.entry_point,
                data.len(),
                report.overall_entropy,
                thz_re::entropy_bar(report.overall_entropy, 16),
                if report.packed_suspect { "[PACKED SUSPECT]" } else { "" }
            );
            if !report.sections.is_empty() {
                out.push_str("\nSections:\n");
                for s in &report.sections {
                    out.push_str(&format!(
                        "  {:<12} vaddr={:#010x} off={:#06x} sz={:<6} {:<3} ent={:.2} {}\n",
                        s.name,
                        s.vaddr,
                        s.file_offset,
                        s.size,
                        s.flags,
                        s.entropy,
                        thz_re::entropy_bar(s.entropy, 10)
                    ));
                }
            }
            if !report.imports.is_empty() {
                out.push_str(&format!("\nImports: {}\n", report.imports.join(", ")));
            }
            (0, out, String::new(), None)
        }
        "disasm" => {
            let max_n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(32);
            let start = report.code_offset.min(data.len());
            let end = start.saturating_add(report.code_size).min(data.len());
            let code = if start < end { &data[start..end] } else { &data[..] };
            let insns = thz_re::disassemble_x86(code, report.entry_point, report.bits == 64, max_n);
            let mut out = format!("Disassembly ({} insns, base={:#x}):\n", insns.len(), report.entry_point);
            for insn in insns {
                out.push_str(&format!(
                    "  {:#010x}  {:<20} {} {}\n",
                    insn.addr, insn.bytes_hex, insn.mnemonic, insn.operands
                ));
            }
            (0, out, String::new(), None)
        }
        "recomp" => {
            let start = report.code_offset.min(data.len());
            let end = start.saturating_add(report.code_size).min(data.len());
            let code = if start < end { &data[start..end] } else { &data[..] };
            let insns = thz_re::disassemble_x86(code, report.entry_point, report.bits == 64, 64);
            let stub = thz_re::generate_recomp_stub(&abs, &report, &insns);
            if let Some(out_path) = args.get(2) {
                let abs_out = Vfs::normalize_path(&session.cwd, out_path);
                let ts = kernel.epoch_secs() * 1000;
                if let Err(e) = kernel.vfs.write_file(&abs_out, stub.as_bytes(), 0o644, ts) {
                    return (1, String::new(), format!("thz-re recomp: {}\n", e), None);
                }
                return (0, format!("Generated recomp stub -> {} ({} bytes)\n", abs_out, stub.len()), String::new(), None);
            }
            (0, stub, String::new(), None)
        }
        _ => (
            1,
            String::new(),
            "usage: thz-re [gui|info|disasm|entropy|recomp] <file>\n".into(),
            None,
        ),
    }
}

fn run_thz_carve(
    args: &[String],
    kernel: &mut Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let Some(img_arg) = args.first() else {
        return (1, String::new(), "usage: thz-carve <image_file> [out_dir]\n".into(), None);
    };
    let abs = Vfs::normalize_path(&session.cwd, img_arg);
    let data = match kernel.vfs.read_file(&abs) {
        Ok(b) => b,
        Err(e) => return (1, String::new(), format!("thz-carve: {}: {}\n", img_arg, e), None),
    };
    let out_dir = args
        .get(1)
        .map(|s| Vfs::normalize_path(&session.cwd, s))
        .unwrap_or_else(|| "/tmp/carved".into());
    let ts = kernel.epoch_secs() * 1000;
    match thz_forensics::carve_to_vfs(&mut kernel.vfs, &data, &out_dir, ts) {
        Ok(items) => {
            if items.is_empty() {
                return (0, "No known magic signatures found.\n".into(), String::new(), None);
            }
            let mut out = format!("Carved {} artifact(s) into {}:\n", items.len(), out_dir);
            for (c, path) in items {
                out.push_str(&format!(
                    "  {}  {:<12} off={:#08x} sz={:<6} sha256={}\n",
                    path,
                    c.kind,
                    c.offset,
                    c.size,
                    &c.sha256[..16]
                ));
            }
            (0, out, String::new(), None)
        }
        Err(e) => (1, String::new(), format!("thz-carve: {}\n", e), None),
    }
}

fn run_thz_disk(
    args: &[String],
    kernel: &Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let Some(img_arg) = args.first() else {
        return (1, String::new(), "usage: thz-disk <image_file>\n".into(), None);
    };
    let abs = Vfs::normalize_path(&session.cwd, img_arg);
    match kernel.vfs.read_file(&abs) {
        Ok(b) => (0, thz_forensics::inspect_disk_image(&b), String::new(), None),
        Err(e) => (1, String::new(), format!("thz-disk: {}: {}\n", img_arg, e), None),
    }
}

fn run_thz_custody(
    args: &[String],
    kernel: &mut Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("help");
    match sub {
        "collect" => {
            let mut out_path: Option<String> = None;
            let mut targets = Vec::new();
            let mut i = 1usize;
            while i < args.len() {
                if args[i] == "-o" && i + 1 < args.len() {
                    out_path = Some(Vfs::normalize_path(&session.cwd, &args[i + 1]));
                    i += 2;
                } else {
                    targets.push(Vfs::normalize_path(&session.cwd, &args[i]));
                    i += 1;
                }
            }
            if targets.is_empty() {
                targets.push("/etc".into());
            }
            let case_id = format!("CASE-{}", kernel.epoch_secs());
            match thz_forensics::generate_custody_markdown(kernel, &targets, &case_id) {
                Ok((md, merkle, count)) => {
                    if let Some(p) = out_path {
                        let ts = kernel.epoch_secs() * 1000;
                        if let Err(e) = kernel.vfs.write_file(&p, md.as_bytes(), 0o644, ts) {
                            return (1, String::new(), format!("thz-custody: {}\n", e), None);
                        }
                        return (
                            0,
                            format!("Custody report saved to {} ({} artifacts, Merkle: {})\n", p, count, merkle),
                            String::new(),
                            None,
                        );
                    }
                    (0, md, String::new(), None)
                }
                Err(e) => (1, String::new(), format!("thz-custody: {}\n", e), None),
            }
        }
        "verify" => {
            let Some(rep) = args.get(1) else {
                return (1, String::new(), "usage: thz-custody verify <report.md>\n".into(), None);
            };
            let abs = Vfs::normalize_path(&session.cwd, rep);
            let bytes = match kernel.vfs.read_file(&abs) {
                Ok(b) => b,
                Err(e) => return (1, String::new(), format!("thz-custody verify: {}\n", e), None),
            };
            let txt = String::from_utf8_lossy(&bytes);
            let v = thz_forensics::verify_custody_markdown(&kernel.vfs, &txt);
            let ok = v.modified.is_empty() && v.missing.is_empty() && v.expected_merkle == v.actual_merkle;
            let mut out = format!(
                "Custody Verification: {}\nIntact: {} | Modified: {} | Missing: {}\nExpected Merkle: {}\nActual Merkle  : {}\n",
                if ok { "INTACT" } else { "TAMPERED/MISMATCH" },
                v.intact,
                v.modified.len(),
                v.missing.len(),
                v.expected_merkle,
                v.actual_merkle
            );
            for m in &v.modified {
                out.push_str(&format!("  [MODIFIED] {}\n", m));
            }
            for m in &v.missing {
                out.push_str(&format!("  [MISSING]  {}\n", m));
            }
            (if ok { 0 } else { 1 }, out, String::new(), None)
        }
        _ => (
            0,
            "usage: thz-custody collect <path...> [-o report.md] | verify <report.md>\n".into(),
            String::new(),
            None,
        ),
    }
}

fn run_cpuguardian(args: &[String], kernel: &mut Kernel) -> (i32, String, String, Option<ShellAction>) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("status");
    match sub {
        "brake" | "stop" => {
            let n = kernel.guardian.engage_brake(&mut kernel.procs);
            kernel.sync_dynamic_proc_and_sysctl();
            (0, format!("CpuGuardian BRAKE engaged: {} user process(es) suspended\n", n), String::new(), None)
        }
        "release" | "resume" => {
            let n = kernel.guardian.release_brake(&mut kernel.procs);
            kernel.sync_dynamic_proc_and_sysctl();
            (0, format!("CpuGuardian BRAKE released: {} process(es) resumed\n", n), String::new(), None)
        }
        "budget" => {
            let Some(ms) = args.get(1).and_then(|s| s.parse::<f64>().ok()) else {
                return (1, String::new(), "usage: cpuguardian budget <ms>\n".into(), None);
            };
            kernel.guardian.frame_budget_ms = ms.max(1.0);
            (0, format!("CpuGuardian frame budget set to {:.1} ms\n", kernel.guardian.frame_budget_ms), String::new(), None)
        }
        _ => (
            0,
            format!(
                "CpuGuardian Status:\n  Enabled       : {}\n  Brake Active  : {}\n  Frame Delta   : {:.2} ms (peak {:.2} ms, budget {:.1} ms)\n  Overload Evts : {}\n  Frozen PIDs   : {}\n",
                kernel.guardian.enabled,
                kernel.guardian.brake_active,
                kernel.guardian.last_delta_ms,
                kernel.guardian.peak_delta_ms,
                kernel.guardian.frame_budget_ms,
                kernel.guardian.overload_events,
                kernel.guardian.frozen_pids.len()
            ),
            String::new(),
            None,
        ),
    }
}

fn run_thz_escpos(
    args: &[String],
    kernel: &mut Kernel,
    session: &ShellSession,
) -> (i32, String, String, Option<ShellAction>) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("gui");
    let send_uart = args.iter().any(|a| a == "--uart");
    let ts = kernel.epoch_secs() * 1000;

    if sub == "gui" {
        return (
            0,
            "Launching thz-escpos...\n".into(),
            String::new(),
            Some(ShellAction::LaunchApp(AppLaunch::EscPos)),
        );
    }

    if sub == "inspect" {
        let path = args
            .get(1)
            .map(|p| Vfs::normalize_path(&session.cwd, p))
            .unwrap_or_else(|| "/var/spool/escpos/last.escpos".into());
        return match kernel.vfs.read_file(&path) {
            Ok(b) => (0, thz_escpos::inspect_escpos(&b), String::new(), None),
            Err(e) => (1, String::new(), format!("thz-escpos inspect: {}\n", e), None),
        };
    }

    let bytes = match sub {
        "test" => thz_escpos::build_selftest_ticket(&kernel.boot_info.arch, "1.0-RELEASE"),
        "custody" => {
            let targets = alloc::vec![String::from("/etc")];
            let case_id = format!("CASE-{}", kernel.epoch_secs());
            let (_, merkle, cnt) = thz_forensics::generate_custody_markdown(kernel, &targets, &case_id)
                .unwrap_or_else(|_| (String::new(), thz_forensics::sha256_hex(b"empty"), 0));
            thz_escpos::build_custody_ticket(&case_id, &merkle, cnt, kernel.epoch_secs())
        }
        "text" => {
            let msg_parts: Vec<&str> = args[1..]
                .iter()
                .filter(|a| a.as_str() != "--uart")
                .map(|s| s.as_str())
                .collect();
            if msg_parts.is_empty() {
                thz_escpos::build_custom_ticket("THZ-BSD THERMAL", &["THZ-BSD Serial Print"])
            } else {
                thz_escpos::build_custom_ticket("THZ-BSD THERMAL", &msg_parts)
            }
        }
        _ => {
            return (
                0,
                "usage: thz-escpos [gui|test|custody|text <msg>|inspect <file>] [--uart]\n".into(),
                String::new(),
                None,
            );
        }
    };

    let _ = kernel.vfs.mkdir_p("/var/spool/escpos", 0o755, ts);
    let _ = kernel.vfs.write_file("/var/spool/escpos/last.escpos", &bytes, 0o644, ts);
    if send_uart {
        for &b in &bytes {
            if kernel.serial_out.len() >= 16_384 {
                kernel.serial_out.pop_front();
            }
            kernel.serial_out.push_back(b);
        }
    }
    (
        0,
        format!(
            "Spool updated (/var/spool/escpos/last.escpos, {} bytes){}\n",
            bytes.len(),
            if send_uart { " + sent to UART0/COM1" } else { "" }
        ),
        String::new(),
        None,
    )
}
