use std::io::IsTerminal;
use std::path::PathBuf;

use super::AppError;
use super::interrupt::Interrupt;
use crate::cli::UsageArgs;
use crate::config::Config;
use crate::output;
use crate::output::usage::View;
use crate::scan::{self, Cancel};
use crate::units::ByteSize;
use crate::usage::{self, UsageOptions};

pub fn run(config: &Config, args: UsageArgs, json: bool, quiet: bool) -> Result<(), AppError> {
    let roots = resolve_roots(args.paths)?;
    let options = UsageOptions {
        max_depth: args.depth,
        max_children: args.limit,
        min_bytes: args.min_size.0,
        one_file_system: !args.all_filesystems,
    };
    let show_progress = !json && !quiet && std::io::stderr().is_terminal();
    let interrupt = Interrupt::catch();
    let cancel = Cancel::new();
    if show_progress {
        output::print_status("measuring");
    }
    let tree = usage::measure(&roots, config, &options, &cancel, |dirs, bytes| {
        if interrupt.requested() {
            cancel.cancel();
        } else if show_progress {
            output::print_status(&format!("measuring  {dirs} dirs  {}", ByteSize(bytes)));
        }
    });
    if show_progress {
        output::clear_progress();
    }
    if json {
        println!("{}", output::usage::usage_report(&roots, &tree)?);
    } else {
        let view = View {
            apparent: args.apparent,
            depth: args.depth,
        };
        output::usage::print_usage(&tree, view, quiet);
    }
    Ok(())
}

fn resolve_roots(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>, AppError> {
    let paths = if paths.is_empty() {
        vec![std::env::current_dir()?]
    } else {
        paths
    };
    for path in &paths {
        let problem = match std::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => continue,
            Ok(_) => "not a directory".to_owned(),
            Err(error) => error.to_string(),
        };
        return Err(AppError::Usage(format!(
            "{}: {problem}",
            output::display_path(path)
        )));
    }
    Ok(scan::normalize_roots(&paths))
}
