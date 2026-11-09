use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use std::time::{Duration, Instant};

use macdirviews::scanner::sync::{sync_dirs, SyncReport, MAX_DIRS_PER_CYCLE};
use macdirviews::scanner::tree::{DirTree, ROOT_ID};
use macdirviews::scanner::walker;
use macdirviews::system::watcher;
use parking_lot::Mutex;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("macdirviews-sync-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn scan(root: &Path) -> Arc<Mutex<DirTree>> {
    let tree = Arc::new(Mutex::new(DirTree::new_root(String::new(), 0)));
    walker::scan(root, &AtomicBool::new(false), &AtomicU64::new(0), &tree).unwrap();
    tree
}

/// Dimensioni cumulative di ogni percorso raggiungibile, per confrontare due alberi.
fn snapshot(tree: &DirTree) -> Vec<(PathBuf, u64)> {
    let mut all: Vec<(PathBuf, u64)> =
        tree.subtree_ids(ROOT_ID).into_iter().map(|id| (tree.path_of(id), tree.node(id).size)).collect();
    all.sort();
    all
}

fn assert_same_as_fresh_scan(root: &Path, tree: &Mutex<DirTree>) {
    let fresh = scan(root);
    assert_eq!(snapshot(&tree.lock()), snapshot(&fresh.lock()));
}

#[test]
fn creazione_eliminazione_e_crescita_equivalgono_a_una_riscansione() {
    let root = temp_dir("equiv");
    fs::create_dir_all(root.join("a/b")).unwrap();
    fs::write(root.join("a/f1"), vec![1u8; 10_000]).unwrap();
    fs::write(root.join("a/b/f2"), vec![1u8; 5_000]).unwrap();
    let tree = scan(&root);

    fs::write(root.join("a/nuovo"), vec![1u8; 20_000]).unwrap();
    fs::remove_file(root.join("a/b/f2")).unwrap();
    fs::write(root.join("a/f1"), vec![1u8; 50_000]).unwrap();
    let dirs = vec![root.join("a"), root.join("a/b")];
    let (report, leftover) = sync_dirs(&tree, dirs, MAX_DIRS_PER_CYCLE);
    assert!(report.changed && leftover.is_empty());
    assert_same_as_fresh_scan(&root, &tree);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn una_cartella_nuova_con_contenuto_entra_per_intero() {
    let root = temp_dir("nuova");
    fs::write(root.join("f"), b"x").unwrap();
    let tree = scan(&root);

    fs::create_dir_all(root.join("n/m/o")).unwrap();
    fs::write(root.join("n/m/o/dato"), vec![1u8; 30_000]).unwrap();
    let (report, _) = sync_dirs(&tree, vec![root.clone()], MAX_DIRS_PER_CYCLE);
    assert!(report.changed);
    assert_same_as_fresh_scan(&root, &tree);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn una_cartella_eliminata_sparisce_e_una_seconda_sincronizzazione_non_cambia_nulla() {
    let root = temp_dir("elim");
    fs::create_dir_all(root.join("x/y")).unwrap();
    fs::write(root.join("x/y/dato"), vec![1u8; 9_000]).unwrap();
    let tree = scan(&root);

    fs::remove_dir_all(root.join("x")).unwrap();
    // Si segnala solo la cartella sparita: deve risalire al genitore da sé.
    let (report, _) = sync_dirs(&tree, vec![root.join("x/y")], MAX_DIRS_PER_CYCLE);
    assert!(report.changed && !report.removed.is_empty());
    assert_same_as_fresh_scan(&root, &tree);
    let (again, _) = sync_dirs(&tree, vec![root.clone()], MAX_DIRS_PER_CYCLE);
    assert!(!again.changed);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn il_tetto_per_ciclo_rimanda_il_resto() {
    let root = temp_dir("tetto");
    let tree = scan(&root);
    for i in 0..5 {
        fs::create_dir(root.join(format!("d{i}"))).unwrap();
    }
    let dirs: Vec<PathBuf> = vec![root.clone()];
    let (_, leftover) = sync_dirs(&tree, dirs, 3);
    // La radice e due delle cartelle nuove; le altre tre slittano.
    assert_eq!(leftover.len(), 3);
    let (_, leftover) = sync_dirs(&tree, leftover, 3);
    assert!(leftover.is_empty());
    assert_same_as_fresh_scan(&root, &tree);
    let _ = fs::remove_dir_all(&root);
}

fn wait_for(report: &Mutex<SyncReport>, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if report.lock().changed {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

#[test]
fn l_osservatore_aggiorna_l_albero_entro_un_paio_di_secondi() {
    let root = temp_dir("watch");
    fs::write(root.join("f"), b"x").unwrap();
    let tree = scan(&root);
    let report = Arc::new(Mutex::new(SyncReport::default()));
    let focus = Arc::new(Mutex::new(root.clone()));
    let live = watcher::start(root.clone(), focus, tree.clone(), report.clone(), Arc::new(|| {}));
    assert!(!live.polling);
    std::thread::sleep(Duration::from_millis(500));

    fs::write(root.join("creato"), vec![1u8; 40_000]).unwrap();
    assert!(wait_for(&report, Duration::from_secs(3)), "nessun cambiamento rilevato");
    assert_same_as_fresh_scan(&root, &tree);

    *report.lock() = SyncReport::default();
    fs::remove_file(root.join("creato")).unwrap();
    assert!(wait_for(&report, Duration::from_secs(3)), "eliminazione non rilevata");
    assert_same_as_fresh_scan(&root, &tree);
    drop(live);
    let _ = fs::remove_dir_all(&root);
}
