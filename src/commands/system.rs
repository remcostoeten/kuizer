use std::io::IsTerminal;
use std::sync::Arc;

use super::AppError;
use super::removal::{self, Request};
use crate::cli::{Format, Selection, SystemArgs};
use crate::config::Config;
use crate::delete::Remover;
use crate::detect::Safety;
use crate::output;
use crate::scan::{Candidate, Issue, IssueKind};
use crate::source::Source;
use crate::system::{self, Item, Manager, Session, Tools};

// No `Source` lists system items yet; Toolchain runs one item at a time and always for good.
const SOURCE: Source = Source::Toolchain;

pub fn run(config: &Config, args: SystemArgs, json: bool, quiet: bool) -> Result<(), AppError> {
    let plan = args.plan();
    let show_progress = !quiet && !json && std::io::stderr().is_terminal();
    if show_progress {
        output::print_status("asking the package tools");
    }
    let tools = Tools::for_user();
    let listing = system::list(&config.system, &tools);
    if show_progress {
        output::clear_progress();
    }
    let entries = system::entries(listing.items);
    if !plan.cleaning {
        if json {
            println!(
                "{}",
                output::system::system_report(&entries, &listing.issues)?
            );
        } else {
            output::system::print_system(&entries, &listing.issues, quiet);
        }
        return Ok(());
    }

    let mut names: Vec<&str> = Manager::ALL.iter().map(|manager| manager.name()).collect();
    names.extend(entries.iter().map(|(item, _)| item.id.as_str()));
    removal::check_selection(&plan.removal.select, &names)?;
    let issues: Vec<Issue> = listing
        .issues
        .iter()
        .map(|message| Issue {
            path: "system".into(),
            kind: IssueKind::Io,
            message: message.clone(),
        })
        .collect();
    if !json {
        for issue in &issues {
            eprintln!("kuizer: {}", issue.message);
        }
    }

    let session = Session::current();
    let selected: Vec<(Item, Candidate)> = entries
        .into_iter()
        .filter(|(item, _)| selects(item, &plan.removal.select))
        .collect();
    if !json && !selected.is_empty() {
        println!("Commands:");
        for (item, _) in &selected {
            let line = system::preview_command(item, &config.system, &tools, &session)
                .unwrap_or_else(|error| error.to_string());
            println!("  {:<10} {line}", item.manager.name());
        }
        println!();
    }
    let candidates: Vec<Candidate> = selected
        .into_iter()
        .map(|(_, candidate)| candidate)
        .collect();
    let candidates = removal::select(candidates, &[Selection::All]);

    let system_config = config.system.clone();
    let remover: Remover = Arc::new(move |_, candidate, mode| {
        system::remove_with(candidate, mode, &system_config, &tools, &session)
    });
    let request = Request {
        command: "system",
        policy: None,
        roots: &[],
        mode: SOURCE.mode(removal::mode(&plan.removal, config)),
        yes: plan.removal.yes,
        confirm: config.delete.confirm,
        format: if json { Format::Json } else { Format::Text },
        source: SOURCE,
        engines: &[],
        delete: &config.delete,
    };
    removal::run_with(&request, candidates, &issues, Some(remover))
}

fn selects(item: &Item, selections: &[Selection]) -> bool {
    if selections.is_empty() {
        return item.safety == Safety::Safe;
    }
    selections.iter().any(|selection| match selection {
        Selection::Safe => item.safety == Safety::Safe,
        Selection::All => true,
        Selection::Rule(name) => item.manager.name() == name || &item.id == name,
    })
}
