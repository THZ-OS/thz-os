//! In-memory BSD Virtual File System (`hier(7)`) with `/dev` (`devfs`),
//! `/proc` (`procfs`), permissions, timestamps, symlinks, and snapshot export/import.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use thz_abi::Errno;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Directory,
    Symlink,
    CharDev,
}

#[derive(Clone, Debug)]
pub struct VfsNode {
    pub ino: u64,
    pub kind: NodeKind,
    pub mode: u16,
    pub uid: u32,
    pub gid: u32,
    pub mtime_ms: u64,
    pub data: Vec<u8>,
    pub symlink_target: Option<String>,
    pub children: BTreeMap<String, u64>,
}

#[derive(Clone, Debug)]
pub struct StatInfo {
    pub ino: u64,
    pub kind: NodeKind,
    pub mode: u16,
    pub uid: u32,
    pub gid: u32,
    pub size: usize,
    pub mtime_ms: u64,
}

#[derive(Clone, Debug)]
pub struct DirEntry {
    pub name: String,
    pub ino: u64,
    pub kind: NodeKind,
    pub mode: u16,
    pub size: usize,
}

#[derive(Clone, Debug)]
pub struct MountEntry {
    pub fs_type: String,
    pub source: String,
    pub target: String,
    pub flags: String,
}

pub struct Vfs {
    nodes: BTreeMap<u64, VfsNode>,
    next_ino: u64,
    pub mounts: Vec<MountEntry>,
}

impl Vfs {
    pub fn new(now_ms: u64) -> Self {
        let mut vfs = Self {
            nodes: BTreeMap::new(),
            next_ino: 2,
            mounts: vec![
                MountEntry {
                    fs_type: "ufs-mem".into(),
                    source: "/dev/md0".into(),
                    target: "/".into(),
                    flags: "rw".into(),
                },
                MountEntry {
                    fs_type: "devfs".into(),
                    source: "devfs".into(),
                    target: "/dev".into(),
                    flags: "rw".into(),
                },
                MountEntry {
                    fs_type: "procfs".into(),
                    source: "procfs".into(),
                    target: "/proc".into(),
                    flags: "ro".into(),
                },
            ],
        };
        vfs.nodes.insert(
            1,
            VfsNode {
                ino: 1,
                kind: NodeKind::Directory,
                mode: 0o755,
                uid: 0,
                gid: 0,
                mtime_ms: now_ms,
                data: Vec::new(),
                symlink_target: None,
                children: BTreeMap::new(),
            },
        );
        vfs.seed_bsd_hier(now_ms);
        vfs
    }

    /// Normalizes a path against `cwd`, resolving `.` and `..`.
    pub fn normalize_path(cwd: &str, path: &str) -> String {
        let raw = if path.starts_with('/') {
            path.to_string()
        } else if cwd == "/" {
            format!("/{}", path)
        } else {
            format!("{}/{}", cwd, path)
        };
        let mut parts: Vec<&str> = Vec::new();
        for seg in raw.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    }

    fn resolve_ino(&self, abs_path: &str, follow_last: bool) -> Result<u64, Errno> {
        let norm = Self::normalize_path("/", abs_path);
        if norm == "/" {
            return Ok(1);
        }
        let mut cur = 1u64;
        let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
        for (idx, part) in parts.iter().enumerate() {
            let node = self.nodes.get(&cur).ok_or(Errno::ENOENT)?;
            if node.kind != NodeKind::Directory {
                return Err(Errno::ENOTDIR);
            }
            let next_ino = *node.children.get(*part).ok_or(Errno::ENOENT)?;
            let next_node = self.nodes.get(&next_ino).ok_or(Errno::ENOENT)?;
            let is_last = idx + 1 == parts.len();
            if next_node.kind == NodeKind::Symlink && (!is_last || follow_last) {
                if let Some(ref target) = next_node.symlink_target {
                    let resolved = if target.starts_with('/') {
                        target.clone()
                    } else {
                        let parent = parts[..idx].join("/");
                        if parent.is_empty() {
                            format!("/{}", target)
                        } else {
                            format!("/{}/{}", parent, target)
                        }
                    };
                    cur = self.resolve_ino(&resolved, true)?;
                    continue;
                }
            }
            cur = next_ino;
        }
        Ok(cur)
    }

