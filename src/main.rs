//! Harness da riga di comando di it-01: scansiona un percorso e stampa totale e file più grandi,
//! per confrontare il totale con `du -sk`. Sarà sostituito dalla UI in it-02.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::Instant;

use macdirviews::constants::APP_NAME;
use macdirviews::scanner::walker::scan;
use macdirviews::utils::format::fmt_size;

fn main() -> ExitCode {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".to_string()));
    let cancel = AtomicBool::new(false);
    let files_counter = AtomicU64::new(0);

    let started = Instant::now();
    let result = match scan(&root, &cancel, &files_counter) {
        Ok(result) => result,
        Err(e) => {
            eprintln!("{APP_NAME}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let total = result.tree.total_size();
    println!("{APP_NAME} — {}", root.display());
    println!("Totale: {} ({} byte, {} KiB come `du -sk`)", fmt_size(total), total, total / 1024);
    println!("File: {}  Nodi: {}  Tempo: {:.2?}", result.file_count, result.tree.len(), started.elapsed());
    println!("\nFile più grandi:");
    for top in &result.top_files {
        println!("  {:>10}  {}", fmt_size(top.size), result.tree.path_of(top.id).display());
    }
    if !result.skipped.is_empty() {
        println!("\nCartelle saltate: {}", result.skipped.len());
        for dir in result.skipped.iter().take(10) {
            println!("  {} — {}", dir.path.display(), dir.reason);
        }
    }
    ExitCode::SUCCESS
}
