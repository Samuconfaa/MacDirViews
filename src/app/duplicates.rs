//! Stato e azioni del Duplicate Finder: ricerca e pulizia girano in thread, la UI ritira i risultati.

use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::app::junk::CleanReport;
use crate::app::MacDirViewsApp;
use crate::scanner::duplicates::{find_duplicates, DuplicateGroup, DuplicateOptions, DuplicateProgress, DuplicateReport};
use crate::strings;
use crate::system::deletion::{delete_path, DeleteMode};

type SearchSlot = Arc<Mutex<Option<Result<DuplicateReport, String>>>>;

pub const DEFAULT_MIN_SIZE_MB: u32 = 1;
const MB: u64 = 1024 * 1024;

pub struct DuplicateRow {
    pub path: PathBuf,
    pub modified: u64,
    pub selected: bool,
}

pub struct GroupRow {
    pub size: u64,
    pub rows: Vec<DuplicateRow>,
}

impl GroupRow {
    fn from_group(group: DuplicateGroup) -> Self {
        Self {
            size: group.size,
            rows: group
                .files
                .into_iter()
                .map(|file| DuplicateRow { path: file.path, modified: file.modified, selected: false })
                .collect(),
        }
    }

    pub fn selected_count(&self) -> usize {
        self.rows.iter().filter(|row| row.selected).count()
    }

    /// Vero se spuntare un'altra copia le selezionerebbe tutte: almeno una deve restare.
    pub fn is_last_kept(&self) -> bool {
        self.selected_count() + 1 >= self.rows.len()
    }

    /// Vincolo di sicurezza: almeno una copia non selezionata.
    pub fn keeps_one(&self) -> bool {
        self.selected_count() < self.rows.len()
    }

    /// Regola "tieni il più recente": spunta tutte le copie tranne quella modificata per ultima
    /// (a parità di data, la prima per percorso).
    pub fn keep_newest(&mut self) {
        let newest = self
            .rows
            .iter()
            .enumerate()
            .max_by_key(|(index, row)| (row.modified, std::cmp::Reverse(*index)))
            .map(|(index, _)| index);
        for (index, row) in self.rows.iter_mut().enumerate() {
            row.selected = Some(index) != newest;
        }
    }
}

/// Fase mostrata dal dialog; ogni valore è uno stato esplicito, non dedotto da più flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DuplicatesPhase {
    #[default]
    Closed,
    Setup,
    Searching,
    Results,
    Confirming,
    Cleaning,
    Done,
}

pub struct DuplicatesState {
    pub phase: DuplicatesPhase,
    pub min_size_mb: u32,
    pub include_hidden: bool,
    pub groups: Vec<GroupRow>,
    pub unreadable: usize,
    pub error: Option<String>,
    pub cancelled: bool,
    pub report: Option<CleanReport>,
    pub progress: Arc<DuplicateProgress>,
    pub cancel_flag: Arc<AtomicBool>,
    pub cleaned_count: Arc<AtomicUsize>,
    pub to_clean: usize,
    search_result: SearchSlot,
    clean_result: Arc<Mutex<Option<CleanReport>>>,
}

impl DuplicatesState {
    pub fn new() -> Self {
        Self {
            phase: DuplicatesPhase::Closed,
            min_size_mb: DEFAULT_MIN_SIZE_MB,
            include_hidden: false,
            groups: Vec::new(),
            unreadable: 0,
            error: None,
            cancelled: false,
            report: None,
            progress: Arc::new(DuplicateProgress::default()),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            cleaned_count: Arc::new(AtomicUsize::new(0)),
            to_clean: 0,
            search_result: Arc::new(Mutex::new(None)),
            clean_result: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.phase, DuplicatesPhase::Searching | DuplicatesPhase::Cleaning)
    }

    pub fn selected_count(&self) -> usize {
        self.groups.iter().map(GroupRow::selected_count).sum()
    }

    pub fn selected_total(&self) -> u64 {
        self.groups.iter().map(|group| group.size * group.selected_count() as u64).sum()
    }

    pub fn reclaimable_total(&self) -> u64 {
        self.groups.iter().map(|group| group.size * (group.rows.len() as u64 - 1)).sum()
    }

    /// Si può eliminare solo se c'è una selezione e ogni gruppo conserva almeno una copia.
    pub fn can_clean(&self) -> bool {
        self.selected_count() > 0 && self.groups.iter().all(GroupRow::keeps_one)
    }
}

impl Default for DuplicatesState {
    fn default() -> Self {
        Self::new()
    }
}

