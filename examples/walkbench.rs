use std::path::PathBuf;
use std::time::Instant;

use kuizer::config::Config;
use kuizer::dupes::Options;
use kuizer::scan::{Cancel, Event};

fn drain(scan: &kuizer::scan::Scan) -> usize {
    let mut candidates = 0;
    for event in scan.events.iter() {
        match event {
            Event::Candidate(_) => candidates += 1,
            Event::Finished(_) => break,
            Event::Issue(_) => {}
        }
    }
    candidates
}

fn before(config: &Config, roots: &[PathBuf]) -> (usize, usize, u128, u128) {
    let options = Options {
        min_size: config.big.min_size.0,
        include_hidden: true,
        ..Options::from_config(config)
    };
    let start = Instant::now();
    let (scan, walked) =
        kuizer::repos::start_scan(config, roots, Cancel::new(), Some(options), false).unwrap();
    let candidates = drain(&scan);
    let walked = walked.recv().unwrap();
    let artifacts = start.elapsed().as_millis();
    let large = walked
        .files
        .map(|files| files.at_least(config.big.min_size.0).len())
        .unwrap_or(0);
    (candidates, large, artifacts, start.elapsed().as_millis())
}

fn after(config: &Config, roots: &[PathBuf]) -> (usize, usize, u128, u128) {
    let start = Instant::now();
    let (scan, walked) =
        kuizer::repos::start_scan(config, roots, Cancel::new(), None, false).unwrap();
    let candidates = drain(&scan);
    let _ = walked.recv().unwrap();
    let artifacts = start.elapsed().as_millis();
    let found =
        kuizer::big::find_cancellable(config, roots, config.big.min_size.0, &Cancel::new(), |_| {})
            .unwrap();
    (
        candidates,
        found.files.len(),
        artifacts,
        start.elapsed().as_millis(),
    )
}

fn median(mut values: Vec<u128>) -> u128 {
    values.sort_unstable();
    values[values.len() / 2]
}

fn main() {
    let roots = vec![PathBuf::from(std::env::args().nth(1).expect("root"))];
    let config = Config::default();
    let (mut before_walk, mut before_big, mut after_walk, mut after_big) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for round in 1..=3 {
        let (c1, l1, w1, b1) = before(&config, &roots);
        let (c2, l2, w2, b2) = after(&config, &roots);
        println!(
            "round {round}: before artifacts={w1}ms big={b1}ms ({c1} candidates, {l1} large) | after artifacts={w2}ms big={b2}ms ({c2} candidates, {l2} large)"
        );
        before_walk.push(w1);
        before_big.push(b1);
        after_walk.push(w2);
        after_big.push(b2);
    }
    println!(
        "median: before artifacts={}ms big={}ms | after artifacts={}ms big={}ms",
        median(before_walk),
        median(before_big),
        median(after_walk),
        median(after_big)
    );
}
