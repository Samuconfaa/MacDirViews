//! Osservatore del filesystem per la sincronizzazione live: raccoglie gli eventi di `notify`,
//! li aggrega (debounce) e allinea l'albero toccando solo le cartelle coinvolte. Se il
//! sistema non permette di osservare la radice, ripiega sul polling della cartella in vista.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{unbounded, Receiver, RecvTimeoutError};
use notify::{RecursiveMode, Watcher};
use parking_lot::Mutex;

use crate::scanner::sync::{sync_dirs, SyncReport, MAX_DIRS_PER_CYCLE};
use crate::scanner::tree::DirTree;

/// Silenzio richiesto prima di applicare un gruppo di eventi.
const DEBOUNCE: Duration = Duration::from_millis(300);
/// Attesa massima sotto un flusso continuo di eventi (es. `cargo build`).
const MAX_WAIT: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(50);

/// Percorsi di sistema rumorosi che non interessano mai (cache, volumi temporanei).
const NOISY_PREFIXES: &[&str] = &["/dev", "/private/var/folders", "/private/var/db", "/private/var/vm"];

pub fn is_watch_noise(path: &Path) -> bool {
    NOISY_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
}

/// Cartella da rileggere per un evento su `path`: quella che lo contiene.
fn dir_to_sync(path: &Path) -> Option<PathBuf> {
    if is_watch_noise(path) {
        return None;
    }
    path.parent().map(Path::to_path_buf)
}

/// Riporta un percorso canonico di `notify` (es. `/private/tmp`) a quello scelto dall'utente (`/tmp`).
fn to_user_path(path: &Path, canonical_root: &Path, root: &Path) -> PathBuf {
    match path.strip_prefix(canonical_root) {
        Ok(relative) => root.join(relative),
        Err(_) => path.to_path_buf(),
    }
}

/// Osservatore attivo. Alla distruzione si ferma e attende il suo thread: dopo il `drop`
/// non scrive più nell'albero.
pub struct LiveWatcher {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    _watcher: Option<notify::RecommendedWatcher>,
    /// Vero se l'osservazione nativa non è partita e si usa il polling.
    pub polling: bool,
    /// Motivo del ripiego sul polling, da mostrare all'utente.
    pub fallback_reason: Option<String>,
}

impl Drop for LiveWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Avvia l'osservazione di `root`. `focus` è la cartella in vista (usata solo dal polling);
/// `report` accumula i cambiamenti e `wake` sveglia la UI quando ce ne sono.
pub fn start(
    root: PathBuf,
    focus: Arc<Mutex<PathBuf>>,
    tree: Arc<Mutex<DirTree>>,
    report: Arc<Mutex<SyncReport>>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> LiveWatcher {
    let (tx, rx) = unbounded::<Vec<PathBuf>>();
    let canonical_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let handler_root = (canonical_root.clone(), root.clone());
    let native = notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
        Ok(event) => {
            let paths = event.paths.iter().map(|p| to_user_path(p, &handler_root.0, &handler_root.1)).collect();
            let _ = tx.send(paths);
        }
        Err(e) => eprintln!("Errore dell'osservatore del filesystem: {e}"),
    })
    .and_then(|mut watcher| watcher.watch(&canonical_root, RecursiveMode::Recursive).map(|()| watcher));

    let (watcher, fallback_reason) = match native {
        Ok(watcher) => (Some(watcher), None),
        Err(e) => {
            eprintln!("Osservatore nativo non disponibile, uso il polling: {e}");
            (None, Some(e.to_string()))
        }
    };
    let polling = watcher.is_none();
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let stop = stop.clone();
        std::thread::spawn(move || run(&stop, &rx, polling, &focus, &tree, &report, &*wake))
    };
    LiveWatcher { stop, thread: Some(thread), _watcher: watcher, polling, fallback_reason }
}

fn focus_dirs(focus: &Mutex<PathBuf>) -> Vec<PathBuf> {
    let focus = focus.lock().clone();
    let mut dirs = vec![focus.clone()];
    if let Ok(entries) = std::fs::read_dir(&focus) {
        dirs.extend(entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()));
    }
    dirs
}

fn run(
    stop: &AtomicBool,
    rx: &Receiver<Vec<PathBuf>>,
    polling: bool,
    focus: &Mutex<PathBuf>,
    tree: &Mutex<DirTree>,
    report: &Mutex<SyncReport>,
    wake: &(dyn Fn() + Send + Sync),
) {
    let mut pending: HashSet<PathBuf> = HashSet::new();
    let (mut first, mut last) = (Instant::now(), Instant::now());
    let mut last_poll = Instant::now();
    let mut carry = false;
    while !stop.load(Ordering::Acquire) {
        match rx.recv_timeout(TICK) {
            Ok(paths) => {
                if pending.is_empty() {
                    first = Instant::now();
                }
                last = Instant::now();
                pending.extend(paths.iter().filter_map(|p| dir_to_sync(p)));
            }
            Err(RecvTimeoutError::Timeout) => {}
            // Con il polling il canale non riceve mai nulla e il mittente è già stato rilasciato.
            Err(RecvTimeoutError::Disconnected) => {
                if !polling {
                    return;
                }
                std::thread::sleep(TICK);
            }
        }
        let mut due = carry || (!pending.is_empty() && (last.elapsed() >= DEBOUNCE || first.elapsed() >= MAX_WAIT));
        if polling && last_poll.elapsed() >= POLL_INTERVAL {
            last_poll = Instant::now();
            pending.extend(focus_dirs(focus));
            due = true;
        }
        if !due || pending.is_empty() || stop.load(Ordering::Acquire) {
            carry = false;
            continue;
        }
        let dirs: Vec<PathBuf> = pending.drain().collect();
        let (changes, leftover) = sync_dirs(tree, dirs, MAX_DIRS_PER_CYCLE);
        carry = !leftover.is_empty();
        pending.extend(leftover);
        if changes.changed {
            report.lock().merge(changes);
            wake();
        }
    }
}
