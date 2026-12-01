use std::io::IsTerminal;
use std::path::PathBuf;
use std::time::SystemTime;

use super::AppError;
use super::removal::{self, Request};
use crate::big;
use crate::cli::{BigArgs, Format};
use crate::config::{Config, expand_home};
use crate::output;
use crate::protect::Protected;
use crate::scan;
use crate::source::Source;

const KNOWN_RULES: &[&str] = &["large-file", "large-folder", "old-download"];

pub fn run(config: &Config, args: BigArgs, json: bool, quiet: bool) -> Result<(), AppError> {
    let cleaning = args.clean || args.removal.dry_run;
    if cleaning {
        removal::check_selection(&args.removal.select, KNOWN_RULES)?;
    }

    let raw_roots: Vec<PathBuf> = if !args.paths.is_empty() {
        args.paths
    } else if !config.big.roots.is_empty() {
        config
            .big
            .roots
            .iter()
            .map(|path| expand_home(path))
            .collect()
    } else {
        vec![dirs::home_dir().ok_or(AppError::NoHome)?]
    };
    let roots = scan::normalize_roots(&raw_roots);
    let min_size = args.min_size.unwrap_or(config.big.min_size).0;
    let limit = args.limit.unwrap_or(config.big.limit);

    let show_progress = !json && !quiet && std::io::stderr().is_terminal();
    let use_single_pass =
        args.folders || args.include_artifacts || !config.developer.scans_artifacts();
    let downloads = if config.big.downloads {
        big::downloads_dir().filter(|dir| dir.is_dir())
    } else {
        None
    };
    let excludes = config.excludes()?;
    let now = SystemTime::now();

    let (walk_result, mut old) = std::thread::scope(|scope| {
        let downloads_handle = downloads.as_deref().map(|dir| {
            scope.spawn(move || {
                big::old_downloads(
                    dir,
                    config.big.downloads_age.0,
                    config.big.downloads_min_size.0,
                    now,
                    &Protected::for_user(),
                )
            })
        });

        let walk_result = if use_single_pass {
            let cancel = scan::Cancel::new();
            let report = big::find_all_cancellable(
                config,
                &roots,
                min_size,
                limit,
                args.folders,
                &cancel,
                |dirs, _| {
                    if show_progress {
                        output::print_status(&format!("scanning  {dirs} folders"));
                    }
                },
            );
            Ok((report.large_files, report.large_folders, report.tree.issues))
        } else {
            big::find(config, &roots, min_size, |files| {
                if show_progress {
                    output::print_status(&format!("scanning  {files} files"));
                }
            })
            .map(|found| (found.files, Vec::new(), found.issues))
        };

        let old = downloads_handle
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default();
        (walk_result, old)
    });
    let (large_files, large_folders, issues) = walk_result?;
    if show_progress {
        output::clear_progress();
    }

    old.retain(|item| !item.path.ancestors().any(|dir| excludes.path(dir)));

    let had_old = !old.is_empty();
    let candidates = big::candidates_with_folders(large_files, old, large_folders);

    if cleaning {
        if args.removal.select.is_empty() && !json {
            println!(
                "Nothing selected. Large items are never selected as safe; pass --select large-file, --select large-folder, --select old-download or --select all."
            );
            return Ok(());
        }
        let mut shown = candidates;
        shown.truncate(limit);
        let mut selected = if args.removal.select.is_empty() {
            Vec::new()
        } else {
            removal::select(shown, &args.removal.select)
        };
        for candidate in &mut selected {
            big::refresh_folder(candidate);
        }
        let counted = match args.count {
            Some(given) if given != selected.len() => {
                return Err(AppError::CountMismatch {
                    given,
                    selected: selected.len(),
                });
            }
            Some(_) => true,
            None => false,
        };
        let mut guard_roots = roots.clone();
        if had_old && let Some(dir) = downloads {
            guard_roots.push(dir);
            guard_roots = scan::normalize_roots(&guard_roots);
        }
        let request = Request {
            command: "big",
            policy: None,
            roots: &guard_roots,
            mode: Source::Big.mode(removal::mode(&args.removal, config)),
            yes: counted,
            confirm: config.delete.confirm,
            format: if json { Format::Json } else { Format::Text },
            source: Source::Big,
            engines: &[],
            delete: &config.delete,
        };
        return match removal::run(&request, selected, &issues) {
            Err(AppError::NeedsConfirmation) => Err(AppError::NeedsCount),
            other => other,
        };
    }

    if json {
        println!("{}", output::big::big_report(&roots, &candidates, &issues)?);
    } else {
        let shown = &candidates[..candidates.len().min(limit)];
        output::big::print_big(shown, &issues, quiet);
    }
    Ok(())
}
