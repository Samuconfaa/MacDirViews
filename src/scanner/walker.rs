use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::fmt;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use crossbeam_channel::{unbounded, RecvTimeoutError, Sender};
use parking_lot::Mutex;

use crate::constants::MAX_TOP_FILES;
use crate::scanner::tree::{DirNode, DirTree, ROOT_ID};
use crate::system::protection::is_scan_skipped;

/// Cartella non scansionata, con il motivo (permessi, percorso escluso, errore di lettura).
#[derive(Debug, Clone)]
pub struct SkippedDir {
    pub path: PathBuf,
    pub reason: String,
}

#[derive(Debug, Clone, Copy)]
pub struct TopFile {
    pub id: u32,
    pub size: u64,
}

/// Esito di una scansione. L'albero non è qui: `scan` lo scrive nel `Mutex<DirTree>` condiviso.
#[derive(Debug)]
pub struct ScanSummary {
    /// I file più grandi, dal maggiore al minore (al massimo `MAX_TOP_FILES`).
    pub top_files: Vec<TopFile>,
    pub skipped: Vec<SkippedDir>,
    pub file_count: u64,
    /// Vero se la scansione è stata interrotta: l'albero è parziale.
    pub cancelled: bool,
}

#[derive(Debug)]
pub enum ScanError {
    RootUnreadable { path: PathBuf, reason: String },
    NotADirectory(PathBuf),
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootUnreadable { path, reason } => {
                write!(f, "Impossibile leggere {}: {reason}", path.display())
            }
            Self::NotADirectory(path) => write!(f, "{} non è una cartella", path.display()),
        }
    }
}

impl std::error::Error for ScanError {}

struct DirTask {
    path: PathBuf,
    id: u32,
}

struct NodeInfo {
    id: u32,
    parent: u32,
    name: String,
    is_dir: bool,
    own_size: u64,
    mtime: Option<u64>,
}

enum Message {
    Nodes(Vec<NodeInfo>),
    Skipped(SkippedDir),
}

const SHARDS: usize = 64;

/// Insieme degli inode già contati, diviso in shard per ridurre la contesa tra i worker.
// Su Windows gli hard link non sono deduplicati dallo scanner (servirebbe aprire ogni file): campo inutilizzato.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) struct InodeSet {
    shards: Vec<Mutex<HashSet<(u64, u64)>>>,
}

impl InodeSet {
    pub(crate) fn new() -> Self {
        Self { shards: (0..SHARDS).map(|_| Mutex::new(HashSet::new())).collect() }
    }

    /// Vero se la coppia `(dev, ino)` non era ancora stata vista.
    #[cfg(unix)]
    fn insert(&self, dev: u64, ino: u64) -> bool {
        self.shards[(ino as usize) % SHARDS].lock().insert((dev, ino))
    }
}

/// Ogni quante voci di una cartella si controlla il flag di annullamento.
const CANCEL_CHECK_EVERY: usize = 256;

struct Shared<'a> {
    next_id: AtomicU32,
    pending_dirs: AtomicUsize,
    seen_inodes: InodeSet,
    cancel: &'a AtomicBool,
    files_counter: &'a AtomicU64,
}

/// Dimensione reale su disco (`blocks * 512`), come `du`. Un file con più hard link è contato
/// solo la prima volta; i file con `nlink == 1` non toccano mai l'insieme degli inode.
#[cfg(unix)]
pub(crate) fn file_size(metadata: &Metadata, seen: &InodeSet) -> u64 {
    use std::os::unix::fs::MetadataExt;
    if metadata.nlink() > 1 && !seen.insert(metadata.dev(), metadata.ino()) {
        return 0;
    }
    metadata.blocks() * 512
}

#[cfg(not(unix))]
pub(crate) fn file_size(metadata: &Metadata, _seen: &InodeSet) -> u64 {
    metadata.len()
}

#[cfg(unix)]
pub(crate) fn dir_size(metadata: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    metadata.blocks() * 512
}

#[cfg(not(unix))]
pub(crate) fn dir_size(_metadata: &Metadata) -> u64 {
    0
}

/// Data di modifica in secondi dall'epoca Unix, se il filesystem la fornisce.
pub(crate) fn mtime_secs(metadata: &Metadata) -> Option<u64> {
    let elapsed = metadata.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(elapsed.as_secs())
}

