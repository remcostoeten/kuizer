use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::{Config, ConfigWarning, DeleteMode};
use crate::history::{self, History};
use crate::platform::{self, MountTable};
use crate::scan::{self, Issue, IssueKind};
use crate::trashcan;
use crate::usage::WalkDiagnostics;

const WARN_DISK_PERCENT: f32 = 80.0;
const CRITICAL_DISK_PERCENT: f32 = 92.0;
const COMPOSE_FILES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yml",
    "docker-compose.yaml",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Health {
    Ok,
    Warning,
    Critical,
}

impl Health {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warning => "Warning",
            Self::Critical => "Critical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StorageKind {
    Ssd,
    Hdd,
}

impl StorageKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ssd => "SSD / NVMe",
            Self::Hdd => "HDD (rotational)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskDiagnostic {
    pub mount_point: PathBuf,
    pub fs_type: String,
    pub total: u64,
    pub available: u64,
    pub used: u64,
    pub used_percent: f32,
    pub storage_kind: StorageKind,
    pub health: Health,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDiagnostic {
    pub config_path: Option<PathBuf>,
    pub developer_enabled: bool,
    pub delete_mode: DeleteMode,
    pub confirm: bool,
    pub protected_paths: usize,
    pub missing_protected: Vec<PathBuf>,
    pub exclude_patterns: usize,
    pub warning_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolCategory {
    Trash,
    Privilege,
    System,
    Developer,
}

impl ToolCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trash => "Trash",
            Self::Privilege => "Privilege",
            Self::System => "System",
            Self::Developer => "Developer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolStatus {
    pub name: String,
    pub category: ToolCategory,
    pub available: bool,
    pub path: Option<PathBuf>,
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueBreakdown {
    pub permission_denied: usize,
    pub skipped_mount: usize,
    pub not_found: usize,
    pub io: usize,
    pub trash_issues: usize,
    pub docker_issues: usize,
    pub system_issues: usize,
}

impl IssueBreakdown {
    pub fn from_issues(
        issues: &[Issue],
        trash_issues: &[Issue],
        docker_issues: &[String],
        system_issues: &[String],
    ) -> Self {
        let mut out = Self {
            trash_issues: trash_issues.len(),
            docker_issues: docker_issues.len(),
            system_issues: system_issues.len(),
            ..Self::default()
        };
        for issue in issues.iter().chain(trash_issues.iter()) {
            match issue.kind {
                IssueKind::PermissionDenied => out.permission_denied += 1,
                IssueKind::SkippedMount => out.skipped_mount += 1,
                IssueKind::Vanished => out.not_found += 1,
                IssueKind::Io | IssueKind::InvalidRoot | IssueKind::Protected => out.io += 1,
            }
        }
        out
    }

    pub const fn total(&self) -> usize {
        self.permission_denied
            + self.skipped_mount
            + self.not_found
            + self.io
            + self.docker_issues
            + self.system_issues
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticCheck {
    pub name: String,
    pub status: Health,
    pub summary: String,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticsReport {
    pub os: String,
    pub arch: String,
    pub cpu_threads: usize,
    pub scan_threads: usize,
    pub disks: Vec<DiskDiagnostic>,
    pub config: ConfigDiagnostic,
    pub tools: Vec<ToolStatus>,
    pub walk: Option<WalkDiagnostics>,
    pub issues: IssueBreakdown,
    pub checks: Vec<DiagnosticCheck>,
}

impl DiagnosticsReport {
    pub fn overall_health(&self) -> Health {
        self.checks
            .iter()
            .map(|check| check.status)
            .max()
            .unwrap_or(Health::Ok)
    }
}

/// @name collect
/// @description Gathers fast, read-only system, disk, configuration, tool availability and
/// optional walk telemetry diagnostics without spawning any external commands.
///
/// @example
/// let report = diagnostics::collect(&config, loaded.source.as_deref(), &loaded.warnings, &roots, None, IssueBreakdown::default());
pub fn collect(
    config: &Config,
    config_path: Option<&Path>,
    warnings: &[ConfigWarning],
    roots: &[PathBuf],
    walk: Option<WalkDiagnostics>,
    issues: IssueBreakdown,
) -> DiagnosticsReport {
    let mounts = MountTable::load();
    let cpu_threads = std::thread::available_parallelism().map_or(1, usize::from);
    let probe_roots: Vec<PathBuf> = if roots.is_empty() {
        platform::home_dir().into_iter().collect()
    } else {
        roots.to_vec()
    };
    let scan_threads = scan::scan_threads(config, &probe_roots);

    let disks = collect_disks(&probe_roots, &mounts);
    let config_diag = collect_config(config, config_path, warnings);
    let tools = collect_tools(config);
    let checks = build_checks(&disks, &config_diag, &tools, walk.as_ref(), &issues);

    DiagnosticsReport {
        os: env::consts::OS.to_owned(),
        arch: env::consts::ARCH.to_owned(),
        cpu_threads,
        scan_threads,
        disks,
        config: config_diag,
        tools,
        walk,
        issues,
        checks,
    }
}

fn collect_disks(roots: &[PathBuf], mounts: &MountTable) -> Vec<DiskDiagnostic> {
    let mut seen = HashSet::new();
    let mut disks = Vec::new();
    for root in roots {
        let mount_point = mounts
            .mount_point(root)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| root.clone());
        if !seen.insert(mount_point.clone()) {
            continue;
        }
        let Some((available, total)) = platform::filesystem_space(root) else {
            continue;
        };
        let used = total.saturating_sub(available);
        let used_percent = if total == 0 {
            0.0
        } else {
            (used as f64 / total as f64 * 100.0) as f32
        };
        let health = if used_percent >= CRITICAL_DISK_PERCENT {
            Health::Critical
        } else if used_percent >= WARN_DISK_PERCENT {
            Health::Warning
        } else {
            Health::Ok
        };
        let storage_kind = if platform::rotational_at(root) {
            StorageKind::Hdd
        } else {
            StorageKind::Ssd
        };
        let fs_type = mounts
            .fs_type(root)
            .map(str::to_owned)
            .unwrap_or_else(|| "unknown".to_owned());
        disks.push(DiskDiagnostic {
            mount_point,
            fs_type,
            total,
            available,
            used,
            used_percent,
            storage_kind,
            health,
        });
    }
    disks
}

fn collect_config(
    config: &Config,
    config_path: Option<&Path>,
    warnings: &[ConfigWarning],
) -> ConfigDiagnostic {
    let missing_protected = config
        .delete
        .protected
        .iter()
        .filter(|path| !path.exists())
        .cloned()
        .collect();
    ConfigDiagnostic {
        config_path: config_path.map(Path::to_path_buf),
        developer_enabled: config.developer.enabled,
        delete_mode: config.delete.mode,
        confirm: config.delete.confirm,
        protected_paths: config.delete.protected.len(),
        missing_protected,
        exclude_patterns: config.scan.exclude.len() + config.scan.exclude_extensions.len(),
        warning_count: warnings.len(),
        warnings: warnings.iter().map(ToString::to_string).collect(),
    }
}

fn collect_tools(config: &Config) -> Vec<ToolStatus> {
    let path_dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|value| env::split_paths(&value).collect())
        .unwrap_or_default();
    let probe = |name: &str| find_in_path(&path_dirs, name);

    let mut tools = Vec::new();
    let trash_home = trashcan::home_trash().map(|(path, _)| path);
    tools.push(ToolStatus {
        name: "trash".to_owned(),
        category: ToolCategory::Trash,
        available: trash_home.is_some(),
        path: trash_home,
        note: "Used for safe reversible deletion of large files and trashed items".to_owned(),
    });

    for (name, note) in [
        (
            "pkexec",
            "Graphical privilege escalation for system cleanups",
        ),
        ("sudo", "Terminal privilege escalation for system cleanups"),
    ] {
        let found = probe(name);
        tools.push(ToolStatus {
            name: name.to_owned(),
            category: ToolCategory::Privilege,
            available: found.is_some(),
            path: found,
            note: note.to_owned(),
        });
    }

    for (name, note) in [
        ("journalctl", "Systemd journal vacuum"),
        ("pacman", "Arch package cache"),
        ("paccache", "Safe pacman cache trimmer"),
        ("apt-get", "Debian/Ubuntu package cache"),
        ("dnf", "Fedora/RHEL package cache"),
        ("flatpak", "Flatpak unused runtimes"),
        ("snap", "Snap disabled revisions"),
        ("brew", "Homebrew cache"),
    ] {
        let found = probe(name);
        if found.is_some() {
            tools.push(ToolStatus {
                name: name.to_owned(),
                category: ToolCategory::System,
                available: true,
                path: found,
                note: note.to_owned(),
            });
        }
    }

    if config.developer.enabled {
        for (name, note) in [
            ("git", "Git repository GC and merged branch cleanup"),
            (
                "docker",
                "Docker images, containers, volumes and build cache",
            ),
            (
                "podman",
                "Podman images, containers, volumes and build cache",
            ),
            ("rustup", "Rust toolchains"),
            ("go", "Go toolchain and module cache"),
        ] {
            let found = probe(name);
            tools.push(ToolStatus {
                name: name.to_owned(),
                category: ToolCategory::Developer,
                available: found.is_some(),
                path: found,
                note: note.to_owned(),
            });
        }
    }

    tools
}

fn find_in_path(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    for dir in dirs {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// @name root_owned_check
/// @description Reads the delete history and warns about items kuizer failed to delete that are
/// still there and owned by root, pointing at Docker Compose when such an item sits in a project
/// with a compose file. Returns `None` when there are none or the history cannot be read. It reads
/// the history file and stats each leftover, so call it off the UI thread.
///
/// @example
/// report.checks.extend(diagnostics::root_owned_check(config.delete.elevate));
pub fn root_owned_check(elevate: bool) -> Option<DiagnosticCheck> {
    let history = history::load(&history::default_path().ok()?).ok()?;
    leftover_check(&root_owned_leftovers(&history, owned_by_root), elevate)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Leftovers {
    count: usize,
    in_compose_projects: usize,
}

fn owned_by_root(path: &Path) -> bool {
    #[cfg(unix)]
    {
        std::fs::symlink_metadata(path)
            .is_ok_and(|meta| std::os::unix::fs::MetadataExt::uid(&meta) == 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

fn root_owned_leftovers(history: &History, is_root: impl Fn(&Path) -> bool) -> Leftovers {
    let paths: HashSet<&Path> = history
        .runs
        .iter()
        .flat_map(|run| &run.failed)
        .map(|failure| failure.path.as_path())
        .filter(|path| is_root(path))
        .collect();
    let in_compose_projects = paths
        .iter()
        .filter(|path| {
            path.ancestors()
                .skip(1)
                .any(|dir| COMPOSE_FILES.iter().any(|name| dir.join(name).is_file()))
        })
        .count();
    Leftovers {
        count: paths.len(),
        in_compose_projects,
    }
}

fn leftover_check(leftovers: &Leftovers, elevate: bool) -> Option<DiagnosticCheck> {
    if leftovers.count == 0 {
        return None;
    }
    let remove = if elevate {
        "kuizer asks for administrator rights when you delete them again"
    } else {
        "turn on delete.elevate (Settings, Deleting) to remove them with administrator rights"
    };
    let hint = if leftovers.in_compose_projects > 0 {
        format!(
            "{} of them are in a project folder with a Docker Compose file, so a container most likely wrote them as root. Set `user:` on that service to your own `id -u`:`id -g` so new files stay yours, and {remove}.",
            if leftovers.in_compose_projects == leftovers.count {
                "All".to_owned()
            } else {
                leftovers.in_compose_projects.to_string()
            }
        )
    } else {
        format!("A tool running as root created them; {remove}.")
    };
    Some(DiagnosticCheck {
        name: "Root-owned files".to_owned(),
        status: Health::Warning,
        summary: format!(
            "{} item(s) kuizer could not delete are owned by root",
            leftovers.count
        ),
        hint: Some(hint),
    })
}

fn build_checks(
    disks: &[DiskDiagnostic],
    config: &ConfigDiagnostic,
    tools: &[ToolStatus],
    walk: Option<&WalkDiagnostics>,
    issues: &IssueBreakdown,
) -> Vec<DiagnosticCheck> {
    let mut checks = Vec::new();

    if disks.is_empty() {
        checks.push(DiagnosticCheck {
            name: "Disk space".to_owned(),
            status: Health::Warning,
            summary: "Could not read filesystem capacity for target folders".to_owned(),
            hint: Some("Verify that the scan folders exist and are mounted.".to_owned()),
        });
    } else {
        for disk in disks {
            let summary = format!(
                "{} ({}, {}): {:.1}% used",
                platform::display_path(&disk.mount_point),
                disk.fs_type,
                disk.storage_kind.label(),
                disk.used_percent
            );
            let hint = match disk.health {
                Health::Ok => None,
                Health::Warning => Some(
                    "Disk usage is above 80%. Clean large files, caches, or trash to preserve headroom."
                        .to_owned(),
                ),
                Health::Critical => Some(
                    "Disk usage is critically high (>= 92%). Free space immediately to avoid app crashes or failed updates."
                        .to_owned(),
                ),
            };
            checks.push(DiagnosticCheck {
                name: "Disk health".to_owned(),
                status: disk.health,
                summary,
                hint,
            });
        }
    }

    if config.warning_count == 0 {
        checks.push(DiagnosticCheck {
            name: "Configuration".to_owned(),
            status: Health::Ok,
            summary: match &config.config_path {
                Some(path) => format!(
                    "Loaded {} (developer mode: {})",
                    platform::display_path(path),
                    if config.developer_enabled {
                        "on"
                    } else {
                        "off"
                    }
                ),
                None => format!(
                    "Using defaults (developer mode: {})",
                    if config.developer_enabled {
                        "on"
                    } else {
                        "off"
                    }
                ),
            },
            hint: None,
        });
    } else {
        checks.push(DiagnosticCheck {
            name: "Configuration".to_owned(),
            status: Health::Warning,
            summary: format!("{} configuration warning(s)", config.warning_count),
            hint: Some(
                "Run `kuizer config check` or `kuizer config fix` to repair invalid keys."
                    .to_owned(),
            ),
        });
    }

    if !config.missing_protected.is_empty() {
        checks.push(DiagnosticCheck {
            name: "Protected paths".to_owned(),
            status: Health::Warning,
            summary: format!(
                "{} configured delete.protected path(s) do not exist",
                config.missing_protected.len()
            ),
            hint: Some(
                "Update [delete].protected in config.toml if those folders moved.".to_owned(),
            ),
        });
    }

    let trash_ok = tools
        .iter()
        .find(|tool| tool.category == ToolCategory::Trash)
        .is_some_and(|tool| tool.available);
    checks.push(DiagnosticCheck {
        name: "Trash safety".to_owned(),
        status: if trash_ok { Health::Ok } else { Health::Warning },
        summary: if trash_ok {
            format!(
                "Trash directory available (default delete mode: {})",
                config.delete_mode.label()
            )
        } else {
            "Home trash directory could not be resolved".to_owned()
        },
        hint: (!trash_ok).then(|| {
            "Ensure XDG_DATA_HOME or ~/.local/share/Trash is writable so large files can be moved safely."
                .to_owned()
        }),
    });

    if let Some(walk) = walk {
        let status = if walk.permission_denied > 0 || walk.io_errors > 0 {
            Health::Warning
        } else {
            Health::Ok
        };
        let summary = format!(
            "Walked {} dirs & {} files in {:.2}s ({} dirs/s, {} threads, {} hardlinks deduped)",
            walk.dirs_visited,
            walk.files_visited,
            walk.elapsed.as_secs_f64(),
            walk.dirs_per_sec(),
            walk.threads,
            walk.hardlinks_deduped
        );
        let hint = (walk.permission_denied > 0).then(|| {
            format!(
                "{} folder(s) were skipped due to permissions. Some system or root-owned folders require elevated privileges to inspect.",
                walk.permission_denied
            )
        });
        checks.push(DiagnosticCheck {
            name: "Scan performance".to_owned(),
            status,
            summary,
            hint,
        });
    }

    if issues.total() > 0 {
        checks.push(DiagnosticCheck {
            name: "Scan issues".to_owned(),
            status: Health::Warning,
            summary: format!(
                "{} issue(s): {} permission denied, {} skipped mounts, {} I/O, {} tool",
                issues.total(),
                issues.permission_denied,
                issues.skipped_mount,
                issues.io + issues.not_found,
                issues.docker_issues + issues.system_issues
            ),
            hint: Some(
                "Review the issues list to verify whether any large directories were unreadable."
                    .to_owned(),
            ),
        });
    }

    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_owned_leftovers_count_each_path_once_and_spot_compose_projects() {
        let tmp = tempfile::tempdir().unwrap();
        let docker = tmp.path().join("site");
        let plain = tmp.path().join("tool");
        std::fs::create_dir_all(docker.join("var/cache")).unwrap();
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(docker.join("compose.yaml"), "services: {}").unwrap();
        let failure = |path: PathBuf| history::Failure {
            failed_at: String::new(),
            path,
            rule: "cache".to_owned(),
            mode: crate::delete::Mode::Permanent,
            bytes: 0,
            reason: "Permission denied".to_owned(),
        };
        let mut run = history::Run::new(String::new(), &[], Vec::new());
        run.failed = vec![
            failure(docker.join("var/cache")),
            failure(docker.join("var/cache")),
            failure(plain.join("out")),
            failure(plain.join("mine")),
        ];
        let history = History {
            runs: vec![run],
            ..History::default()
        };

        let leftovers = root_owned_leftovers(&history, |path| !path.ends_with("mine"));

        assert_eq!(
            leftovers,
            Leftovers {
                count: 2,
                in_compose_projects: 1
            }
        );
        let check = leftover_check(&leftovers, false).unwrap();
        assert!(check.hint.unwrap().contains("`user:`"));
        assert!(leftover_check(&Leftovers::default(), false).is_none());
    }

    #[test]
    fn collects_diagnostics_for_tempdir_in_general_and_developer_modes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();

        let general = collect(
            &Config::default(),
            None,
            &[],
            std::slice::from_ref(&root),
            None,
            IssueBreakdown::default(),
        );
        assert!(!general.config.developer_enabled);
        assert!(!general.disks.is_empty());
        assert!(
            general
                .tools
                .iter()
                .all(|tool| tool.category != ToolCategory::Developer),
            "general mode omits developer tool checks"
        );

        let mut dev_config = Config::default();
        dev_config.developer.enabled = true;
        let dev = collect(
            &dev_config,
            None,
            &[],
            &[root],
            Some(WalkDiagnostics {
                elapsed: std::time::Duration::from_millis(50),
                threads: 4,
                dirs_visited: 500,
                files_visited: 4000,
                hardlinks_deduped: 12,
                ..WalkDiagnostics::default()
            }),
            IssueBreakdown::default(),
        );
        assert!(dev.config.developer_enabled);
        assert!(
            dev.tools
                .iter()
                .any(|tool| tool.category == ToolCategory::Developer)
        );
        assert!(
            dev.checks
                .iter()
                .any(|check| check.name == "Scan performance")
        );
    }

    #[test]
    fn flags_missing_protected_paths_and_issues() {
        let tmp = tempfile::tempdir().unwrap();
        let mut config = Config::default();
        config.delete.protected = vec![tmp.path().join("does-not-exist")];
        let breakdown = IssueBreakdown {
            permission_denied: 3,
            skipped_mount: 1,
            ..IssueBreakdown::default()
        };
        let report = collect(
            &config,
            None,
            &[],
            &[tmp.path().to_path_buf()],
            None,
            breakdown,
        );
        assert_eq!(report.config.missing_protected.len(), 1);
        assert!(report.checks.iter().any(|c| c.name == "Protected paths"));
        assert!(report.checks.iter().any(|c| c.name == "Scan issues"));
        assert!(report.overall_health() >= Health::Warning);
    }
}
