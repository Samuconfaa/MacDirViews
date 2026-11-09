pub mod actions;
pub mod archive;
pub mod block;
pub mod duplicates;
pub mod filter;
pub mod junk;
pub mod squarify;
pub mod ui;
pub mod update;

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;

use std::collections::HashSet;

use crate::app::block::{TreeRow, TreemapItem};
use crate::app::filter::{Analysis, Filters};
use crate::scanner::tree::{DirTree, ROOT_ID};
use crate::scanner::sync::SyncReport;
use crate::scanner::walker::{ScanSummary, SkippedDir};
use crate::strings;
use crate::system::deletion::{DeleteMode, DeleteOutcome};
use crate::system::disk::DiskUsage;
use crate::system::protection::Volume;
use crate::system::watcher::LiveWatcher;

/// Risultato che il thread di scansione consegna alla UI (letto con `.take()` in `update`).
pub enum ScanOutcome {
    Finished(ScanSummary),
    Failed(String),
}

/// Elemento selezionato nella treemap. "altri" non è un nodo dell'albero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Selection {
    Node(u32),
    Others,
}

/// Eliminazione in attesa di conferma nel dialog.
#[derive(Debug, Clone)]
pub struct PendingDelete {
    pub id: u32,
    pub path: std::path::PathBuf,
    pub name: String,
    pub size: u64,
    pub items: usize,
    pub mode: DeleteMode,
    /// Casella "ho capito" del dialog, obbligatoria per l'eliminazione definitiva.
    pub acknowledged: bool,
}

/// Esito che il thread di eliminazione consegna alla UI.
pub struct DeleteResult {
    pub pending: PendingDelete,
    pub outcome: Result<DeleteOutcome, String>,
}

/// Capienza e volumi calcolati nel thread del disco, con il percorso a cui si riferiscono.
pub struct DiskResult {
    pub path: std::path::PathBuf,
    pub usage: Result<DiskUsage, String>,
    pub volumes: Vec<Volume>,
}

/// Modalità della vista centrale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Treemap,
    Tree,
    Split,
}

impl ViewMode {
    pub fn shows_treemap(self) -> bool {
        self != Self::Tree
    }

    pub fn shows_tree(self) -> bool {
        self != Self::Treemap
    }
}

/// Una cartella del percorso mostrato nel breadcrumb.
#[derive(Debug, Clone, PartialEq)]
pub struct BreadcrumbEntry {
    pub id: u32,
    pub name: String,
}

/// Stato dell'applicazione e controller: la UI legge i campi e chiama i metodi di `actions`.
pub struct MacDirViewsApp {
    pub path_input: String,
    pub scan_root: Option<std::path::PathBuf>,

    pub scanning: Arc<AtomicBool>,
    pub cancel_flag: Arc<AtomicBool>,
    pub files_counter: Arc<AtomicU64>,
    pub tree: Arc<Mutex<DirTree>>,
    pub scan_outcome: Arc<Mutex<Option<ScanOutcome>>>,
    pub scan_started: Option<Instant>,

    pub status: String,
    pub error_message: Option<String>,
    pub has_data: bool,
    pub is_empty: bool,
    /// Vero quando una scansione è terminata senza essere interrotta.
    pub scan_finished: bool,

    /// Cartella mostrata dalla treemap e cronologia di navigazione (id dei nodi, stabili per scansione).
    pub current_dir: u32,
    pub back_stack: Vec<u32>,
    pub forward_stack: Vec<u32>,
    pub breadcrumb: Vec<BreadcrumbEntry>,

    /// Copia locale dei dati da disegnare: aggiornata da `refresh()`, mai il lock dell'albero.
    pub items: Vec<TreemapItem>,
    pub total_size: u64,
    pub selected: Option<Selection>,