/// Scansiona `root` in parallelo, scrivendo i nodi nel `tree` condiviso man mano che arrivano
/// (la UI può leggerlo durante la scansione; il lock è tenuto solo per il batch di una cartella).
/// `cancel` interrompe la scansione (risultato parziale con `cancelled == true`);
/// `files_counter` viene incrementato per ogni file, per mostrare l'avanzamento.
pub fn scan(
    root: &Path,
    cancel: &AtomicBool,
    files_counter: &AtomicU64,
    tree: &Mutex<DirTree>,
) -> Result<ScanSummary, ScanError> {
    let root_metadata = fs::metadata(root).map_err(|e| ScanError::RootUnreadable {
        path: root.to_path_buf(),
        reason: e.to_string(),
    })?;
    if !root_metadata.is_dir() {
        return Err(ScanError::NotADirectory(root.to_path_buf()));
    }
    *tree.lock() = DirTree::new_root(root.to_string_lossy().into_owned(), dir_size(&root_metadata));

    let shared = Shared {
        next_id: AtomicU32::new(ROOT_ID + 1),
        pending_dirs: AtomicUsize::new(1),
        seen_inodes: InodeSet::new(),
        cancel,
        files_counter,
    };
    let (task_tx, task_rx) = unbounded::<DirTask>();
    let (msg_tx, msg_rx) = unbounded::<Message>();
    task_tx
        .send(DirTask { path: root.to_path_buf(), id: ROOT_ID })
        .expect("il canale dei task è vivo: il ricevitore è ancora in questo scope");

    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut skipped = Vec::new();
    let mut top_heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
    let mut file_count = 0u64;

    std::thread::scope(|scope| {
        for _ in 0..workers {
            let (task_tx, task_rx, msg_tx) = (task_tx.clone(), task_rx.clone(), msg_tx.clone());
            let shared = &shared;
            scope.spawn(move || worker(shared, &task_rx, &task_tx, &msg_tx));
        }
        drop(msg_tx);

        // Il ciclo termina quando tutti i worker hanno rilasciato il loro `msg_tx`.
        for message in msg_rx {
            match message {
                Message::Skipped(dir) => skipped.push(dir),
                Message::Nodes(infos) => {
                    let mut tree = tree.lock();
                    for info in infos {
                        if !info.is_dir {
                            file_count += 1;
                            if info.own_size > 0 {
                                top_heap.push(Reverse((info.own_size, info.id)));
                                if top_heap.len() > MAX_TOP_FILES {
                                    top_heap.pop();
                                }
                            }
                        }
                        let node = DirNode::new(info.name, info.parent, info.is_dir, info.own_size)
                            .with_mtime(info.mtime);
                        tree.insert(info.id, node);
                    }
                }
            }
        }
    });

    let mut top_files: Vec<TopFile> =
        top_heap.into_iter().map(|Reverse((size, id))| TopFile { id, size }).collect();
    top_files.sort_by(|a, b| b.size.cmp(&a.size).then(a.id.cmp(&b.id)));

    Ok(ScanSummary { top_files, skipped, file_count, cancelled: cancel.load(Ordering::Relaxed) })
}

fn worker(
    shared: &Shared,
    task_rx: &crossbeam_channel::Receiver<DirTask>,
    task_tx: &Sender<DirTask>,
    msg_tx: &Sender<Message>,
) {
    loop {
        if shared.cancel.load(Ordering::Relaxed) {
            return;
        }
        match task_rx.recv_timeout(Duration::from_millis(2)) {
            Ok(task) => {
                process_dir(&task, shared, task_tx, msg_tx);
                // Il decremento avviene dopo l'accodamento delle sottocartelle: il contatore
                // arriva a zero solo quando non resta più lavoro, né in coda né in corso.
                shared.pending_dirs.fetch_sub(1, Ordering::AcqRel);
            }
            Err(RecvTimeoutError::Timeout) => {
                if shared.pending_dirs.load(Ordering::Acquire) == 0 {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn process_dir(task: &DirTask, shared: &Shared, task_tx: &Sender<DirTask>, msg_tx: &Sender<Message>) {
    let skip = |reason: String| {
        let _ = msg_tx.send(Message::Skipped(SkippedDir { path: task.path.clone(), reason }));
    };
    let entries = match fs::read_dir(&task.path) {
        Ok(entries) => entries,
        Err(e) => return skip(e.to_string()),
    };

    let mut infos = Vec::new();
    let mut subdirs = Vec::new();
    for (index, entry) in entries.enumerate() {
        // Una cartella con milioni di voci non deve ritardare lo stop fino alla fine della lettura.
        if index % CANCEL_CHECK_EVERY == 0 && shared.cancel.load(Ordering::Relaxed) {
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                skip(e.to_string());
                continue;
            }
        };
        // `DirEntry::file_type` e `metadata` non seguono i symlink: un link è un file con la sua dimensione.
        let (file_type, metadata) = match (entry.file_type(), entry.metadata()) {
            (Ok(file_type), Ok(metadata)) => (file_type, metadata),
            (Err(e), _) | (_, Err(e)) => {
                let _ = msg_tx.send(Message::Skipped(SkippedDir {
                    path: entry.path(),
                    reason: e.to_string(),
                }));
                continue;
            }
        };
        let path = entry.path();
        let is_dir = file_type.is_dir();
        if is_dir && is_scan_skipped(&path) {
            let _ = msg_tx.send(Message::Skipped(SkippedDir {
                path,
                reason: "percorso di sistema escluso".to_string(),
            }));
            continue;
        }

        let id = shared.next_id.fetch_add(1, Ordering::Relaxed);
        let own_size = if is_dir {
            dir_size(&metadata)
        } else {
            shared.files_counter.fetch_add(1, Ordering::Relaxed);
            file_size(&metadata, &shared.seen_inodes)
        };
        infos.push(NodeInfo {
            id,
            parent: task.id,
            name: entry.file_name().to_string_lossy().into_owned(),
            is_dir,
            own_size,
            mtime: mtime_secs(&metadata),
        });
        if is_dir {
            subdirs.push(DirTask { path, id });
        }
    }

    // Il batch del padre parte prima di accodare i figli, così il collettore lo riceve sempre per primo.
    if msg_tx.send(Message::Nodes(infos)).is_err() {
        return;
    }
    for subdir in subdirs {
        shared.pending_dirs.fetch_add(1, Ordering::AcqRel);
        if task_tx.send(subdir).is_err() {
            shared.pending_dirs.fetch_sub(1, Ordering::AcqRel);
        }
    }
}
