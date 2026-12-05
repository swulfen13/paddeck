//! Systemmonitor wie im Task-Manager: CPU, RAM, Laufzeit und Prozesse
//! (gruppiert nach Programm), dazu "Prozess beenden".

use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde::Serialize;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::system::friendly_name;

const EVERY: Duration = Duration::from_secs(2);
const MB: u64 = 1024 * 1024;

/// Diese Prozesse lassen sich vom iPad aus nicht beenden – sonst stürzt Windows ab oder
/// die Taskleiste verschwindet.
const PROTECTED: &[&str] = &[
    "system",
    "system idle process",
    "idle",
    "registry",
    "secure system",
    "memory compression",
    "smss",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "lsaiso",
    "svchost",
    "dwm",
    "fontdrvhost",
    "explorer",
    "sihost",
    "ctfmon",
    "conhost",
    "audiodg",
    "spoolsv",
    "msmpeng",
    "searchindexer",
    "startmenuexperiencehost",
    "shellexperiencehost",
    "runtimebroker",
    "paddeck-companion",
];

#[derive(Debug)]
pub enum StatsCmd {
    Kill { target: String },
}

#[derive(Debug, Serialize)]
pub struct ProcGroup {
    pub id: String,
    pub name: String,
    /// Anteil an der ganzen CPU in Prozent (0–100)
    pub cpu: f32,
    /// Arbeitsspeicher in MB
    pub memory: u64,
    /// Anzahl Prozesse dieses Programms
    pub count: u32,
    /// false = geschützt, kein Beenden-Knopf
    pub killable: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub cpu: f32,
    pub cores: usize,
    pub mem_used: u64,
    pub mem_total: u64,
    pub uptime: u64,
    pub processes: Vec<ProcGroup>,
}

fn proc_id(name: &std::ffi::OsStr) -> String {
    let lower = name.to_string_lossy().to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

fn is_protected(id: &str) -> bool {
    PROTECTED.contains(&id)
}

pub fn spawn<F>(publish: F) -> mpsc::Sender<StatsCmd>
where
    F: Fn(&'static str, String) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<StatsCmd>();
    std::thread::Builder::new()
        .name("paddeck-stats".into())
        .spawn(move || {
            let Ok(mut sys) = System::new() else {
                println!("Systemmonitor konnte nicht starten");
                return;
            };
            let me = sysinfo::get_current_pid().ok();
            loop {
                match rx.recv_timeout(EVERY) {
                    Ok(StatsCmd::Kill { target }) => kill(&sys, &target, me),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let stats = collect(&mut sys);
                if let Ok(json) = serde_json::to_string(&stats) {
                    publish("stats", json);
                }
            }
        })
        .expect("Stats-Thread konnte nicht starten");
    tx
}

fn collect(sys: &mut System) -> Stats {
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let cores = sys.cpus().len().max(1);

    let mut groups: HashMap<String, ProcGroup> = HashMap::new();
    for p in sys.processes().values() {
        let id = proc_id(p.name());
        if id.is_empty() {
            continue;
        }
        let g = groups.entry(id.clone()).or_insert_with(|| ProcGroup {
            name: friendly_name(&id),
            killable: !is_protected(&id),
            id,
            cpu: 0.0,
            memory: 0,
            count: 0,
        });
        g.cpu += p.cpu_usage() / cores as f32;
        g.memory += p.memory();
        g.count += 1;
    }
    let mut processes: Vec<ProcGroup> = groups
        .into_values()
        .map(|mut g| {
            g.cpu = (g.cpu * 10.0).round() / 10.0;
            g.memory /= MB;
            g
        })
        .filter(|g| g.id != "system idle process" && g.id != "idle")
        .collect();
    processes.sort_by_key(|g| std::cmp::Reverse(g.memory));

    Stats {
        kind: "stats",
        cpu: (sys.global_cpu_usage() * 10.0).round() / 10.0,
        cores,
        mem_used: sys.used_memory() / MB,
        mem_total: sys.total_memory() / MB,
        uptime: System::uptime().unwrap_or(0),
        processes,
    }
}

fn kill(sys: &System, target: &str, me: Option<sysinfo::Pid>) {
    if is_protected(target) {
        println!("Beenden abgelehnt (geschützt): {target}");
        return;
    }
    let mut killed = 0;
    for p in sys.processes().values() {
        if Some(p.pid()) != me && proc_id(p.name()) == target && p.kill() {
            killed += 1;
        }
    }
    println!("Beendet: {target} ({killed} Prozesse)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_protection() {
        assert_eq!(proc_id(std::ffi::OsStr::new("Spotify.exe")), "spotify");
        assert!(is_protected("explorer"));
        assert!(is_protected("svchost"));
        assert!(!is_protected("chrome"));
    }
}
