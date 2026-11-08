pub mod actions;
pub mod block;
pub mod squarify;
pub mod ui;
pub mod update;

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;

use crate::app::block::TreemapItem;
use crate::scanner::tree::{DirTree, ROOT_ID};
use crate::scanner::walker::ScanSummary;
use crate::strings;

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

    /// Copia locale dei dati da disegnare: aggiornata da `refresh()`, mai il lock dell'albero.
    pub items: Vec<TreemapItem>,
    pub total_size: u64,
    pub selected: Option<Selection>,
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
            items: Vec::new(),
            total_size: 0,
            selected: None,
        }
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(std::sync::atomic::Ordering::Acquire)
    }

    /// L'elemento della treemap corrispondente alla selezione, se ancora presente.
    pub fn selected_item(&self) -> Option<&TreemapItem> {
        match self.selected? {
            Selection::Node(id) => self.items.iter().find(|item| item.id == Some(id)),
            Selection::Others => self.items.iter().find(|item| item.id.is_none()),
        }
    }
}

impl Default for MacDirViewsApp {
    fn default() -> Self {
        Self::new()
    }
}

/// Il nodo mostrato dalla treemap. In it-03 diventerà la cartella corrente di navigazione.
pub const VIEW_ROOT: u32 = ROOT_ID;
