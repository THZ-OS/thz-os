//! Hierarchical BSD `sysctl` Management Information Base (MIB).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use thz_abi::Errno;

#[derive(Clone, Debug)]
pub struct SysctlEntry {
    pub value: String,
    pub writable: bool,
}

pub struct SysctlMib {
    entries: BTreeMap<String, SysctlEntry>,
}

impl SysctlMib {
    pub fn new(fb_width: u32, fb_height: u32, phys_mem_kb: u32) -> Self {
        let mut mib = Self {
            entries: BTreeMap::new(),
        };
        mib.insert_ro("kern.ostype", "THZ-BSD");
        mib.insert_ro("kern.osrelease", "1.0-RELEASE");
        mib.insert_ro("kern.version", "THZ-BSD 1.0-RELEASE #0: wasm32-thz-kernel");
        mib.insert_rw("kern.hostname", "thz-bsd.local");
        mib.insert_ro("kern.boottime", "0");
        mib.insert_ro("kern.nproc", "2");
        mib.insert_ro("hw.machine", "wasm32");
        mib.insert_ro("hw.model", "THZ-WASM Virtual Processor");
        mib.insert_ro("hw.ncpu", "1");
        mib.insert_ro("hw.physmem", &format!("{}", (phys_mem_kb as u64) * 1024));
        mib.insert_ro("hw.usermem", &format!("{}", (phys_mem_kb as u64) * 768));
        mib.insert_ro("vm.stats.free_kb", &format!("{}", phys_mem_kb));
        mib.insert_ro("vm.stats.used_kb", "4096");
        mib.insert_rw("net.inet.ip.forwarding", "0");
        mib.insert_ro("machdep.wayland.clients", "0");
        mib.insert_ro("machdep.fb.resolution", &format!("{}x{}", fb_width, fb_height));
        mib
    }

    pub fn insert_ro(&mut self, key: &str, val: &str) {
        self.entries.insert(
            key.to_string(),
            SysctlEntry {
                value: val.to_string(),
                writable: false,
            },
        );
    }

    pub fn insert_rw(&mut self, key: &str, val: &str) {
        self.entries.insert(
            key.to_string(),
            SysctlEntry {
                value: val.to_string(),
                writable: true,
            },
        );
    }

    /// Kernel-internal update (bypasses read-only check).
    pub fn set_kernel(&mut self, key: &str, val: &str) {
        if let Some(e) = self.entries.get_mut(key) {
            e.value = val.to_string();
        } else {
            self.insert_ro(key, val);
        }
    }

    pub fn get(&self, key: &str) -> Result<&str, Errno> {
        self.entries
            .get(key)
            .map(|e| e.value.as_str())
            .ok_or(Errno::ENOENT)
    }

    pub fn set(&mut self, key: &str, val: &str) -> Result<String, Errno> {
        let entry = self.entries.get_mut(key).ok_or(Errno::ENOENT)?;
        if !entry.writable {
            return Err(Errno::EPERM);
        }
        let old = entry.value.clone();
        entry.value = val.to_string();
        Ok(old)
    }

    pub fn list(&self, prefix: &str) -> Vec<(&str, &str)> {
        self.entries
            .iter()
            .filter(|(k, _)| prefix.is_empty() || k.starts_with(prefix))
            .map(|(k, v)| (k.as_str(), v.value.as_str()))
            .collect()
    }
}
