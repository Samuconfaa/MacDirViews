//! Stato e azioni del Junk Cleaner: ricerca e pulizia girano in thread, la UI ritira i risultati.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::app::MacDirViewsApp;
use crate::scanner::junk::{scan_junk, JunkItem};
use crate::strings;
use crate::system::deletion::{delete_path, DeleteMode};
use crate::system::protection::home_dir;

type SearchSlot = Arc<Mutex<Option<Result<Vec<JunkItem>, String>>>>;

pub struct JunkRow {
    pub item: JunkItem,
    pub selected: bool,
}

/// Esito della pulizia: dimensione liberata e voci non spostate, con il motivo.
pub struct CleanReport {
    pub freed: u64,
    pub moved: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

/// Fase mostrata dal dialog; ogni valore è uno stato esplicito, non dedotto da più flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JunkPhase {
    #[default]
    Closed,
    Searching,
    Results,
    Confirming,
    Cleaning,
    Done,
}

pub struct JunkState {
    pub phase: JunkPhase,
    pub rows: Vec<JunkRow>,
    pub error: Option<String>,
    pub cancelled: bool,
    pub report: Option<CleanReport>,
    pub cancel_flag: Arc<AtomicBool>,
    pub cleaned_count: Arc<AtomicUsize>,
    pub to_clean: usize,
    search_result: SearchSlot,
    clean_result: Arc<Mutex<Option<CleanReport>>>,
}

impl JunkState {
    pub fn new() -> Self {
        Self {
            phase: JunkPhase::Closed,
            rows: Vec::new(),
            error: None,
            cancelled: false,
            report: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            cleaned_count: Arc::new(AtomicUsize::new(0)),
            to_clean: 0,
            search_result: Arc::new(Mutex::new(None)),
            clean_result: Arc::new(Mutex::new(None)),
        }
    }

    pub fn selected_total(&self) -> u64 {
        self.rows.iter().filter(|row| row.selected).map(|row| row.item.size).sum()
    }

    pub fn selected_count(&self) -> usize {
        self.rows.iter().filter(|row| row.selected).count()
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.phase, JunkPhase::Searching | JunkPhase::Cleaning)
    }
}

impl Default for JunkState {
    fn default() -> Self {
        Self::new()
    }
}

impl MacDirViewsApp {
    pub fn can_open_junk(&self) -> bool {
        !self.is_scanning() && !self.is_deleting() && !self.junk.is_busy() && !self.duplicates.is_busy()
    }