/// Copie da spostare in un gruppo, con quelle da conservare (ricontrollate nel thread).
struct CleanTarget {
    keepers: Vec<PathBuf>,
    victims: Vec<(PathBuf, u64)>,
}

impl MacDirViewsApp {
    pub fn can_open_duplicates(&self) -> bool {
        self.scan_finished
            && self.scan_root.is_some()
            && !self.is_scanning()
            && !self.is_deleting()
            && !self.junk.is_busy()
            && !self.duplicates.is_busy()
    }

    pub fn open_duplicates(&mut self) {
        if !self.can_open_duplicates() {
            return;
        }
        self.duplicates.phase = DuplicatesPhase::Setup;
        self.duplicates.groups.clear();
        self.duplicates.error = None;
        self.duplicates.report = None;
    }

    /// Avvia la ricerca nella radice dell'ultima scansione con i parametri scelti nel dialog.
    pub fn start_duplicate_search(&mut self) {
        let (DuplicatesPhase::Setup | DuplicatesPhase::Results | DuplicatesPhase::Done) = self.duplicates.phase else {
            return;
        };
        let Some(root) = self.scan_root.clone() else { return };
        let options = DuplicateOptions {
            min_size: u64::from(self.duplicates.min_size_mb) * MB,
            include_hidden: self.duplicates.include_hidden,
        };
        self.duplicates.phase = DuplicatesPhase::Searching;
        self.duplicates.groups.clear();
        self.duplicates.error = None;
        self.duplicates.cancelled = false;
        self.duplicates.report = None;
        self.duplicates.cancel_flag.store(false, Ordering::Release);
        let cancel = self.duplicates.cancel_flag.clone();
        let progress = self.duplicates.progress.clone();
        let slot = self.duplicates.search_result.clone();
        let ctx = self.repaint_ctx.clone();
        std::thread::spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| find_duplicates(&root, options, &cancel, &progress)))
                .map_err(|_| strings::ERR_DUPLICATES_PANIC.to_string());
            *slot.lock() = Some(result);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub fn stop_duplicate_search(&mut self) {
        self.duplicates.cancel_flag.store(true, Ordering::Release);
    }

    pub fn close_duplicates(&mut self) {
        if self.duplicates.phase == DuplicatesPhase::Searching {
            self.stop_duplicate_search();
        }
        if self.duplicates.phase != DuplicatesPhase::Cleaning {
            self.duplicates.phase = DuplicatesPhase::Closed;
        }
    }

    /// Applica "tieni il più recente" a ogni gruppo.
    pub fn keep_newest_everywhere(&mut self) {
        self.duplicates.groups.iter_mut().for_each(GroupRow::keep_newest);
    }

    pub fn request_duplicates_clean(&mut self) {
        if self.duplicates.phase == DuplicatesPhase::Results && self.duplicates.can_clean() {
            self.duplicates.phase = DuplicatesPhase::Confirming;
        }
    }

    pub fn cancel_duplicates_confirm(&mut self) {
        if self.duplicates.phase == DuplicatesPhase::Confirming {
            self.duplicates.phase = DuplicatesPhase::Results;
        }
    }

    /// Sposta nel Cestino le copie spuntate. Mai eliminazione definitiva; per ogni gruppo si
    /// ricontrolla nel thread che una copia da tenere esista ancora.
    pub fn confirm_duplicates_clean(&mut self) {
        if self.duplicates.phase != DuplicatesPhase::Confirming || !self.duplicates.can_clean() {
            return;
        }
        let targets: Vec<CleanTarget> = self
            .duplicates
            .groups
            .iter()
            .filter(|group| group.selected_count() > 0)
            .map(|group| CleanTarget {
                keepers: group.rows.iter().filter(|row| !row.selected).map(|row| row.path.clone()).collect(),
                victims: group.rows.iter().filter(|row| row.selected).map(|row| (row.path.clone(), group.size)).collect(),
            })
            .collect();
        self.duplicates.phase = DuplicatesPhase::Cleaning;
        self.duplicates.to_clean = targets.iter().map(|target| target.victims.len()).sum();
        self.duplicates.cleaned_count.store(0, Ordering::Release);
        self.error_message = None;
        let progress = self.duplicates.cleaned_count.clone();
        let slot = self.duplicates.clean_result.clone();
        let ctx = self.repaint_ctx.clone();
        std::thread::spawn(move || {
            let mut report = CleanReport { freed: 0, moved: Vec::new(), failed: Vec::new() };
            for target in targets {
                let keeper_exists = target.keepers.iter().any(|path| fs::symlink_metadata(path).is_ok());
                for (path, size) in target.victims {
                    if keeper_exists {
                        let outcome = catch_unwind(AssertUnwindSafe(|| delete_path(&path, DeleteMode::Trash)))
                            .unwrap_or_else(|_| Err(strings::ERR_DELETE_PANIC.to_string()));
                        match outcome {
                            Ok(_) => {
                                report.freed += size;
                                report.moved.push(path);
                            }
                            Err(message) => report.failed.push((path, message)),
                        }
                    } else {
                        report.failed.push((path, strings::ERR_DUPLICATES_NO_KEEPER.to_string()));
                    }
                    progress.fetch_add(1, Ordering::AcqRel);
                    if let Some(ctx) = &ctx {
                        ctx.request_repaint();
                    }
                }
            }
            *slot.lock() = Some(report);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    /// Ritira ricerca e pulizia terminate. Va chiamata a ogni frame.
    pub fn collect_duplicates_results(&mut self) {
        let searched = self.duplicates.search_result.lock().take();
        if let Some(result) = searched {
            self.duplicates.cancelled = self.duplicates.cancel_flag.load(Ordering::Acquire);
            if self.duplicates.phase == DuplicatesPhase::Searching {
                match result {
                    Ok(report) => {
                        self.duplicates.unreadable = report.unreadable;
                        self.duplicates.groups = report.groups.into_iter().map(GroupRow::from_group).collect();
                        self.duplicates.error = None;
                    }
                    Err(message) => {
                        eprintln!("{message}");
                        self.duplicates.error = Some(message);
                    }
                }
                self.duplicates.phase = DuplicatesPhase::Results;
            }
        }
        let cleaned = self.duplicates.clean_result.lock().take();
        if let Some(report) = cleaned {
            for (path, message) in &report.failed {
                eprintln!("{}: {message}", path.display());
            }
            self.status = strings::duplicates_cleaned(report.moved.len(), &crate::utils::format::fmt_size(report.freed));
            if let Some(root) = self.scan_root.clone() {
                self.refresh_disk_usage(root);
            }
            for group in &mut self.duplicates.groups {
                group.rows.retain(|row| !report.moved.contains(&row.path));
                group.rows.iter_mut().for_each(|row| row.selected = false);
            }
            self.duplicates.groups.retain(|group| group.rows.len() > 1);
            self.duplicates.report = Some(report);
            self.duplicates.phase = DuplicatesPhase::Done;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(modified: &[u64]) -> GroupRow {
        GroupRow {
            size: 10,
            rows: modified
                .iter()
                .enumerate()
                .map(|(i, &modified)| DuplicateRow { path: PathBuf::from(format!("/f{i}")), modified, selected: false })
                .collect(),
        }
    }

    #[test]
    fn tieni_il_piu_recente_lascia_una_copia() {
        let mut g = group(&[5, 9, 7]);
        g.keep_newest();
        let kept: Vec<bool> = g.rows.iter().map(|r| !r.selected).collect();
        assert_eq!(kept, [false, true, false]);
        assert!(g.keeps_one());
    }

    #[test]
    fn a_parita_di_data_si_tiene_la_prima() {
        let mut g = group(&[4, 4, 4]);
        g.keep_newest();
        let kept: Vec<bool> = g.rows.iter().map(|r| !r.selected).collect();
        assert_eq!(kept, [true, false, false]);
    }

    #[test]
    fn ultima_copia_non_selezionabile() {
        let mut g = group(&[1, 2, 3]);
        g.rows[0].selected = true;
        assert!(!g.is_last_kept());
        g.rows[1].selected = true;
        assert!(g.is_last_kept());
    }

    #[test]
    fn non_si_pulisce_se_un_gruppo_e_tutto_selezionato() {
        let mut state = DuplicatesState::new();
        state.groups = vec![group(&[1, 2]), group(&[3, 4])];
        assert!(!state.can_clean(), "nessuna selezione");
        state.groups[0].rows[0].selected = true;
        assert!(state.can_clean());
        state.groups[1].rows.iter_mut().for_each(|r| r.selected = true);
        assert!(!state.can_clean(), "il secondo gruppo non tiene nessuna copia");
        assert_eq!(state.reclaimable_total(), 20);
    }

    #[test]
    fn richiede_una_scansione_completata() {
        let mut app = MacDirViewsApp::new();
        assert!(!app.can_open_duplicates());
        app.scan_finished = true;
        app.scan_root = Some(PathBuf::from("/tmp"));
        assert!(app.can_open_duplicates());
        app.duplicates.phase = DuplicatesPhase::Searching;
        assert!(!app.can_open_duplicates());
    }
}
