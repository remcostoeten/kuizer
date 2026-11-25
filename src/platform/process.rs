use std::collections::HashSet;

#[cfg(target_os = "linux")]
const LINUX_COMM_MAX: usize = 15;

/// @name running_programs
/// @description Returns the set of executable names currently running on this machine, or whatever
/// could be read without failing a scan.
///
/// @example
/// let running = kuizer::platform::running_programs();
pub fn running_programs() -> HashSet<String> {
    #[cfg(target_os = "linux")]
    {
        linux_running()
    }
    #[cfg(target_os = "macos")]
    {
        macos_running()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        HashSet::new()
    }
}

/// @name is_running
/// @description Returns whether `name` appears in `running`, accounting for Linux's 15-byte
/// `/proc/<pid>/comm` truncation.
///
/// @example
/// let running = std::collections::HashSet::from(["firefox".to_owned()]);
/// assert!(kuizer::platform::is_running(&running, "firefox"));
pub fn is_running(running: &HashSet<String>, name: &str) -> bool {
    if running.contains(name) {
        return true;
    }
    #[cfg(target_os = "linux")]
    if name.len() > LINUX_COMM_MAX {
        return running.contains(truncate_utf8(name, LINUX_COMM_MAX));
    }
    false
}

#[cfg(target_os = "linux")]
fn truncate_utf8(text: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(target_os = "linux")]
fn linux_running() -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return names;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(text) = name.to_str() else {
            continue;
        };
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
            let trimmed = comm.trim();
            if !trimmed.is_empty() {
                names.insert(trimmed.to_owned());
            }
        }
    }
    names
}

#[cfg(target_os = "macos")]
fn macos_running() -> HashSet<String> {
    use std::process::Command;
    use std::time::Duration;

    let mut names = HashSet::new();
    let mut command = Command::new("/bin/ps");
    command.args(["-Ac", "-o", "comm="]);
    let Ok(output) = crate::process::run(&mut command, Duration::from_secs(2)) else {
        return names;
    };
    if !output.status.success() {
        return names;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        let trimmed = line.trim();
        let component = trimmed.rsplit('/').next().unwrap_or(trimmed).trim();
        if !component.is_empty() {
            names.insert(component.to_owned());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn running_programs_contains_current_process() {
        let self_comm = std::fs::read_to_string("/proc/self/comm").expect("read /proc/self/comm");
        let self_name = self_comm.trim();
        let running = running_programs();
        assert!(
            running.contains(self_name),
            "expected `{self_name}` in running programs"
        );
        assert!(is_running(&running, self_name));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_truncation_matches_fifteen_byte_comm() {
        let running = HashSet::from(["teams-for-linux".to_owned(), "very-long-proce".to_owned()]);
        assert!(is_running(&running, "teams-for-linux"));
        assert!(is_running(&running, "very-long-process-name"));
        assert!(!is_running(&running, "other-app"));
    }
}