    /// Apre il dialog e avvia subito la ricerca nella Home.
    pub fn open_junk_cleaner(&mut self) {
        if !self.can_open_junk() {
            return;
        }
        let Some(home) = home_dir() else {
            self.junk.phase = JunkPhase::Results;
            self.junk.error = Some(strings::ERR_NO_HOME.to_string());
            return;
        };
        self.junk.phase = JunkPhase::Searching;
        self.junk.rows.clear();
        self.junk.error = None;
        self.junk.cancelled = false;
        self.junk.report = None;
        self.junk.cancel_flag.store(false, Ordering::Release);
        let cancel = self.junk.cancel_flag.clone();
        let slot = self.junk.search_result.clone();
        let ctx = self.repaint_ctx.clone();
        std::thread::spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| scan_junk(&home, &cancel)))
                .map_err(|_| strings::ERR_JUNK_PANIC.to_string());
            *slot.lock() = Some(result);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub fn stop_junk_search(&mut self) {
        self.junk.cancel_flag.store(true, Ordering::Release);
    }

    pub fn close_junk_cleaner(&mut self) {
        if self.junk.phase == JunkPhase::Searching {
            self.stop_junk_search();
        }
        if self.junk.phase != JunkPhase::Cleaning {
            self.junk.phase = JunkPhase::Closed;
        }
    }

    pub fn request_junk_clean(&mut self) {
        if self.junk.phase == JunkPhase::Results && self.junk.selected_count() > 0 {
            self.junk.phase = JunkPhase::Confirming;
        }
    }

    pub fn cancel_junk_confirm(&mut self) {
        if self.junk.phase == JunkPhase::Confirming {
            self.junk.phase = JunkPhase::Results;
        }
    }

    /// Sposta nel Cestino le voci spuntate, una alla volta, in un thread. Mai eliminazione definitiva.
    pub fn confirm_junk_clean(&mut self) {
        if self.junk.phase != JunkPhase::Confirming {
            return;
        }
        let targets: Vec<(PathBuf, u64)> = self
            .junk
            .rows
            .iter()
            .filter(|row| row.selected)
            .map(|row| (row.item.path.clone(), row.item.size))
            .collect();
        self.junk.phase = JunkPhase::Cleaning;
        self.junk.to_clean = targets.len();
        self.junk.cleaned_count.store(0, Ordering::Release);
        self.error_message = None;
        let progress = self.junk.cleaned_count.clone();
        let slot = self.junk.clean_result.clone();
        let ctx = self.repaint_ctx.clone();
        std::thread::spawn(move || {
            let mut report = CleanReport { freed: 0, moved: Vec::new(), failed: Vec::new() };
            for (path, size) in targets {
                let outcome = catch_unwind(AssertUnwindSafe(|| delete_path(&path, DeleteMode::Trash)))
                    .unwrap_or_else(|_| Err(strings::ERR_DELETE_PANIC.to_string()));
                match outcome {
                    Ok(_) => {
                        report.freed += size;
                        report.moved.push(path);
                    }
                    Err(message) => report.failed.push((path, message)),
                }
                progress.fetch_add(1, Ordering::AcqRel);
                if let Some(ctx) = &ctx {
                    ctx.request_repaint();
                }
            }
            *slot.lock() = Some(report);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    /// Ritira ricerca e pulizia terminate. Va chiamata a ogni frame.
    pub fn collect_junk_results(&mut self) {
        let searched = self.junk.search_result.lock().take();
        if let Some(result) = searched {
            self.junk.cancelled = self.junk.cancel_flag.load(Ordering::Acquire);
            if self.junk.phase == JunkPhase::Searching {
                match result {
                    Ok(items) => {
                        self.junk.rows = items.into_iter().map(|item| JunkRow { item, selected: false }).collect();
                        self.junk.error = None;
                    }
                    Err(message) => {
                        eprintln!("{message}");
                        self.junk.error = Some(message);
                    }
                }
                self.junk.phase = JunkPhase::Results;
            }
        }
        let cleaned = self.junk.clean_result.lock().take();
        if let Some(report) = cleaned {
            for (path, message) in &report.failed {
                eprintln!("{}: {message}", path.display());
            }
            self.status = strings::junk_cleaned(report.moved.len(), &crate::utils::format::fmt_size(report.freed));
            if let Some(root) = self.scan_root.clone() {
                self.refresh_disk_usage(root);
            }
            self.junk.rows.retain(|row| !report.moved.contains(&row.item.path));
            self.junk.report = Some(report);
            self.junk.phase = JunkPhase::Done;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totale_e_conteggio_contano_solo_le_voci_spuntate() {
        let mut state = JunkState::new();
        let make = |size, selected| JunkRow {
            item: JunkItem { path: PathBuf::from("/x"), category: crate::scanner::junk::JunkCategory::UserCache, size },
            selected,
        };
        state.rows = vec![make(10, true), make(20, false), make(5, true)];
        assert_eq!(state.selected_total(), 15);
        assert_eq!(state.selected_count(), 2);
    }

    #[test]
    fn la_conferma_richiede_almeno_una_voce_spuntata() {
        let mut app = MacDirViewsApp::new();
        app.junk.phase = JunkPhase::Results;
        app.request_junk_clean();
        assert_eq!(app.junk.phase, JunkPhase::Results);
        app.junk.rows.push(JunkRow {
            item: JunkItem { path: PathBuf::from("/x"), category: crate::scanner::junk::JunkCategory::UserCache, size: 1 },
            selected: true,
        });
        app.request_junk_clean();
        assert_eq!(app.junk.phase, JunkPhase::Confirming);
        app.cancel_junk_confirm();
        assert_eq!(app.junk.phase, JunkPhase::Results);
    }

    #[test]
    fn non_si_apre_durante_una_scansione() {
        let app = MacDirViewsApp::new();
        app.scanning.store(true, Ordering::Release);
        assert!(!app.can_open_junk());
    }
}
