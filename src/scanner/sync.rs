//! Allineamento incrementale dell'albero a ciò che è cambiato sul disco: si rileggono solo
//! le cartelle toccate, mai l'intera radice.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use parking_lot::Mutex;

use crate::scanner::tree::{DirTree, EntryInfo, Resync};
use crate::scanner::walker::{dir_size, file_size, mtime_secs, InodeSet};
use crate::system::protection::is_scan_skipped;

/// Cartelle rilette al massimo in un ciclo; le altre slittano al ciclo successivo.
pub const MAX_DIRS_PER_CYCLE: usize = 500;

/// Somma dei cambiamenti di più allineamenti, da consegnare alla UI.
#[derive(Debug, Default, Clone)]
pub struct SyncReport {
    pub changed: bool,
    pub removed: Vec<u32>,
}

impl SyncReport {
    pub fn merge(&mut self, other: SyncReport) {
        self.changed |= other.changed;
        self.removed.extend(other.removed);
    }
}

/// Legge i figli diretti di `path`, come fa lo scanner (nessun symlink seguito, percorsi di
/// sistema esclusi). Una voce sparita durante la lettura è semplicemente omessa.
fn read_entries(path: &std::path::Path) -> std::io::Result<Vec<EntryInfo>> {
    let seen = InodeSet::new();
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        let Ok(entry) = entry else { continue };
        let (Ok(file_type), Ok(metadata)) = (entry.file_type(), entry.metadata()) else { continue };
        let is_dir = file_type.is_dir();
        if is_dir && is_scan_skipped(&entry.path()) {
            continue;
        }
        let own_size = if is_dir { dir_size(&metadata) } else { file_size(&metadata, &seen) };
        entries.push(EntryInfo {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_dir,
            own_size,
            mtime: mtime_secs(&metadata),
        });
    }
    Ok(entries)
}

/// Rilegge `dirs` (e le cartelle nuove che vi compaiono) e le allinea all'albero. Le cartelle
/// più superficiali vanno per prime. Ne elabora al massimo `cap`: le restanti sono ritornate.
/// Il lock dell'albero è tenuto solo per l'applicazione di ciascuna cartella, mai durante la lettura.
pub fn sync_dirs(tree: &Mutex<DirTree>, dirs: Vec<PathBuf>, cap: usize) -> (SyncReport, Vec<PathBuf>) {
    let mut dirs = dirs;
    dirs.sort_by_key(|dir| dir.components().count());
    let mut queue: VecDeque<PathBuf> = dirs.into();
    let mut done = HashSet::new();
    let mut report = SyncReport::default();
    let mut processed = 0;

    while processed < cap {
        let Some(dir) = queue.pop_front() else { break };
        if !done.insert(dir.clone()) {
            continue;
        }
        processed += 1;
        let Some(id) = tree.lock().find_by_path(&dir) else { continue };
        match read_entries(&dir) {
            Ok(entries) => {
                let Resync { changed, removed, new_dirs } = tree.lock().resync_dir(id, entries);
                report.changed |= changed;
                report.removed.extend(removed);
                let tree = tree.lock();
                queue.extend(new_dirs.into_iter().map(|new| tree.path_of(new)));
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                // La cartella stessa è sparita: lo dice il suo genitore.
                if let Some(parent) = dir.parent() {
                    queue.push_back(parent.to_path_buf());
                }
            }
            Err(e) => eprintln!("Sincronizzazione di {} non riuscita: {e}", dir.display()),
        }
    }
    (report, queue.into_iter().collect())
}