    fn split_parent(abs_path: &str) -> Result<(String, String), Errno> {
        let norm = Self::normalize_path("/", abs_path);
        if norm == "/" {
            return Err(Errno::EEXIST);
        }
        let pos = norm.rfind('/').ok_or(Errno::EINVAL)?;
        let parent = if pos == 0 { "/" } else { &norm[..pos] };
        let name = &norm[pos + 1..];
        if name.is_empty() {
            return Err(Errno::EINVAL);
        }
        Ok((parent.to_string(), name.to_string()))
    }

    pub fn mkdir(&mut self, abs_path: &str, mode: u16, now_ms: u64) -> Result<u64, Errno> {
        let (parent_path, name) = Self::split_parent(abs_path)?;
        let parent_ino = self.resolve_ino(&parent_path, true)?;
        let parent = self.nodes.get(&parent_ino).ok_or(Errno::ENOENT)?;
        if parent.kind != NodeKind::Directory {
            return Err(Errno::ENOTDIR);
        }
        if parent.children.contains_key(&name) {
            return Err(Errno::EEXIST);
        }
        let ino = self.next_ino;
        self.next_ino += 1;
        self.nodes.insert(
            ino,
            VfsNode {
                ino,
                kind: NodeKind::Directory,
                mode,
                uid: 0,
                gid: 0,
                mtime_ms: now_ms,
                data: Vec::new(),
                symlink_target: None,
                children: BTreeMap::new(),
            },
        );
        if let Some(p) = self.nodes.get_mut(&parent_ino) {
            p.children.insert(name, ino);
            p.mtime_ms = now_ms;
        }
        Ok(ino)
    }

