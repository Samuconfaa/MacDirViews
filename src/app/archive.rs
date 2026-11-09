//! Export, archivio delle scansioni e confronto: tutto il lavoro su disco gira in thread e la UI
//! ritira i risultati a ogni frame.

use std::fs::{self, File};
use std::io::BufWriter;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::app::filter::now_secs;
use crate::app::MacDirViewsApp;
use crate::scanner::cache::{self, ScanMeta};
use crate::scanner::compare::{compare, ChangeKind, Comparison};
use crate::scanner::export::{write_changes_csv, write_tree, ExportFormat};
use crate::scanner::tree::{DirTree, ROOT_ID};
use crate::strings;
use crate::utils::format::fmt_date;

type Slot<T> = Arc<Mutex<Option<T>>>;

/// Una scansione scelta per il confronto.
#[derive(Debug, Clone)]
pub enum Source {
    Current,
    Archived(ScanMeta),
}

impl Source {
    pub fn label(&self) -> String {
        match self {
            Self::Current => strings::CMP_CURRENT.to_string(),
            Self::Archived(meta) => strings::cmp_source_label(&fmt_date(meta.created), meta.nodes),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComparePhase {
    #[default]
    Closed,
    Choose,
    Computing,
    Result,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChangeFilter {
    #[default]
    All,
    Kind(ChangeKind),
}

#[derive(Default)]
pub struct CompareState {
    pub phase: ComparePhase,
    pub sources: Vec<Source>,
    pub before: usize,
    pub after: usize,
    pub result: Option<Comparison>,
    pub error: Option<String>,
    pub filter: ChangeFilter,
    slot: Slot<Result<Comparison, String>>,
}

pub struct ArchiveState {
    /// Data di creazione e numero di nodi, se i dati mostrati vengono dalla cache.
    pub from_cache: Option<(u64, usize)>,
    /// Quando è finita la scansione mostrata (secondi Unix).
    pub current_created: Option<u64>,
    pub exporting: Arc<AtomicBool>,
    pub compare: CompareState,
    dir: Option<PathBuf>,
    load_started: bool,
    export_slot: Slot<Result<String, String>>,
    save_slot: Slot<Result<(), String>>,
    load_slot: Slot<Result<(ScanMeta, DirTree), String>>,
}

impl ArchiveState {
    pub fn new() -> Self {
        Self {
            from_cache: None,
            current_created: None,
            exporting: Arc::new(AtomicBool::new(false)),
            compare: CompareState::default(),
            dir: cache::archive_dir(),
            load_started: false,
            export_slot: Arc::new(Mutex::new(None)),
            save_slot: Arc::new(Mutex::new(None)),
            load_slot: Arc::new(Mutex::new(None)),
        }
    }

    /// Stato con archivio in una cartella scelta (test).
    pub fn with_dir(dir: PathBuf) -> Self {
        Self { dir: Some(dir), ..Self::new() }
    }
}

impl Default for ArchiveState {
    fn default() -> Self {
        Self::new()
    }
}

fn guarded<T>(job: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(job)).unwrap_or_else(|_| Err(strings::ERR_SCAN_PANIC.to_string()))
}

fn write_file(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<usize>) -> Result<usize, String> {
    let result = File::create(path).and_then(|file| write(&mut BufWriter::new(file)));
    result.map_err(|error| {
        let _ = fs::remove_file(path);
        error.to_string()
    })
}

impl MacDirViewsApp {
    /// Al primo frame: riapre l'ultima scansione archiviata (in thread).
    pub fn init_archive_once(&mut self) {
        if self.archive.load_started {
            return;
        }
        self.archive.load_started = true;
        let Some(dir) = self.archive.dir.clone() else {
            return;
        };
        let slot = self.archive.load_slot.clone();
        std::thread::spawn(move || {
            let Some(path) = cache::newest_file(&dir) else {
                return;
            };
            let result = guarded(|| cache::load(&path).map_err(|error| error.to_string()));
            *slot.lock() = Some(result);
        });
    }

    fn install_cached_scan(&mut self, meta: &ScanMeta, tree: DirTree) {
        *self.tree.lock() = tree;
        self.path_input = meta.root.clone();
        self.scan_root = Some(PathBuf::from(&meta.root));
        self.current_dir = ROOT_ID;
        self.back_stack.clear();
        self.forward_stack.clear();
        self.expanded_tree_nodes.clear();
        self.analysis = None;
        self.last_analysis = None;
        self.skipped.clear();
        self.selected = None;
        self.scan_finished = false;
        self.archive.from_cache = Some((meta.created, meta.nodes));
        self.archive.current_created = Some(meta.created);
        self.refresh();
        self.status = strings::from_cache(&fmt_date(meta.created), meta.nodes);
    }

    /// Ritira i risultati dei thread di archivio. Va chiamata a ogni frame.
    pub fn collect_archive_results(&mut self) {
        let loaded = self.archive.load_slot.lock().take();
        if let Some(result) = loaded {
            match result {
                // Se nel frattempo l'utente ha avviato una scansione, i dati della cache non servono.
                Ok((meta, tree)) => {
                    if self.scan_root.is_none() && !self.is_scanning() {
                        self.install_cached_scan(&meta, tree);
                    }
                }
                Err(reason) => {
                    eprintln!("{}", strings::cache_ignored(&reason));
                    self.status = strings::cache_ignored(&reason);
                }
            }
        }
        if let Some(Err(reason)) = self.archive.save_slot.lock().take() {
            eprintln!("{}", strings::cache_not_saved(&reason));
            self.error_message = Some(strings::cache_not_saved(&reason));
        }
        if let Some(result) = self.archive.export_slot.lock().take() {
            match result {
                Ok(message) => self.status = message,
                Err(reason) => {
                    eprintln!("{reason}");
                    self.error_message = Some(reason);
                }
            }
        }
        self.collect_compare_result();
    }

    pub fn is_archive_busy(&self) -> bool {
        self.archive.exporting.load(Ordering::Acquire) || self.archive.compare.phase == ComparePhase::Computing
    }

    /// Salva la scansione appena completata nell'archivio (in thread).
    pub fn save_scan_to_archive(&mut self) {
        let created = now_secs();
        self.archive.current_created = Some(created);
        let Some(dir) = self.archive.dir.clone() else {
            return;
        };
        let tree = self.tree.lock().clone();
        let slot = self.archive.save_slot.clone();
        std::thread::spawn(move || {
            let result = guarded(|| cache::save_in(&dir, &tree, created).map(|_| ()).map_err(|error| error.to_string()));
            *slot.lock() = Some(result);
        });
    }

    pub fn can_export(&self) -> bool {
        self.scan_root.is_some() && !self.is_scanning() && !self.archive.exporting.load(Ordering::Acquire)
    }

    /// Chiede dove salvare ed esporta l'intera scansione in un thread.
    pub fn export_scan(&mut self, format: ExportFormat) {
        if !self.can_export() {
            return;
        }
        let name = format!("scansione.{}", format.extension());
        let Some(path) =
            rfd::FileDialog::new().set_title(strings::EXPORT_TITLE).set_file_name(name).save_file()
        else {
            return;
        };
        self.export_scan_to(path, format);
    }

    pub fn export_scan_to(&mut self, path: PathBuf, format: ExportFormat) {
        let created = self.archive.current_created.unwrap_or_else(now_secs);
        let tree = self.tree.lock().clone();
        self.archive.exporting.store(true, Ordering::Release);
        self.error_message = None;
        let (slot, exporting) = (self.archive.export_slot.clone(), self.archive.exporting.clone());
        std::thread::spawn(move || {
            let result = guarded(|| {
                write_file(&path, |out| write_tree(&tree, created, format, out))
                    .map(|count| strings::exported(count, &path.display().to_string()))
            })
            .map_err(|reason| strings::export_failed(&reason));
            *slot.lock() = Some(result);
            exporting.store(false, Ordering::Release);
        });
    }

    /// Apre il dialog di confronto con le scansioni della stessa cartella.
    pub fn open_compare(&mut self) {
        let Some(root) = self.scan_root.as_ref().map(|root| root.to_string_lossy().into_owned()) else {
            return;
        };
        let mut sources = Vec::new();
        if self.scan_finished {
            sources.push(Source::Current);
        }
        if let Some(dir) = &self.archive.dir {
            let archived = cache::list_in(dir).into_iter().filter(|meta| meta.root == root);
            // La scansione appena terminata è già in archivio: la voce "corrente" la rappresenta.
            let skip_newest = usize::from(self.scan_finished);
            sources.extend(archived.skip(skip_newest).map(Source::Archived));
        }
        let compare = &mut self.archive.compare;
        compare.after = 0;
        compare.before = usize::from(sources.len() > 1);
        compare.sources = sources;
        compare.result = None;
        compare.error = None;
        compare.filter = ChangeFilter::default();
        compare.phase = ComparePhase::Choose;
    }

    pub fn close_compare(&mut self) {
        if self.archive.compare.phase != ComparePhase::Computing {
            self.archive.compare.phase = ComparePhase::Closed;
        }
    }

    pub fn run_compare(&mut self) {
        let state = &self.archive.compare;
        let (Some(before), Some(after)) = (state.sources.get(state.before), state.sources.get(state.after)) else {
            return;
        };
        if state.before == state.after {
            self.archive.compare.error = Some(strings::CMP_SAME.to_string());
            return;
        }
        let current = self.tree.lock().clone();
        let load = move |source: Source, current: &DirTree| -> Result<DirTree, String> {
            match source {
                Source::Current => Ok(current.clone()),
                Source::Archived(meta) => {
                    cache::load(&meta.path).map(|(_, tree)| tree).map_err(|error| error.to_string())
                }
            }
        };
        let (before, after) = (before.clone(), after.clone());
        let slot = self.archive.compare.slot.clone();
        self.archive.compare.phase = ComparePhase::Computing;
        self.archive.compare.error = None;
        std::thread::spawn(move || {
            let result = guarded(|| {
                let old = load(before, &current)?;
                let new = load(after, &current)?;
                Ok(compare(&old, &new))
            })
            .map_err(|reason| strings::cmp_load_failed(&reason));
            *slot.lock() = Some(result);
        });
    }

    fn collect_compare_result(&mut self) {
        let Some(result) = self.archive.compare.slot.lock().take() else {
            return;
        };
        let state = &mut self.archive.compare;
        if state.phase != ComparePhase::Computing {
            return;
        }
        match result {
            Ok(comparison) => {
                state.result = Some(comparison);
                state.phase = ComparePhase::Result;
            }
            Err(message) => {
                eprintln!("{message}");
                state.error = Some(message);
                state.phase = ComparePhase::Choose;
            }
        }
    }

    pub fn export_changes(&mut self) {
        let Some(comparison) = &self.archive.compare.result else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(strings::EXPORT_CHANGES_TITLE)
            .set_file_name("differenze.csv")
            .save_file()
        else {
            return;
        };
        let changes = comparison.changes.clone();
        let message = write_file(&path, |out| write_changes_csv(&changes, out).map(|()| changes.len()))
            .map(|count| strings::changes_exported(count, &path.display().to_string()))
            .map_err(|reason| strings::export_failed(&reason));
        match message {
            Ok(text) => self.status = text,
            Err(text) => {
                eprintln!("{text}");
                self.archive.compare.error = Some(text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::tree::DirNode;
    use std::time::{Duration, Instant};

    fn small_tree(root: &str, size: u64) -> DirTree {
        let mut tree = DirTree::new_root(root.to_string(), 0);
        tree.insert(1, DirNode::new("a".to_string(), 0, true, 0));
        tree.insert(2, DirNode::new("f".to_string(), 1, false, size));
        tree
    }

    fn wait_for(app: &mut MacDirViewsApp, done: impl Fn(&MacDirViewsApp) -> bool) {
        let start = Instant::now();
        while !done(app) {
            assert!(start.elapsed() < Duration::from_secs(5), "timeout");
            std::thread::sleep(Duration::from_millis(10));
            app.collect_archive_results();
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdv-archive-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn all_avvio_riapre_l_ultima_scansione_dalla_cache() {
        let dir = temp_dir("avvio");
        cache::save_in(&dir, &small_tree("/r", 500), 1_000).unwrap();
        let mut app = MacDirViewsApp::new();
        app.archive = ArchiveState::with_dir(dir.clone());
        app.init_archive_once();
        wait_for(&mut app, |app| app.scan_root.is_some());
        assert_eq!(app.archive.from_cache, Some((1_000, 3)));
        assert_eq!(app.total_size, 500);
        assert!(!app.scan_finished);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn una_cache_corrotta_e_segnalata_senza_crash() {
        let dir = temp_dir("corrotta");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("0000000000000000-5.scan"), "MDVSCAN 9\n").unwrap();
        let mut app = MacDirViewsApp::new();
        app.archive = ArchiveState::with_dir(dir.clone());
        app.init_archive_once();
        wait_for(&mut app, |app| app.status.starts_with("Cache ignorata"));
        assert!(app.scan_root.is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn il_confronto_usa_corrente_e_archivio() {
        let dir = temp_dir("confronto");
        cache::save_in(&dir, &small_tree("/r", 100), 10).unwrap();
        let mut app = MacDirViewsApp::new();
        app.archive = ArchiveState::with_dir(dir.clone());
        *app.tree.lock() = small_tree("/r", 160);
        app.scan_root = Some(PathBuf::from("/r"));
        app.scan_finished = true;
        app.open_compare();
        // Con la scansione corrente, la più recente in archivio è saltata (la rappresenta la corrente).
        assert_eq!(app.archive.compare.sources.len(), 1);
        cache::save_in(&dir, &small_tree("/r", 160), 20).unwrap();
        app.open_compare();
        assert_eq!(app.archive.compare.sources.len(), 2);
        app.run_compare();
        wait_for(&mut app, |app| app.archive.compare.phase == ComparePhase::Result);
        let result = app.archive.compare.result.clone().unwrap();
        assert_eq!(result.changes.len(), 1);
        assert_eq!(result.changes[0].delta(), 60);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn i_dati_da_cache_non_si_possono_eliminare() {
        use crate::app::Selection;
        let mut app = MacDirViewsApp::new();
        let home = std::env::temp_dir().join("mdv-cache-delete-test");
        *app.tree.lock() = small_tree(&home.to_string_lossy(), 1);
        app.scan_root = Some(home);
        app.current_dir = ROOT_ID;
        app.refresh();
        app.selected = Some(Selection::Node(1));
        let before = app.can_delete_selected();
        app.archive.from_cache = Some((1, 3));
        assert!(!app.can_delete_selected());
        assert!(before, "senza cache la stessa selezione si può eliminare");
    }

    #[test]
    fn stessa_scansione_due_volte_e_rifiutata() {
        let mut app = MacDirViewsApp::new();
        app.archive.compare.sources = vec![Source::Current, Source::Current];
        app.archive.compare.before = 1;
        app.archive.compare.after = 1;
        app.archive.compare.phase = ComparePhase::Choose;
        app.run_compare();
        assert_eq!(app.archive.compare.phase, ComparePhase::Choose);
        assert!(app.archive.compare.error.is_some());
    }

    #[test]
    fn l_export_scrive_il_file_e_un_percorso_impossibile_da_errore() {
        let dir = temp_dir("export");
        fs::create_dir_all(&dir).unwrap();
        let mut app = MacDirViewsApp::new();
        app.archive = ArchiveState::with_dir(dir.join("archivio"));
        *app.tree.lock() = small_tree("/r", 1);
        app.scan_root = Some(PathBuf::from("/r"));
        app.export_scan_to(dir.join("out.csv"), ExportFormat::Csv);
        wait_for(&mut app, |app| app.status.starts_with("Esportati 3"));
        assert!(fs::read_to_string(dir.join("out.csv")).unwrap().starts_with("percorso,"));
        app.export_scan_to(dir.join("manca/out.json"), ExportFormat::Json);
        wait_for(&mut app, |app| app.error_message.is_some());
        let _ = fs::remove_dir_all(dir);
    }
}
