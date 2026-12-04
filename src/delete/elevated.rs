use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use super::{DeleteError, Guard, Mode, Target};
use crate::system::{Escalate, Plan, Session, command_line};

pub const SUBCOMMAND: &str = "elevated-remove";

const HELPER_DIRS: [&str; 2] = ["/usr/bin", "/usr/local/bin"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Request {
    pub home: Option<PathBuf>,
    pub cwd: Option<PathBuf>,
    pub protected: Vec<PathBuf>,
    pub cross_device: bool,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub roots: Vec<PathBuf>,
    pub path: PathBuf,
    pub identity: Option<(u64, u64)>,
    pub allow_symlink: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Outcome {
    path: PathBuf,
    error: Option<String>,
}

impl Request {
    /// @name Request::for_user
    /// @description Starts a request that carries the current user's home, working directory
    /// and the configured protected paths and cross-device setting.
    ///
    /// @example
    /// let request = elevated::Request::for_user(&config.delete.protected, config.delete.cross_device);
    pub fn for_user(protected: &[PathBuf], cross_device: bool) -> Self {
        Self {
            home: crate::platform::home_dir(),
            cwd: std::env::current_dir().ok(),
            protected: protected.to_vec(),
            cross_device,
            items: Vec::new(),
        }
    }

    pub fn push(&mut self, roots: &[PathBuf], target: &Target) {
        self.items.push(Item {
            roots: roots.to_vec(),
            path: target.path.clone(),
            identity: target.identity,
            allow_symlink: target.allow_symlink,
        });
    }
}

/// @name needs_root
/// @description Returns whether a failed removal was refused by file permissions, so running
/// it again as administrator can succeed.
///
/// @example
/// if elevated::needs_root(&error) { request.push(&roots, &target); }
pub fn needs_root(error: &DeleteError) -> bool {
    match error {
        DeleteError::Permission(_) => true,
        DeleteError::Io(error) => error.kind() == io::ErrorKind::PermissionDenied,
        DeleteError::Trash(message) => message.contains("ermission denied"),
        DeleteError::Refused(_) | DeleteError::Tool(_) => false,
    }
}

/// @name run
/// @description Removes every item of `request` permanently in one administrator process,
/// started through `sudo` in a terminal or `pkexec` in a graphical session, so the password is
/// asked once. Returns one result per item in request order, or an error that applies to all of
/// them when the process could not run or was not authorized.
///
/// @example
/// let results = elevated::run(&request, &Session::current())?;
pub fn run(request: &Request, session: &Session) -> Result<Vec<Result<(), String>>, String> {
    if request.items.is_empty() {
        return Ok(Vec::new());
    }
    let helper = helper().ok_or_else(|| {
        "needs administrator rights, but the kuizer command was not found next to this program or in /usr/bin".to_owned()
    })?;
    let plan = Plan {
        program: helper,
        args: vec![SUBCOMMAND.to_owned()],
        escalate: true,
    };
    let argv = command_line(&plan, Escalate::Auto, session).map_err(|_| {
        "needs administrator rights, but neither sudo in a terminal nor pkexec is available"
            .to_owned()
    })?;
    let uses_sudo = session
        .sudo
        .as_ref()
        .is_some_and(|sudo| argv.first().map(Path::new) == Some(sudo.as_path()));
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| "empty command line".to_owned())?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if uses_sudo {
            Stdio::inherit()
        } else {
            Stdio::piped()
        })
        .spawn()
        .map_err(|error| format!("could not start {program}: {error}"))?;
    let body = serde_json::to_vec(request).map_err(|error| error.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&body)
            .map_err(|error| format!("could not reach the administrator process: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("the administrator process failed: {error}"))?;
    let outcomes: Vec<Outcome> = output
        .stdout
        .as_slice()
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect();
    if outcomes.is_empty() {
        let reason = String::from_utf8_lossy(&output.stderr)
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .map_or_else(
                || format!("administrator rights were not granted ({})", output.status),
                str::to_owned,
            );
        return Err(reason);
    }
    Ok(request
        .items
        .iter()
        .map(|item| {
            outcomes
                .iter()
                .find(|outcome| outcome.path == item.path)
                .map_or_else(
                    || Err("the administrator process did not report on it".to_owned()),
                    |outcome| outcome.error.clone().map_or(Ok(()), Err),
                )
        })
        .collect())
}

/// @name serve
/// @description The administrator side of [`run`]: reads one request from `input`, checks
/// every item against a guard built for the requesting user, removes it permanently and writes
/// one JSON result line per item to `output`.
///
/// @example
/// elevated::serve(io::stdin().lock(), io::stdout().lock())?;
pub fn serve(input: impl Read, mut output: impl Write) -> io::Result<()> {
    let request: Request = serde_json::from_reader(BufReader::new(input))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    for item in &request.items {
        let guard = Guard::for_home(&item.roots, request.home.as_deref())
            .with_cwd(request.cwd.clone())
            .with_protected(&request.protected)
            .with_cross_device(request.cross_device);
        let target = Target {
            path: item.path.clone(),
            identity: item.identity,
            allow_symlink: item.allow_symlink,
        };
        let error = super::delete(&guard, &target, Mode::Permanent)
            .err()
            .map(|error| error.to_string());
        let line = serde_json::to_string(&Outcome {
            path: item.path.clone(),
            error,
        })
        .map_err(io::Error::other)?;
        writeln!(output, "{line}")?;
        output.flush()?;
    }
    Ok(())
}

fn helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if exe.file_name().is_some_and(|name| name == "kuizer") {
        return Some(exe);
    }
    std::iter::once(exe.with_file_name("kuizer"))
        .chain(HELPER_DIRS.iter().map(|dir| Path::new(dir).join("kuizer")))
        .find(|path| path.is_file())
}
