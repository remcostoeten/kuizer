use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::list::{find_program, is_executable};
use super::{Escalate, Item, Manager, SystemConfig, Tools, list};
use crate::delete::{DeleteError, Guard, Mode};
use crate::process;
use crate::scan::Candidate;

const SYSTEM_DIRS: [&str; 4] = ["/usr/bin", "/usr/sbin", "/bin", "/sbin"];
const CLEAN_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub escalate: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    pub terminal: bool,
    pub graphical: bool,
    pub sudo: Option<PathBuf>,
    pub pkexec: Option<PathBuf>,
}

impl Session {
    /// @name Session::current
    /// @description Reads whether stdin and stderr are a terminal, whether a Wayland or X11
    /// display is set, and where `sudo` and `pkexec` live in the fixed system folders.
    ///
    /// @example
    /// let session = Session::current();
    pub fn current() -> Self {
        let display = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
        Self {
            terminal: io::stdin().is_terminal() && io::stderr().is_terminal(),
            graphical: display("WAYLAND_DISPLAY") || display("DISPLAY"),
            sudo: system_program("sudo"),
            pkexec: system_program("pkexec"),
        }
    }

    /// @name Session::graphical_only
    /// @description The session a graphical frontend uses: it has no terminal to type a
    /// password in, so `pkexec` is the only way it asks for administrator rights.
    ///
    /// @example
    /// let session = Session::graphical_only();
    pub fn graphical_only() -> Self {
        Self {
            terminal: false,
            sudo: None,
            ..Self::current()
        }
    }
}

/// @name plan
/// @description Builds the fixed cleanup command for a listed system item. Programs that need
/// administrator rights come only from `/usr/bin`, `/usr/sbin`, `/bin` and `/sbin`, never from
/// `$PATH`; `brew` and `flatpak` run as the user from `tools.path`.
///
/// @example
/// let plan = system::plan(&item, &config.system, &Tools::for_user())?;
pub fn plan(item: &Item, config: &SystemConfig, tools: &Tools) -> Result<Plan, DeleteError> {
    let system: Vec<PathBuf> = SYSTEM_DIRS.iter().map(PathBuf::from).collect();
    let root = rustix::process::geteuid().is_root();
    build(item, config, tools, &system, root)
}

fn build(
    item: &Item,
    config: &SystemConfig,
    tools: &Tools,
    system: &[PathBuf],
    root: bool,
) -> Result<Plan, DeleteError> {
    let missing = |name: &str| DeleteError::Tool(format!("{name} is not installed"));
    let in_system = |name: &str| find_in(system, name).ok_or_else(|| missing(name));
    let in_path = |name: &str| find_program(tools, name).ok_or_else(|| missing(name));
    let (program, args): (PathBuf, Vec<String>) = match item.manager {
        Manager::Pacman => match find_in(system, "paccache") {
            Some(paccache) => (paccache, vec![format!("-rk{}", config.pacman_keep)]),
            None => (in_system("pacman")?, strings(&["-Sc", "--noconfirm"])),
        },
        Manager::Apt => (in_system("apt-get")?, strings(&["clean"])),
        Manager::Dnf => (in_system("dnf")?, strings(&["clean", "packages"])),
        Manager::Zypper => (
            in_system("zypper")?,
            strings(&["--non-interactive", "clean", "--all"]),
        ),
        Manager::Flatpak => (
            in_path("flatpak")?,
            strings(&["uninstall", "--unused", "--noninteractive"]),
        ),
        Manager::Snap => {
            let (name, revision) = snap_revision(&item.id)
                .ok_or_else(|| DeleteError::Tool(format!("{} is not a snap revision", item.id)))?;
            (
                in_system("snap")?,
                vec![
                    "remove".to_owned(),
                    name.to_owned(),
                    format!("--revision={revision}"),
                ],
            )
        }
        Manager::Homebrew => {
            if root {
                return Err(DeleteError::Tool(
                    "Homebrew must not run as root; run kuizer as your own user".to_owned(),
                ));
            }
            (in_path("brew")?, strings(&["cleanup"]))
        }
        Manager::Journal => (
            in_system("journalctl")?,
            vec![format!("--vacuum-size={}", config.journal_keep.0)],
        ),
    };
    Ok(Plan {
        program,
        args,
        escalate: item.needs_root && !root,
    })
}

