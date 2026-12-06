#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
const TICK: Duration = Duration::from_millis(500);
#[cfg(target_os = "linux")]
const SETTLE: Duration = Duration::from_millis(50);
#[cfg(target_os = "linux")]
const SETTLE_TRIES: usize = 40;
#[cfg(target_os = "linux")]
const SLACK: u64 = 16 << 20;

/// @name limit_cache
/// @description Keeps the kernel cache a scan builds up (file names, inodes, file data) within
/// `budget` bytes on top of the memory kuizer itself uses, so walking a large tree does not push
/// the rest of the system out of memory. On Linux it moves the process into its own systemd scope
/// when it shares one, then keeps that scope's `memory.high` at the process's own memory plus the
/// budget. It works in a background thread, does nothing when `budget` is 0, when not running
/// under a systemd user session, or on other platforms.
///
/// @example
/// platform::limit_cache(config.scan.cache_limit.0);
pub fn limit_cache(budget: u64) {
    #[cfg(target_os = "linux")]
    if budget > 0 && !is_root() {
        let _ = std::thread::Builder::new()
            .name("kuizer-memory".to_owned())
            .spawn(move || govern(budget));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = budget;
}

#[cfg(target_os = "linux")]
fn is_root() -> bool {
    std::fs::metadata("/proc/self")
        .map(|meta| std::os::unix::fs::MetadataExt::uid(&meta) == 0)
        .unwrap_or(true)
}

#[cfg(target_os = "linux")]
fn govern(budget: u64) {
    let Some(group) = own_group() else {
        return;
    };
    let high = group.join("memory.high");
    let mut written = None;
    loop {
        let Some(used) = anon(&group) else {
            return;
        };
        let target = used.saturating_add(budget);
        if written.is_none_or(|last: u64| last.abs_diff(target) > SLACK) {
            if std::fs::write(&high, target.to_string()).is_err() {
                return;
            }
            written = Some(target);
        }
        std::thread::sleep(TICK);
    }
}

#[cfg(target_os = "linux")]
fn own_group() -> Option<PathBuf> {
    let current = group()?;
    if alone_in(&current) {
        return Some(current);
    }
    let pid = std::process::id();
    let moved = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.freedesktop.systemd1",
            "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager",
            "StartTransientUnit",
            "ssa(sv)a(sa(sv))",
            &format!("kuizer-{pid}.scope"),
            "fail",
            "2",
            "PIDs",
            "au",
            "1",
            &pid.to_string(),
            "Description",
            "s",
            "kuizer",
            "0",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !moved {
        return None;
    }
    (0..SETTLE_TRIES).find_map(|_| {
        std::thread::sleep(SETTLE);
        group().filter(|group| *group != current && alone_in(group))
    })
}

#[cfg(target_os = "linux")]
fn group() -> Option<PathBuf> {
    let text = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let relative = text.lines().find_map(|line| line.strip_prefix("0::"))?;
    let path = Path::new("/sys/fs/cgroup").join(relative.trim_start_matches('/'));
    path.join("memory.high").is_file().then_some(path)
}

#[cfg(target_os = "linux")]
fn alone_in(group: &Path) -> bool {
    let pid = std::process::id().to_string();
    std::fs::read_to_string(group.join("cgroup.procs"))
        .is_ok_and(|procs| procs.lines().all(|line| line.trim() == pid))
}

#[cfg(target_os = "linux")]
fn anon(group: &Path) -> Option<u64> {
    let stat = std::fs::read_to_string(group.join("memory.stat")).ok()?;
    stat.lines()
        .find_map(|line| line.strip_prefix("anon "))
        .and_then(|value| value.trim().parse().ok())
}