    pub view_mode: ViewMode,
    pub filters: Filters,
    /// Dimensioni efficaci e classifiche; `None` finché non servono (scansione senza filtri).
    pub analysis: Option<Analysis>,
    pub last_analysis: Option<Instant>,
    /// Vero se i filtri nascondono tutto il contenuto non vuoto della cartella corrente.
    pub no_filter_match: bool,
    pub expanded_tree_nodes: HashSet<u32>,
    pub tree_rows: Vec<TreeRow>,
    pub skipped: Vec<SkippedDir>,

    pub pending_delete: Option<PendingDelete>,
    pub deleting: Arc<AtomicBool>,
    pub delete_result: Arc<Mutex<Option<DeleteResult>>>,

    /// Percorso di cui si mostra la capienza; un risultato per un altro percorso è scartato.
    pub disk_target: std::path::PathBuf,
    pub disk_usage: Option<DiskUsage>,
    pub disk_error: Option<String>,
    pub volumes: Vec<Volume>,
    pub disk_result: Arc<Mutex<Option<DiskResult>>>,
    pub is_admin: bool,
    pub show_fda_guide: bool,

    /// Sincronizzazione live: attiva solo a scansione finita (vedi `start_live_sync`).
    pub live_watcher: Option<LiveWatcher>,
    pub sync_report: Arc<Mutex<SyncReport>>,
    /// Cartella in vista, letta dal polling di ripiego.
    pub watch_focus: Arc<Mutex<std::path::PathBuf>>,
    /// Contesto egui, per svegliare la UI dal thread dell'osservatore.
    pub repaint_ctx: Option<eframe::egui::Context>,

    pub junk: junk::JunkState,
    pub duplicates: duplicates::DuplicatesState,
    pub archive: archive::ArchiveState,
}

impl MacDirViewsApp {
    pub fn new() -> Self {
        Self {
            path_input: String::new(),
            scan_root: None,
            scanning: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            files_counter: Arc::new(AtomicU64::new(0)),
            tree: Arc::new(Mutex::new(DirTree::new_root(String::new(), 0))),
            scan_outcome: Arc::new(Mutex::new(None)),
            scan_started: None,
            status: strings::STATUS_READY.to_string(),
            error_message: None,
            has_data: false,
            is_empty: false,
            scan_finished: false,
            current_dir: ROOT_ID,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            breadcrumb: Vec::new(),
            items: Vec::new(),
            total_size: 0,
            selected: None,
            view_mode: ViewMode::default(),
            filters: Filters::default(),
            analysis: None,
            last_analysis: None,
            no_filter_match: false,
            expanded_tree_nodes: HashSet::new(),
            tree_rows: Vec::new(),
            skipped: Vec::new(),
            pending_delete: None,
            deleting: Arc::new(AtomicBool::new(false)),
            delete_result: Arc::new(Mutex::new(None)),
            disk_target: std::path::PathBuf::new(),
            disk_usage: None,
            disk_error: None,
            volumes: Vec::new(),
            disk_result: Arc::new(Mutex::new(None)),
            is_admin: crate::system::process::is_root(),
            show_fda_guide: false,
            live_watcher: None,
            sync_report: Arc::new(Mutex::new(SyncReport::default())),
            watch_focus: Arc::new(Mutex::new(std::path::PathBuf::new())),
            repaint_ctx: None,
            junk: junk::JunkState::new(),
            duplicates: duplicates::DuplicatesState::new(),
            archive: archive::ArchiveState::new(),
        }
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn is_deleting(&self) -> bool {
        self.deleting.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Nome e dimensione dell'elemento selezionato, dalla treemap o dall'albero.
    pub fn selected_info(&self) -> Option<(&str, u64)> {
        match self.selected? {
            Selection::Node(id) => self
                .items
                .iter()
                .find(|item| item.id == Some(id))
                .map(|item| (item.name.as_str(), item.size))
                .or_else(|| {
                    self.tree_rows.iter().find(|row| row.id == id).map(|row| (row.name.as_str(), row.size))
                }),
            Selection::Others => {
                self.items.iter().find(|item| item.id.is_none()).map(|item| (item.name.as_str(), item.size))
            }
        }
    }
}

impl Default for MacDirViewsApp {
    fn default() -> Self {
        Self::new()
    }
}