/// @name command_line
/// @description Wraps a plan in the escalation `escalate` and the session allow: `sudo --` in a
/// terminal, `pkexec` in a graphical session, or a refusal that names the command to run by
/// hand.
///
/// @example
/// let argv = system::command_line(&plan, config.system.escalate, &Session::current())?;
pub fn command_line(
    plan: &Plan,
    escalate: Escalate,
    env: &Session,
) -> Result<Vec<String>, DeleteError> {
    let plain: Vec<String> = std::iter::once(plan.program.display().to_string())
        .chain(plan.args.iter().cloned())
        .collect();
    if !plan.escalate {
        return Ok(plain);
    }
    let sudo = || env.sudo.as_ref().map(|sudo| (sudo, true));
    let pkexec = || env.pkexec.as_ref().map(|pkexec| (pkexec, false));
    let wrapper = match escalate {
        Escalate::Auto if env.terminal && env.sudo.is_some() => sudo(),
        Escalate::Auto if env.graphical => pkexec(),
        Escalate::Auto | Escalate::None => None,
        Escalate::Sudo => sudo(),
        Escalate::Pkexec => pkexec(),
    };
    let Some((wrapper, is_sudo)) = wrapper else {
        return Err(DeleteError::Tool(format!(
            "needs administrator rights; run: sudo {}",
            plain.join(" ")
        )));
    };
    let mut argv = vec![wrapper.display().to_string()];
    if is_sudo {
        argv.push("--".to_owned());
    }
    argv.extend(plain);
    Ok(argv)
}

/// @name preview_command
/// @description Returns the exact command line cleaning `item` would run in `env`, for a dry
/// run or a frontend to show before anything runs.
///
/// @example
/// let line = system::preview_command(&item, &config.system, &tools, &Session::current())?;
pub fn preview_command(
    item: &Item,
    config: &SystemConfig,
    tools: &Tools,
    env: &Session,
) -> Result<String, DeleteError> {
    let plan = plan(item, config, tools)?;
    Ok(command_line(&plan, config.escalate, env)?.join(" "))
}

/// @name remove
/// @description Cleans one listed system item through its tool's own command, using the
/// user's tools and the current session for escalation.
///
/// @example
/// system::remove(&guard, &candidate, Mode::Permanent, &config.system)?;
pub fn remove(
    _guard: &Guard,
    candidate: &Candidate,
    mode: Mode,
    config: &SystemConfig,
) -> Result<(), DeleteError> {
    remove_with(
        candidate,
        mode,
        config,
        &Tools::for_user(),
        &Session::current(),
    )
}

/// @name remove_with
/// @description Lists the candidate's manager again and refuses when the item is gone, then
/// runs its cleanup command unless this is a dry run. `sudo` shares the terminal so it can ask
/// for a password; everything else runs detached with a 600 second limit.
///
/// @example
/// system::remove_with(&candidate, Mode::Permanent, &config.system, &tools, &session)?;
pub fn remove_with(
    candidate: &Candidate,
    mode: Mode,
    config: &SystemConfig,
    tools: &Tools,
    env: &Session,
) -> Result<(), DeleteError> {
    let shown = candidate.path.display();
    let (manager, id) = parse_path(&candidate.path)
        .ok_or_else(|| DeleteError::Tool(format!("{shown} is not a system item")))?;
    if !config.managers.contains(&manager) {
        return Err(DeleteError::Tool(format!(
            "{} is not enabled in system.managers",
            manager.name()
        )));
    }
    let only = SystemConfig {
        managers: vec![manager],
        ..config.clone()
    };
    let item = list(&only, tools)
        .items
        .into_iter()
        .find(|item| item.manager == manager && item.id == id)
        .ok_or_else(|| DeleteError::Tool(format!("{shown} is no longer listed, not cleaned")))?;
    if mode == Mode::DryRun {
        return Ok(());
    }
    let plan = plan(&item, config, tools)?;
    let argv = command_line(&plan, config.escalate, env)?;
    let attached = env
        .sudo
        .as_ref()
        .is_some_and(|sudo| argv.first().map(Path::new) == Some(sudo.as_path()));
    if attached {
        execute_attached(&argv)
    } else {
        execute(&argv)
    }
}

fn execute_attached(argv: &[String]) -> Result<(), DeleteError> {
    let status = process::run_attached(argv, CLEAN_TIMEOUT).map_err(failure)?;
    if status.success() {
        Ok(())
    } else {
        Err(DeleteError::Tool(format!(
            "{} failed ({status})",
            argv.join(" ")
        )))
    }
}

fn execute(argv: &[String]) -> Result<(), DeleteError> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| DeleteError::Tool("empty command line".to_owned()))?;
    let output = process::run(Command::new(program).args(args), CLEAN_TIMEOUT).map_err(failure)?;
    if output.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{} failed ({})", argv.join(" "), output.status));
    Err(DeleteError::Tool(message))
}

