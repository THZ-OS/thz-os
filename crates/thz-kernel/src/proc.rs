//! BSD Process Table & Signal management.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use thz_abi::Errno;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcState {
    Run,
    Sleep,
    Stop,
    Zombie,
}

impl ProcState {
    pub fn code(self) -> &'static str {
        match self {
            ProcState::Run => "R",
            ProcState::Sleep => "S",
            ProcState::Stop => "T",
            ProcState::Zombie => "Z",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    SIGINT = 2,
    SIGKILL = 9,
    SIGTERM = 15,
    SIGCONT = 18,
    SIGSTOP = 19,
}

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub uid: u32,
    pub state: ProcState,
    pub mem_kb: u32,
    pub cpu_ticks: u64,
    pub tty: String,
    pub command: String,
}

pub struct ProcessTable {
    procs: Vec<Process>,
    next_pid: u32,
}

impl ProcessTable {
    pub fn new() -> Self {
        let procs = vec![
            Process {
                pid: 0,
                ppid: 0,
                uid: 0,
                state: ProcState::Run,
                mem_kb: 4096,
                cpu_ticks: 10,
                tty: "?".into(),
                command: "[kernel]".into(),
            },
            Process {
                pid: 1,
                ppid: 0,
                uid: 0,
                state: ProcState::Sleep,
                mem_kb: 512,
                cpu_ticks: 2,
                tty: "?".into(),
                command: "/sbin/init".into(),
            },
        ];
        Self { procs, next_pid: 2 }
    }

    pub fn spawn(&mut self, ppid: u32, tty: &str, command: &str, mem_kb: u32) -> u32 {
        let pid = self.next_pid;
        self.next_pid += 1;
        self.procs.push(Process {
            pid,
            ppid,
            uid: 0,
            state: ProcState::Run,
            mem_kb,
            cpu_ticks: 1,
            tty: tty.to_string(),
            command: command.to_string(),
        });
        pid
    }

    pub fn kill(&mut self, pid: u32, sig: Signal) -> Result<(), Errno> {
        if pid <= 1 {
            return Err(Errno::EPERM);
        }
        let idx = self
            .procs
            .iter()
            .position(|p| p.pid == pid)
            .ok_or(Errno::ESRCH)?;
        match sig {
            Signal::SIGKILL | Signal::SIGTERM | Signal::SIGINT => {
                self.procs.remove(idx);
            }
            Signal::SIGSTOP => {
                self.procs[idx].state = ProcState::Stop;
            }
            Signal::SIGCONT => {
                self.procs[idx].state = ProcState::Run;
            }
        }
        Ok(())
    }

    pub fn set_state(&mut self, pid: u32, state: ProcState) -> bool {
        if let Some(p) = self.procs.iter_mut().find(|p| p.pid == pid) {
            p.state = state;
            true
        } else {
            false
        }
    }

    pub fn kill_by_command(&mut self, cmd: &str) {
        self.procs.retain(|p| p.pid <= 1 || !p.command.contains(cmd));
    }

    pub fn tick_all(&mut self) {
        for p in &mut self.procs {
            if p.state == ProcState::Run {
                p.cpu_ticks = p.cpu_ticks.wrapping_add(1);
            }
        }
    }

    pub fn list(&self) -> &[Process] {
        &self.procs
    }

    pub fn count(&self) -> u32 {
        self.procs.len() as u32
    }

    pub fn total_mem_kb(&self) -> u32 {
        self.procs.iter().map(|p| p.mem_kb).sum()
    }
}

impl Default for ProcessTable {
    fn default() -> Self {
        Self::new()
    }
}
