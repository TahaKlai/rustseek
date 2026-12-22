use rustseek::Index;
use std::{env, path::Path, process::ExitCode};

const USAGE: &str = "Usage: rustseek search <directory> <query> [--limit N] [--explain]";

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some("search".as_ref()) {
        return Err(USAGE.into());
    }
    let root = args.next().ok_or(USAGE)?;
    let query = args
        .next()
        .ok_or(USAGE)?
        .into_string()
        .map_err(|_| "query must be Unicode")?;
    let mut limit = 5;
    let mut explain = false;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--limit") => {
                limit = args
                    .next()
                    .and_then(|n| n.to_str()?.parse().ok())
                    .ok_or("--limit requires a nonnegative integer")?
            }
            Some("--explain") => explain = true,
            _ => return Err(USAGE.into()),
        }
    }
    let root = Path::new(&root);
    let (index, warnings) = Index::load(root).map_err(|e| format!("{}: {e}", root.display()))?;
    for warning in warnings {
        eprintln!("Skipped {}: {}", warning.path.display(), warning.error)
    }
    let hits = index.search(&query, limit);
    if hits.is_empty() {
        println!("No results.");
    }
    for (i, hit) in hits.iter().enumerate() {
        println!(
            "{}. {} (score {})\n   {}",
            i + 1,
            hit.path.display(),
            hit.score,
            hit.snippet
        );
        if explain {
            let parts: Vec<_> = hit
                .contributions
                .iter()
                .map(|(word, n)| format!("{word} × {n}"))
                .collect();
            println!(
                "   {} = {} | {} tokens",
                parts.join(" + "),
                hit.score,
                hit.length
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
