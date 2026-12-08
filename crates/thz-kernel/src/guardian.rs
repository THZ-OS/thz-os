//! `CpuGuardian`: Kernel-level frame latency monitor, overload detector, and emergency brake.

use alloc::vec::Vec;

use crate::proc::{ProcState, ProcessTable};

#[derive(Clone, Debug)]
pub struct CpuGuardian {
    pub enabled: bool,
    pub brake_active: bool,
    pub frame_budget_ms: f64,
    pub last_delta_ms: f64,
    pub peak_delta_ms: f64,
    pub overload_events: u64,
    pub frozen_pids: Vec<u32>,
}

impl CpuGuardian {
    pub fn new() -> Self {
        Self {
            enabled: true,
            brake_active: false,
            frame_budget_ms: 33.3,
            last_delta_ms: 0.0,
            peak_delta_ms: 0.0,
            overload_events: 0,
            frozen_pids: Vec::new(),
        }
    }

    pub fn on_tick(&mut self, prev_ms: f64, now_ms: f64, used_kb: u32, total_kb: u32) {
        if !self.enabled {
            return;
        }
        let delta = if now_ms > prev_ms { now_ms - prev_ms } else { 0.0 };
        self.last_delta_ms = delta;
        if delta > self.peak_delta_ms && delta < 5000.0 {
            self.peak_delta_ms = delta;
        }
        let mem_high = total_kb > 0 && ((used_kb as u64) * 100 / (total_kb as u64)) >= 90;
        if (delta > self.frame_budget_ms * 2.0 && delta < 5000.0) || mem_high {
            self.overload_events = self.overload_events.saturating_add(1);
        }
    }

    /// Engage the emergency CPU brake: suspend (`ProcState::Stop`) non-critical userland processes.
    pub fn engage_brake(&mut self, procs: &mut ProcessTable) -> usize {
        self.brake_active = true;
        let mut count = 0usize;
        let pids: Vec<u32> = procs
            .list()
            .iter()
            .filter(|p| {
                p.pid > 2
                    && p.state == ProcState::Run
                    && !p.command.contains("thz-wayland")
                    && !p.command.contains("cpuguardian")
                    && !p.command.contains("getty")
            })
            .map(|p| p.pid)
            .collect();
        for pid in pids {
            if procs.set_state(pid, ProcState::Stop) {
                if !self.frozen_pids.contains(&pid) {
                    self.frozen_pids.push(pid);
                }
                count += 1;
            }
        }
        count
    }

    /// Release the emergency CPU brake and resume previously suspended processes.
    pub fn release_brake(&mut self, procs: &mut ProcessTable) -> usize {
        let mut resumed = 0usize;
        for pid in self.frozen_pids.drain(..) {
            if procs.set_state(pid, ProcState::Run) {
                resumed += 1;
            }
        }
        self.brake_active = false;
        resumed
    }

    /// Step budget for `thz-lang` VM execution (throttled when emergency brake is active).
    pub fn lang_step_budget(&self) -> u64 {
        if self.brake_active {
            50_000
        } else {
            250_000
        }
    }
}
