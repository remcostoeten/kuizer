use std::io::IsTerminal;
use std::path::PathBuf;

use super::AppError;
use super::interrupt::Interrupt;
use crate::cli::DoctorArgs;
use crate::config::Loaded;
use crate::diagnostics::{self, Health, IssueBreakdown};
use crate::output;
use crate::platform::display_path;
use crate::scan::{self, Cancel};
use crate::units::ByteSize;
use crate::usage::{self, MeasureConfig, UsageOptions};

pub fn run(loaded: &Loaded, args: DoctorArgs, json: bool, quiet: bool) -> Result<(), AppError> {
    let config = &loaded.config;
    let should_scan = args.scan || !args.paths.is_empty();
    let roots = resolve_roots(args.paths, should_scan)?;

    let (walk, issues, scan_issues) = if should_scan {
        let show_progress = !json && !quiet && std::io::stderr().is_terminal();
        let interrupt = Interrupt::catch();
        let cancel = Cancel::new();
        if show_progress {
            output::print_status("diagnosing");
        }
        let report = usage::measure_report(
            &roots,
            config,
            &MeasureConfig {
                usage: UsageOptions {
                    max_depth: 4,
                    max_children: 16,
                    min_bytes: config.big.min_size.0.min(1_000_000),
                    one_file_system: config.scan.one_file_system,
                },
                collect_large_files: true,
                collect_large_folders: true,
                large_min_size: config.big.min_size.0,
                large_limit: 10,
            },
            &cancel,
            |dirs, bytes| {
                if interrupt.requested() {
                    cancel.cancel();
                } else if show_progress {
                    output::print_status(&format!("diagnosing  {dirs} dirs  {}", ByteSize(bytes)));
                }
            },
        );
        if show_progress {
            output::clear_progress();
        }
        let breakdown = IssueBreakdown::from_issues(&report.tree.issues, &[], &[], &[]);
        (Some(report.diagnostics), breakdown, report.tree.issues)
    } else {
        (None, IssueBreakdown::default(), Vec::new())
    };

    let mut report = diagnostics::collect(
        config,
        loaded.source.as_deref(),
        &loaded.warnings,
        &roots,
        walk,
        issues,
    );
    report
        .checks
        .extend(diagnostics::root_owned_check(config.delete.elevate));

    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    if quiet {
        println!("{}", report.overall_health().label());
        return Ok(());
    }

    println!(
        "kuizer diagnostics  [{os}/{arch}, {cpu} CPUs, {threads} scan threads, overall: {health}]",
        os = report.os,
        arch = report.arch,
        cpu = report.cpu_threads,
        threads = report.scan_threads,
        health = report.overall_health().label()
    );
    println!();

    println!("Checks:");
    for check in &report.checks {
        let badge = match check.status {
            Health::Ok => "OK  ",
            Health::Warning => "WARN",
            Health::Critical => "CRIT",
        };
        println!("  [{badge}] {:<18} {}", check.name, check.summary);
        if let Some(hint) = &check.hint {
            println!("         hint: {hint}");
        }
    }

    if !report.disks.is_empty() {
        println!();
        println!("Disks:");
        for disk in &report.disks {
            println!(
                "  {:<24} {:<8} {:<16} {:>9} free / {:>9} total ({:.1}% used, {})",
                display_path(&disk.mount_point),
                disk.fs_type,
                disk.storage_kind.label(),
                ByteSize(disk.available),
                ByteSize(disk.total),
                disk.used_percent,
                disk.health.label()
            );
        }
    }

    if let Some(walk) = &report.walk {
        println!();
        println!("Walk telemetry:");
        println!(
            "  Elapsed: {:.2}s ({} dirs/s, {} files/s on {} threads)",
            walk.elapsed.as_secs_f64(),
            walk.dirs_per_sec(),
            walk.files_per_sec(),
            walk.threads
        );
        println!(
            "  Visited: {} dirs, {} files, {} symlinks skipped, {} excluded",
            walk.dirs_visited, walk.files_visited, walk.symlinks_skipped, walk.excluded_entries
        );
        if walk.hardlinks_deduped > 0 {
            println!(
                "  Hardlinks: {} deduplicated ({} avoided double-counting)",
                walk.hardlinks_deduped,
                ByteSize(walk.hardlinks_saved_bytes)
            );
        }
        if !scan_issues.is_empty() {
            println!(
                "  Sample issues (showing up to 5 of {}):",
                scan_issues.len()
            );
            for issue in scan_issues.iter().take(5) {
                println!("    - {}: {}", display_path(&issue.path), issue.message);
            }
        }
    }

    println!();
    println!("Tools:");
    for tool in &report.tools {
        let state = if tool.available { "found  " } else { "missing" };
        let path = tool
            .path
            .as_deref()
            .map(display_path)
            .unwrap_or_else(|| "-".to_owned());
        println!(
            "  [{state}] {:<12} {:<10} {}",
            tool.name,
            tool.category.label(),
            path
        );
    }

    Ok(())
}

fn resolve_roots(paths: Vec<PathBuf>, should_scan: bool) -> Result<Vec<PathBuf>, AppError> {
    if paths.is_empty() {
        return Ok(if should_scan {
            dirs::home_dir().into_iter().collect()
        } else {
            Vec::new()
        });
    }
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
