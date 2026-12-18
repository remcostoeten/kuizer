use std::io::IsTerminal;
use std::path::PathBuf;

use super::AppError;
use super::interrupt::Interrupt;
use super::removal::{self, Request};
use crate::cli::{Format, UsageArgs};
use crate::config::Config;
use crate::delete::Mode;
use crate::explore;
use crate::output;
use crate::output::usage::View;
use crate::scan::{self, Cancel, Candidate};
use crate::source::Source;
use crate::units::ByteSize;
use crate::usage::{self, UsageOptions};

pub fn run(config: &Config, args: UsageArgs, json: bool, quiet: bool) -> Result<(), AppError> {
    let whole_disk = args.whole_disk(config.scan.whole_disk);
    let roots = resolve_roots(args.paths)?;
    if !args.remove.is_empty() {
        return remove(config, &roots, args.remove, args.dry_run, args.yes, json);
    }
    let walked = if whole_disk {
        usage::disk_roots(&roots)
    } else {
        roots.clone()
    };
    let scanned: &[PathBuf] = if walked == roots { &[] } else { &roots };
    let options = UsageOptions {
        max_depth: args.depth + explore::depth_below(&roots, &walked),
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
    let tree = usage::measure(&walked, config, &options, &cancel, |dirs, bytes| {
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
        println!("{}", output::usage::usage_report(&walked, &roots, &tree)?);
    } else {
        let view = View {
            apparent: args.apparent,
            depth: args.depth,
            scanned,
        };
        output::usage::print_usage(&tree, view, quiet);
    }
    Ok(())
}

fn remove(
    config: &Config,
    roots: &[PathBuf],
    paths: Vec<PathBuf>,
    dry_run: bool,
    yes: bool,
    json: bool,
) -> Result<(), AppError> {
    let mut candidates: Vec<Candidate> = Vec::with_capacity(paths.len());
    for (id, path) in (0u64..).zip(&paths) {
        let (candidate, _) = explore::candidate_at(path, roots, &config.delete.protected, id)
            .map_err(|refusal| {
                AppError::Usage(format!(
                    "{}: not removed, {refusal}",
                    output::display_path(path)
                ))
            })?;
        if !candidates.iter().any(|kept| kept.path == candidate.path) {
            candidates.push(candidate);
        }
    }
    let request = Request {
        command: "usage",
        policy: None,
        roots,
        mode: if dry_run {
            Mode::DryRun
        } else {
            Source::Big.mode(config.delete.mode.into())
        },
        yes,
        confirm: config.delete.confirm,
        format: if json { Format::Json } else { Format::Text },
        source: Source::Big,
        engines: &[],
        delete: &config.delete,
    };
    removal::run(&request, candidates, &[])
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
