use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::app::block::build_items;
use crate::app::{MacDirViewsApp, ScanOutcome, VIEW_ROOT};
use crate::scanner::walker;
use crate::strings;

/// Trasforma il testo del campo percorso in una cartella esistente: gestisce spazi, `~`,
/// percorso vuoto, inesistente o che punta a un file.
pub fn resolve_scan_path(input: &str) -> Result<PathBuf, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err(strings::ERR_EMPTY_PATH.to_string());
    }
    let path = match input.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            let home = home_dir().ok_or_else(|| strings::ERR_NO_HOME.to_string())?;
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(input),
    };
    match fs::metadata(&path) {
        Err(_) => Err(strings::err_not_found(&path.display().to_string())),
        Ok(metadata) if !metadata.is_dir() => Err(strings::err_not_a_dir(&path.display().to_string())),
        Ok(_) => Ok(path),
    }
}

fn home_dir() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable).map(PathBuf::from)
}

#[cfg(windows)]
const SYSTEM_ROOT: &str = "C:\\";
#[cfg(not(windows))]
const SYSTEM_ROOT: &str = "/";

impl MacDirViewsApp {
    pub fn start_scan_from_input(&mut self) {
        match resolve_scan_path(&self.path_input) {
            Ok(root) => self.start_scan(root),
            Err(message) => self.error_message = Some(message),
        }
    }

    pub fn start_scan_all(&mut self) {
        self.path_input = SYSTEM_ROOT.to_string();
        self.start_scan_from_input();
    }

    /// Selettore di cartelle del sistema; se l'utente sceglie, la scansione parte subito.
    pub fn browse(&mut self) {
        let picked = rfd::FileDialog::new().set_title(strings::BROWSE_TITLE).pick_folder();
        if let Some(folder) = picked {
            self.path_input = folder.display().to_string();
            self.start_scan_from_input();
        }
    }

    /// Avvia la scansione in un thread. Un secondo avvio mentre la scansione è in corso è ignorato.
    pub fn start_scan(&mut self, root: PathBuf) {
        if self
            .scanning
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        self.error_message = None;
        self.cancel_flag.store(false, Ordering::Release);
        self.files_counter.store(0, Ordering::Release);
        self.items.clear();
        self.total_size = 0;
        self.selected = None;
        self.has_data = false;
        self.is_empty = false;
        self.scan_started = Some(Instant::now());
        self.scan_root = Some(root.clone());
        self.status = strings::scanning(0, 0.0);

        let scanning = self.scanning.clone();
        let cancel = self.cancel_flag.clone();
        let counter = self.files_counter.clone();
        let tree = self.tree.clone();
        let outcome_slot = self.scan_outcome.clone();
        std::thread::spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| walker::scan(&root, &cancel, &counter, &tree)));
            let outcome = match result {
                Ok(Ok(summary)) => ScanOutcome::Finished(summary),
                Ok(Err(error)) => ScanOutcome::Failed(error.to_string()),
                Err(_) => ScanOutcome::Failed(strings::ERR_SCAN_PANIC.to_string()),
            };
            // Prima il risultato, poi il flag: quando la UI vede `scanning == false` il risultato c'è.
            *outcome_slot.lock() = Some(outcome);
            scanning.store(false, Ordering::Release);
        });
    }

    pub fn stop_scan(&mut self) {
        self.cancel_flag.store(true, Ordering::Release);
        self.status = strings::STOPPING.to_string();
    }

    /// Copia i dati dall'albero condiviso e rilascia subito il lock: il disegno non lo tiene mai.
    pub fn refresh(&mut self) {
        let (items, total) = {
            let tree = self.tree.lock();
            (build_items(&tree, VIEW_ROOT), tree.total_size())
        };
        self.has_data = !items.is_empty();
        self.items = items;
        self.total_size = total;
    }

    pub fn update_scanning_status(&mut self) {
        if self.cancel_flag.load(Ordering::Acquire) {
            return;
        }
        let seconds = self.scan_started.map_or(0.0, |start| start.elapsed().as_secs_f64());
        self.status = strings::scanning(self.files_counter.load(Ordering::Relaxed), seconds);
    }

    /// Ritira l'esito della scansione (se pronto) e aggiorna stato, messaggi e dati.
    pub fn collect_scan_outcome(&mut self) {
        let Some(outcome) = self.scan_outcome.lock().take() else {
            return;
        };
        let seconds = self.scan_started.map_or(0.0, |start| start.elapsed().as_secs_f64());
        self.refresh();
        match outcome {
            ScanOutcome::Finished(summary) => {
                self.status = if summary.cancelled {
                    strings::scan_cancelled(summary.file_count, seconds)
                } else {
                    strings::scan_done(summary.file_count, seconds, summary.skipped.len())
                };
                self.is_empty = !self.has_data && !summary.cancelled;
            }
            ScanOutcome::Failed(message) => {
                eprintln!("{message}");
                self.error_message = Some(message);
                self.status = strings::STATUS_READY.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percorso_vuoto_o_di_soli_spazi_e_rifiutato() {
        assert_eq!(resolve_scan_path(""), Err(strings::ERR_EMPTY_PATH.to_string()));
        assert_eq!(resolve_scan_path("   "), Err(strings::ERR_EMPTY_PATH.to_string()));
    }

    #[test]
    fn percorso_inesistente_e_rifiutato() {
        assert!(resolve_scan_path("/percorso/che/non/esiste").is_err());
    }

    #[test]
    fn un_file_non_e_una_cartella() {
        let file = std::env::temp_dir().join(format!("macdirviews-path-{}.txt", std::process::id()));
        fs::write(&file, b"x").unwrap();
        let result = resolve_scan_path(&file.display().to_string());
        let _ = fs::remove_file(&file);
        assert!(result.unwrap_err().contains("non è una cartella"));
    }

    #[test]
    fn la_tilde_diventa_la_home_e_gli_spazi_sono_ignorati() {
        let Some(home) = home_dir() else { return };
        assert_eq!(resolve_scan_path("~"), Ok(home.clone()));
        assert_eq!(resolve_scan_path(&format!("  {}  ", home.display())), Ok(home));
    }

    #[test]
    fn una_cartella_esistente_e_accettata() {
        let dir = std::env::temp_dir();
        assert_eq!(resolve_scan_path(&dir.display().to_string()), Ok(dir));
    }
}