fn failure(error: io::Error) -> DeleteError {
    match error.kind() {
        io::ErrorKind::TimedOut => DeleteError::Tool("cleanup did not finish in time".to_owned()),
        _ => DeleteError::Tool(error.to_string()),
    }
}

fn parse_path(path: &Path) -> Option<(Manager, &str)> {
    let rest = path.to_str()?.strip_prefix("system:")?;
    let (manager, id) = rest.split_once('/')?;
    Some((Manager::from_name(manager)?, id))
}

fn snap_revision(id: &str) -> Option<(&str, &str)> {
    let (name, revision) = id.rsplit_once('@')?;
    let name_ok = !name.is_empty()
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    let revision_ok = !revision.is_empty() && revision.bytes().all(|byte| byte.is_ascii_digit());
    (name_ok && revision_ok).then_some((name, revision))
}

fn system_program(name: &str) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = SYSTEM_DIRS.iter().map(PathBuf::from).collect();
    find_in(&dirs, name)
}

fn find_in(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable(candidate))
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|&arg| arg.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::detect::Safety;
    use crate::system::entries;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    fn tools_in(dir: &Path) -> Tools {
        Tools {
            path: vec![dir.to_path_buf()],
            pacman_conf: dir.join("pacman.conf"),
            snaps_dir: dir.join("snaps"),
            apt_cache_dir: dir.join("apt"),
            dnf_cache_dirs: vec![dir.join("dnf")],
            zypper_cache_dir: dir.join("zypp"),
        }
    }

    fn item(manager: Manager, id: &str, needs_root: bool) -> Item {
        Item {
            manager,
            id: id.to_owned(),
            label: id.to_owned(),
            bytes: 1,
            size_known: true,
            safety: Safety::Safe,
            needs_root,
            note: String::new(),
        }
    }

    fn root_plan() -> Plan {
        Plan {
            program: PathBuf::from("/usr/bin/apt-get"),
            args: vec!["clean".to_owned()],
            escalate: true,
        }
    }

    #[test]
    fn builds_fixed_argument_lists() {
        let system = tempfile::tempdir().expect("system dir");
        let user = tempfile::tempdir().expect("user dir");
        for name in ["pacman", "apt-get", "dnf", "zypper", "snap", "journalctl"] {
            script(system.path(), name, "exit 0");
        }
        for name in ["flatpak", "brew"] {
            script(user.path(), name, "exit 0");
        }
        let dirs = [system.path().to_path_buf()];
        let tools = tools_in(user.path());
        let config = SystemConfig::default();
        let sys = |name: &str| system.path().join(name);
        let usr = |name: &str| user.path().join(name);
        let cases = [
            (
                item(Manager::Pacman, "pacman-cache", true),
                sys("pacman"),
                vec!["-Sc", "--noconfirm"],
            ),
            (
                item(Manager::Apt, "apt-cache", true),
                sys("apt-get"),
                vec!["clean"],
            ),
            (
                item(Manager::Dnf, "dnf-cache", true),
                sys("dnf"),
                vec!["clean", "packages"],
            ),
            (
                item(Manager::Zypper, "zypper-cache", true),
                sys("zypper"),
                vec!["--non-interactive", "clean", "--all"],
            ),
            (
                item(Manager::Flatpak, "flatpak-unused", false),
                usr("flatpak"),
                vec!["uninstall", "--unused", "--noninteractive"],
            ),
            (
                item(Manager::Snap, "firefox@1234", true),
                sys("snap"),
                vec!["remove", "firefox", "--revision=1234"],
            ),
            (
                item(Manager::Homebrew, "homebrew-cleanup", false),
                usr("brew"),
                vec!["cleanup"],
            ),
            (
                item(Manager::Journal, "journal", true),
                sys("journalctl"),
                vec!["--vacuum-size=500000000"],
            ),
        ];
        for (item, program, args) in cases {
            let plan = build(&item, &config, &tools, &dirs, false).expect("plan");
            assert_eq!(plan.program, program, "{:?}", item.manager);
            assert_eq!(plan.args, args, "{:?}", item.manager);
            assert_eq!(plan.escalate, item.needs_root, "{:?}", item.manager);
        }

        script(system.path(), "paccache", "exit 0");
        let keep = SystemConfig {
            pacman_keep: 3,
            ..SystemConfig::default()
        };
        let plan = build(
            &item(Manager::Pacman, "pacman-cache", true),
            &keep,
            &tools,
            &dirs,
            false,
        )
        .expect("paccache plan");
        assert_eq!(plan.program, sys("paccache"));
        assert_eq!(plan.args, ["-rk3"]);

        for bad in ["bad;rm@1", "-foo@1", "name@x", "@1", "name@"] {
            let snap = item(Manager::Snap, bad, true);
            assert!(
                build(&snap, &config, &tools, &dirs, false).is_err(),
                "{bad}"
            );
        }
        let brew = item(Manager::Homebrew, "homebrew-cleanup", false);
        assert!(build(&brew, &config, &tools, &dirs, true).is_err());
    }

    #[test]
    fn escalation_table() {
        let sudo = PathBuf::from("/usr/bin/sudo");
        let pkexec = PathBuf::from("/usr/bin/pkexec");
        let plan = root_plan();
        let sudo_line = ["/usr/bin/sudo", "--", "/usr/bin/apt-get", "clean"];
        let pkexec_line = ["/usr/bin/pkexec", "/usr/bin/apt-get", "clean"];
        let places = [(true, false), (false, true), (false, false)];
        for escalate in [
            Escalate::Auto,
            Escalate::Sudo,
            Escalate::Pkexec,
            Escalate::None,
        ] {
            for (terminal, graphical) in places {
                for has_sudo in [true, false] {
                    let env = Session {
                        terminal,
                        graphical,
                        sudo: has_sudo.then(|| sudo.clone()),
                        pkexec: Some(pkexec.clone()),
                    };
                    let expected: Option<&[&str]> = match escalate {
                        Escalate::Auto if terminal && has_sudo => Some(&sudo_line),
                        Escalate::Auto if graphical => Some(&pkexec_line),
                        Escalate::Sudo if has_sudo => Some(&sudo_line),
                        Escalate::Pkexec => Some(&pkexec_line),
                        _ => None,
                    };
                    let case = format!(
                        "{escalate:?} terminal={terminal} graphical={graphical} sudo={has_sudo}"
                    );
                    match (command_line(&plan, escalate, &env), expected) {
                        (Ok(argv), Some(expected)) => assert_eq!(argv, expected, "{case}"),
                        (Err(DeleteError::Tool(message)), None) => assert_eq!(
                            message, "needs administrator rights; run: sudo /usr/bin/apt-get clean",
                            "{case}"
                        ),
                        (result, _) => panic!("{case}: {result:?}"),
                    }
                }
            }
        }
        let env = Session {
            pkexec: None,
            ..Session::default()
        };
        assert!(command_line(&plan, Escalate::Pkexec, &env).is_err());
        let user = Plan {
            escalate: false,
            ..root_plan()
        };
        assert_eq!(
            command_line(&user, Escalate::None, &env).expect("plain"),
            ["/usr/bin/apt-get", "clean"]
        );
    }

    #[test]
    fn escalated_programs_never_come_from_path() {
        let tmp = tempfile::tempdir().expect("tempdir");
        script(tmp.path(), "pacman", "exit 0");
        script(tmp.path(), "paccache", "exit 0");
        let tools = tools_in(tmp.path());
        match plan(
            &item(Manager::Pacman, "pacman-cache", true),
            &SystemConfig::default(),
            &tools,
        ) {
            Ok(plan) => {
                assert!(!plan.program.starts_with(tmp.path()), "{plan:?}");
                assert!(
                    SYSTEM_DIRS
                        .iter()
                        .any(|dir| plan.program.parent() == Some(Path::new(dir))),
                    "{plan:?}"
                );
            }
            Err(error) => assert!(error.to_string().contains("not installed"), "{error}"),
        }
    }

    #[test]
    fn runs_a_non_root_tool() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let log = tmp.path().join("args");
        script(
            tmp.path(),
            "brew",
            &format!(
                "if [ \"$2\" = \"--dry-run\" ]; then\n\
                 printf '==> This operation would free approximately 300MB of disk space.\\n'\n\
                 else printf '%s' \"$*\" > '{}'; fi",
                log.display()
            ),
        );
        let tools = tools_in(tmp.path());
        let config = SystemConfig {
            managers: vec![Manager::Homebrew],
            ..SystemConfig::default()
        };
        let (_, candidate) = entries(list(&config, &tools).items)
            .into_iter()
            .next()
            .expect("homebrew item");
        assert_eq!(
            candidate.path,
            PathBuf::from("system:homebrew/homebrew-cleanup")
        );
        let env = Session::default();
        remove_with(&candidate, Mode::DryRun, &config, &tools, &env).expect("dry run");
        assert!(!log.exists());
        remove_with(&candidate, Mode::Permanent, &config, &tools, &env).expect("cleanup");
        assert_eq!(fs::read_to_string(&log).expect("args"), "cleanup");
    }
}