    pub fn mkdir_p(&mut self, abs_path: &str, mode: u16, now_ms: u64) -> Result<(), Errno> {
        let norm = Self::normalize_path("/", abs_path);
        let mut cur_path = String::new();
        for seg in norm.split('/').filter(|s| !s.is_empty()) {
            cur_path.push('/');
            cur_path.push_str(seg);
            match self.resolve_ino(&cur_path, true) {
                Ok(ino) => {
                    if self.nodes.get(&ino).map(|n| n.kind) != Some(NodeKind::Directory) {
                        return Err(Errno::ENOTDIR);
                    }
                }
                Err(Errno::ENOENT) => {
                    self.mkdir(&cur_path, mode, now_ms)?;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    pub fn write_file(
        &mut self,
        abs_path: &str,
        data: &[u8],
        mode: u16,
        now_ms: u64,
    ) -> Result<u64, Errno> {
        if let Ok(ino) = self.resolve_ino(abs_path, true) {
            let node = self.nodes.get_mut(&ino).ok_or(Errno::ENOENT)?;
            if node.kind == NodeKind::Directory {
                return Err(Errno::EISDIR);
            }
            if node.kind == NodeKind::CharDev {
                return Ok(ino);
            }
            node.data = data.to_vec();
            node.mtime_ms = now_ms;
            return Ok(ino);
        }
        let (parent_path, name) = Self::split_parent(abs_path)?;
        let parent_ino = self.resolve_ino(&parent_path, true)?;
        let parent_kind = self.nodes.get(&parent_ino).ok_or(Errno::ENOENT)?.kind;
        if parent_kind != NodeKind::Directory {
            return Err(Errno::ENOTDIR);
        }
        let ino = self.next_ino;
        self.next_ino += 1;
        self.nodes.insert(
            ino,
            VfsNode {
                ino,
                kind: NodeKind::File,
                mode,
                uid: 0,
                gid: 0,
                mtime_ms: now_ms,
                data: data.to_vec(),
                symlink_target: None,
                children: BTreeMap::new(),
            },
        );
        if let Some(p) = self.nodes.get_mut(&parent_ino) {
            p.children.insert(name, ino);
            p.mtime_ms = now_ms;
        }
        Ok(ino)
    }

    pub fn append_file(&mut self, abs_path: &str, data: &[u8], now_ms: u64) -> Result<(), Errno> {
        if let Ok(ino) = self.resolve_ino(abs_path, true) {
            let node = self.nodes.get_mut(&ino).ok_or(Errno::ENOENT)?;
            if node.kind == NodeKind::Directory {
                return Err(Errno::EISDIR);
            }
            if node.kind == NodeKind::CharDev {
                return Ok(());
            }
            node.data.extend_from_slice(data);
            node.mtime_ms = now_ms;
            Ok(())
        } else {
            self.write_file(abs_path, data, 0o644, now_ms).map(|_| ())
        }
    }

    pub fn create_symlink(
        &mut self,
        abs_path: &str,
        target: &str,
        now_ms: u64,
    ) -> Result<u64, Errno> {
        let (parent_path, name) = Self::split_parent(abs_path)?;
        let parent_ino = self.resolve_ino(&parent_path, true)?;
        let parent = self.nodes.get(&parent_ino).ok_or(Errno::ENOENT)?;
        if parent.kind != NodeKind::Directory {
            return Err(Errno::ENOTDIR);
        }
        if parent.children.contains_key(&name) {
            return Err(Errno::EEXIST);
        }
        let ino = self.next_ino;
        self.next_ino += 1;
        self.nodes.insert(
            ino,
            VfsNode {
                ino,
                kind: NodeKind::Symlink,
                mode: 0o777,
                uid: 0,
                gid: 0,
                mtime_ms: now_ms,
                data: target.as_bytes().to_vec(),
                symlink_target: Some(target.to_string()),
                children: BTreeMap::new(),
            },
        );
        if let Some(p) = self.nodes.get_mut(&parent_ino) {
            p.children.insert(name, ino);
            p.mtime_ms = now_ms;
        }
        Ok(ino)
    }

    pub fn create_chardev(&mut self, abs_path: &str, mode: u16, now_ms: u64) -> Result<u64, Errno> {
        let (parent_path, name) = Self::split_parent(abs_path)?;
        let parent_ino = self.resolve_ino(&parent_path, true)?;
        let ino = self.next_ino;
        self.next_ino += 1;
        self.nodes.insert(
            ino,
            VfsNode {
                ino,
                kind: NodeKind::CharDev,
                mode,
                uid: 0,
                gid: 0,
                mtime_ms: now_ms,
                data: Vec::new(),
                symlink_target: None,
                children: BTreeMap::new(),
            },
        );
        if let Some(p) = self.nodes.get_mut(&parent_ino) {
            p.children.insert(name, ino);
        }
        Ok(ino)
    }

    pub fn read_file(&self, abs_path: &str) -> Result<Vec<u8>, Errno> {
        let norm = Self::normalize_path("/", abs_path);
        if norm == "/dev/null" {
            return Ok(Vec::new());
        }
        if norm == "/dev/zero" {
            return Ok(vec![0u8; 64]);
        }
        let ino = self.resolve_ino(&norm, true)?;
        let node = self.nodes.get(&ino).ok_or(Errno::ENOENT)?;
        if node.kind == NodeKind::Directory {
            return Err(Errno::EISDIR);
        }
        Ok(node.data.clone())
    }

    pub fn stat(&self, abs_path: &str) -> Result<StatInfo, Errno> {
        let ino = self.resolve_ino(abs_path, true)?;
        let node = self.nodes.get(&ino).ok_or(Errno::ENOENT)?;
        Ok(StatInfo {
            ino: node.ino,
            kind: node.kind,
            mode: node.mode,
            uid: node.uid,
            gid: node.gid,
            size: node.data.len(),
            mtime_ms: node.mtime_ms,
        })
    }

    pub fn readdir(&self, abs_path: &str) -> Result<Vec<DirEntry>, Errno> {
        let ino = self.resolve_ino(abs_path, true)?;
        let node = self.nodes.get(&ino).ok_or(Errno::ENOENT)?;
        if node.kind != NodeKind::Directory {
            return Err(Errno::ENOTDIR);
        }
        let mut out = Vec::with_capacity(node.children.len());
        for (name, child_ino) in &node.children {
            if let Some(child) = self.nodes.get(child_ino) {
                out.push(DirEntry {
                    name: name.clone(),
                    ino: child.ino,
                    kind: child.kind,
                    mode: child.mode,
                    size: child.data.len(),
                });
            }
        }
        Ok(out)
    }

    pub fn unlink(&mut self, abs_path: &str, now_ms: u64) -> Result<(), Errno> {
        let (parent_path, name) = Self::split_parent(abs_path)?;
        let parent_ino = self.resolve_ino(&parent_path, true)?;
        let child_ino = *self
            .nodes
            .get(&parent_ino)
            .ok_or(Errno::ENOENT)?
            .children
            .get(&name)
            .ok_or(Errno::ENOENT)?;
        let child = self.nodes.get(&child_ino).ok_or(Errno::ENOENT)?;
        if child.kind == NodeKind::Directory && !child.children.is_empty() {
            return Err(Errno::ENOTEMPTY);
        }
        self.nodes.remove(&child_ino);
        if let Some(p) = self.nodes.get_mut(&parent_ino) {
            p.children.remove(&name);
            p.mtime_ms = now_ms;
        }
        Ok(())
    }

    pub fn remove_recursive(&mut self, abs_path: &str, now_ms: u64) -> Result<(), Errno> {
        let norm = Self::normalize_path("/", abs_path);
        if norm == "/" {
            return Err(Errno::EPERM);
        }
        let ino = self.resolve_ino(&norm, false)?;
        let kind = self.nodes.get(&ino).ok_or(Errno::ENOENT)?.kind;
        if kind == NodeKind::Directory {
            let names: Vec<String> = self
                .nodes
                .get(&ino)
                .map(|n| n.children.keys().cloned().collect())
                .unwrap_or_default();
            for name in names {
                let child_path = format!("{}/{}", norm, name);
                self.remove_recursive(&child_path, now_ms)?;
            }
        }
        self.unlink(&norm, now_ms)
    }

    pub fn chmod(&mut self, abs_path: &str, mode: u16) -> Result<(), Errno> {
        let ino = self.resolve_ino(abs_path, true)?;
        let node = self.nodes.get_mut(&ino).ok_or(Errno::ENOENT)?;
        node.mode = mode;
        Ok(())
    }

    pub fn rename(&mut self, src: &str, dst: &str, now_ms: u64) -> Result<(), Errno> {
        let src_norm = Self::normalize_path("/", src);
        let dst_norm = Self::normalize_path("/", dst);
        if src_norm == dst_norm {
            return Ok(());
        }
        let (src_parent_path, src_name) = Self::split_parent(&src_norm)?;
        let src_parent_ino = self.resolve_ino(&src_parent_path, true)?;
        let child_ino = *self
            .nodes
            .get(&src_parent_ino)
            .ok_or(Errno::ENOENT)?
            .children
            .get(&src_name)
            .ok_or(Errno::ENOENT)?;

        let final_dst = if let Ok(dst_ino) = self.resolve_ino(&dst_norm, true) {
            if self.nodes.get(&dst_ino).map(|n| n.kind) == Some(NodeKind::Directory) {
                format!("{}/{}", dst_norm.trim_end_matches('/'), src_name)
            } else {
                dst_norm
            }
        } else {
            dst_norm
        };

        let (dst_parent_path, dst_name) = Self::split_parent(&final_dst)?;
        let dst_parent_ino = self.resolve_ino(&dst_parent_path, true)?;
        if let Some(p) = self.nodes.get_mut(&src_parent_ino) {
            p.children.remove(&src_name);
            p.mtime_ms = now_ms;
        }
        if let Some(p) = self.nodes.get_mut(&dst_parent_ino) {
            p.children.insert(dst_name, child_ino);
            p.mtime_ms = now_ms;
        }
        Ok(())
    }

    pub fn total_used_bytes(&self) -> usize {
        self.nodes.values().map(|n| n.data.len() + 64).sum()
    }

    /// Deterministic binary snapshot of `/home` and `/etc` user-editable files.
    /// Format: magic `"THZS"` (4B) + count (u32 LE) + [path_len u32, path bytes, mode u16, data_len u32, data bytes]...
    pub fn export_snapshot(&self) -> Vec<u8> {
        let mut entries: Vec<(String, u16, Vec<u8>)> = Vec::new();
        self.collect_files("/home", &mut entries);
        self.collect_files("/etc", &mut entries);
        self.collect_files("/var/db/thzpkg", &mut entries);
        self.collect_files("/usr/local", &mut entries);

        let mut out = Vec::new();
        out.extend_from_slice(b"THZS");
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (path, mode, data) in entries {
            let pb = path.as_bytes();
            out.extend_from_slice(&(pb.len() as u32).to_le_bytes());
            out.extend_from_slice(pb);
            out.extend_from_slice(&mode.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&data);
        }
        out
    }

    pub fn import_snapshot(&mut self, buf: &[u8], now_ms: u64) -> Result<usize, Errno> {
        if buf.len() < 8 || &buf[0..4] != b"THZS" {
            return Err(Errno::EINVAL);
        }
        let count = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
        let mut pos = 8usize;
        let mut imported = 0usize;
        for _ in 0..count {
            if pos + 4 > buf.len() {
                return Err(Errno::EINVAL);
            }
            let plen = u32::from_le_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
            pos += 4;
            if pos + plen + 6 > buf.len() {
                return Err(Errno::EINVAL);
            }
            let path = core::str::from_utf8(&buf[pos..pos + plen])
                .map_err(|_| Errno::EINVAL)?
                .to_string();
            pos += plen;
            let mode = u16::from_le_bytes([buf[pos], buf[pos + 1]]);
            pos += 2;
            let dlen = u32::from_le_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
            pos += 4;
            if pos + dlen > buf.len() {
                return Err(Errno::EINVAL);
            }
            let data = &buf[pos..pos + dlen];
            pos += dlen;
            if let Some(parent) = path.rfind('/').map(|i| if i == 0 { "/" } else { &path[..i] }) {
                let _ = self.mkdir_p(parent, 0o755, now_ms);
            }
            self.write_file(&path, data, mode, now_ms)?;
            imported += 1;
        }
        Ok(imported)
    }

    fn collect_files(&self, dir_path: &str, out: &mut Vec<(String, u16, Vec<u8>)>) {
        if let Ok(entries) = self.readdir(dir_path) {
            for e in entries {
                let child = if dir_path == "/" {
                    format!("/{}", e.name)
                } else {
                    format!("{}/{}", dir_path, e.name)
                };
                match e.kind {
                    NodeKind::Directory => self.collect_files(&child, out),
                    NodeKind::File => {
                        if let Ok(data) = self.read_file(&child) {
                            out.push((child, e.mode, data));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn seed_bsd_hier(&mut self, now_ms: u64) {
        for dir in [
            "/bin",
            "/boot",
            "/boot/kernel",
            "/dev",
            "/etc",
            "/home",
            "/home/root",
            "/proc",
            "/root",
            "/sbin",
            "/tmp",
            "/usr",
            "/usr/bin",
            "/usr/local",
            "/usr/local/bin",
            "/usr/share",
            "/usr/share/man",
            "/var",
            "/var/db",
            "/var/db/thzpkg",
            "/var/log",
            "/var/run",
        ] {
            let _ = self.mkdir_p(dir, 0o755, now_ms);
        }

        // /dev devices
        for dev in ["null", "zero", "random", "urandom", "ttyv0", "ttyv1", "ttyv2", "ttyv3", "fb0"] {
            let _ = self.create_chardev(&format!("/dev/{}", dev), 0o666, now_ms);
        }

        let _ = self.write_file(
            "/boot/loader.conf",
            b"# THZ-BSD Stage-2 Loader Configuration\nautoboot_delay=\"5\"\nbeastie_theme=\"THZ\"\nwayland_enable=\"YES\"\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/hostname",
            b"thz-bsd.local\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/kbdmap.conf",
            b"br-abnt2\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/rc.conf",
            b"hostname=\"thz-bsd.local\"\nsyslogd_enable=\"YES\"\ndevd_enable=\"YES\"\nwayland_enable=\"YES\"\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/fstab",
            b"# Device\tMountpoint\tFStype\tOptions\n/dev/md0\t/\t\tufs-mem\trw\ndevfs\t\t/dev\t\tdevfs\trw\nprocfs\t\t/proc\t\tprocfs\tro\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/passwd",
            b"root:*:0:0:Charlie &:/home/root:/bin/sh\ndaemon:*:1:1:Owner of many system processes:/root:/usr/sbin/nologin\nwayland:*:80:80:Wayland Compositor:/var/run:/usr/sbin/nologin\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/group",
            b"wheel:*:0:root\ndaemon:*:1:daemon\nvideo:*:44:root,wayland\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/motd",
            b"Welcome to THZ-BSD 1.0-RELEASE (wasm32)!\n\n * Docs & Manpages: type `man thz-bsd` or `help`\n * Desktop: Wayland compositor runs on ttyv3 (VT4)\n * Switch VTs: Alt+F1..F4 or use the VMM toolbar\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/profile",
            b"export PATH=/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/bin\nexport HOME=/home/root\nexport TERM=xterm-256color\nexport WAYLAND_DISPLAY=wayland-0\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/rc",
            b"#!/bin/sh\n# THZ-BSD multi-user initialization script\necho \"Starting THZ-BSD userland services...\"\nsysctl kern.ostype\nsysctl kern.osrelease\necho \"Mounting filesystems from /etc/fstab...\"\necho \"System initialization complete.\"\n",
            0o755,
            now_ms,
        );
        let _ = self.write_file(
            "/home/root/README.txt",
            b"THZ-BSD 1.0-RELEASE\n===================\nYou are running a pure-Rust BSD-inspired operating system compiled to WebAssembly.\n\nTry these commands in the terminal:\n  uname -a\n  sysctl -a\n  ps aux\n  ls -la /etc\n  cat /proc/meminfo\n  man wayland\n\nFiles under /home and /etc can be persisted to IndexedDB using the VMM Snapshot button.\n",
            0o644,
            now_ms,
        );
        let _ = self.write_file(
            "/home/root/welcome.sh",
            b"#!/bin/sh\necho \"Hello from THZ-BSD!\"\nuname -a\nuptime\n",
            0o755,
            now_ms,
        );
        let _ = self.write_file(
            "/etc/thzpkg.conf",
            b"# THZ-BSD Package Manager Configuration (Phase 2)\nPKG_DBDIR=\"/var/db/thzpkg\"\nPKG_EXT=\".thzpkg\"\n",
            0o644,
            now_ms,
        );
        let _ = self.create_symlink("/bin/sh", "/sbin/init", now_ms);
    }
}
