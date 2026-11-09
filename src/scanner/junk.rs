//! Ricerca di cache e artefatti di sviluppo nella Home. Non elimina nulla: produce solo l'elenco.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::scanner::walker::{dir_size, file_size, InodeSet};
use crate::system::protection::is_deletion_forbidden;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JunkCategory {
    UserCache,
    Logs,
    XcodeBuild,
    PackageCache,
    NodeModules,
    PythonCache,
    RustTarget,
}

#[derive(Debug, Clone)]
pub struct JunkItem {
    pub path: PathBuf,
    pub category: JunkCategory,
    pub size: u64,
}

/// Cartelle (relative alla Home) il cui contenuto diretto è una voce ciascuno.
#[cfg(not(windows))]
const CHILDREN_OF: &[(&str, JunkCategory)] = &[
    ("Library/Caches", JunkCategory::UserCache),
    ("Library/Logs", JunkCategory::Logs),
    ("Library/Developer/Xcode/DerivedData", JunkCategory::XcodeBuild),
    (".cache", JunkCategory::UserCache),
];
#[cfg(windows)]
const CHILDREN_OF: &[(&str, JunkCategory)] = &[
    ("AppData/Local/Temp", JunkCategory::UserCache),
    ("AppData/Local/CrashDumps", JunkCategory::Logs),
];

/// Cartelle (relative alla Home) che sono una voce intera.
#[cfg(not(windows))]
const WHOLE_DIRS: &[(&str, JunkCategory)] = &[
    (".npm", JunkCategory::PackageCache),
    (".cargo/registry", JunkCategory::PackageCache),
    (".gradle/caches", JunkCategory::PackageCache),
    ("Library/Caches/Homebrew", JunkCategory::PackageCache),
    (".cache/pip", JunkCategory::PackageCache),
    (".cache/yarn", JunkCategory::PackageCache),
];
#[cfg(windows)]
const WHOLE_DIRS: &[(&str, JunkCategory)] = &[
    ("AppData/Local/npm-cache", JunkCategory::PackageCache),
    ("AppData/Local/pip/Cache", JunkCategory::PackageCache),
    (".cargo/registry", JunkCategory::PackageCache),
    (".gradle/caches", JunkCategory::PackageCache),
];

/// Cartelle che l'attraversamento della Home non visita mai.
#[cfg(not(windows))]
const NEVER_ENTER: &[&str] = &["Library", ".Trash", ".git", "Applications", "snap"];
#[cfg(windows)]
const NEVER_ENTER: &[&str] = &["AppData", "Application Data", "Local Settings", "Cookies", "NetHood", "PrintHood"];

/// Una cartella con questo nome è un artefatto solo se accanto ci sono i file che lo giustificano.
fn classify_artifact(dir: &Path, name: &str) -> Option<JunkCategory> {
    let parent = dir.parent()?;
    match name {
        "node_modules" if parent.join("package.json").is_file() => Some(JunkCategory::NodeModules),
        "__pycache__" | ".pytest_cache" => Some(JunkCategory::PythonCache),
        "target" if parent.join("Cargo.toml").is_file() || dir.join("CACHEDIR.TAG").is_file() => {
            Some(JunkCategory::RustTarget)
        }
        _ => None,
    }
}

/// Dimensione su disco di `path` (file o cartella), come lo scanner. Si ferma se `cancel` è alzato.
pub fn quick_dir_size(path: &Path, cancel: &AtomicBool) -> u64 {
    let seen = InodeSet::new();
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else { continue };
            if metadata.is_dir() {
                total += dir_size(&metadata);
                stack.push(entry.path());
            } else {
                total += file_size(&metadata, &seen);
            }
        }
    }
    total
}

fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

fn known_candidates(home: &Path) -> Vec<(PathBuf, JunkCategory)> {
    let whole: Vec<PathBuf> = WHOLE_DIRS.iter().map(|(relative, _)| home.join(relative)).collect();
    let mut found = Vec::new();
    for (relative, category) in CHILDREN_OF {
        let Ok(entries) = fs::read_dir(home.join(relative)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if real_dir(&path) && !whole.contains(&path) {
                found.push((path, *category));
            }
        }
    }
    for (relative, category) in WHOLE_DIRS {
        let path = home.join(relative);
        if real_dir(&path) {
            found.push((path, *category));
        }
    }
    found
}

/// Attraversa la Home cercando artefatti; non scende dentro un artefatto già trovato.
fn artifact_candidates(home: &Path, cancel: &AtomicBool) -> Vec<(PathBuf, JunkCategory)> {
    let mut found = Vec::new();
    let mut stack = vec![home.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if let Some(category) = classify_artifact(&path, &name) {
                found.push((path, category));
            } else if !name.starts_with('.') && !(dir == home && NEVER_ENTER.contains(&name.as_str())) {
                stack.push(path);
            }
        }
    }
    found
}

/// Calcola le dimensioni con un piccolo gruppo di thread (nessuna dipendenza esterna).
fn measure(candidates: &[(PathBuf, JunkCategory)], cancel: &AtomicBool) -> Vec<JunkItem> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(candidates.len()));
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get()).min(candidates.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some((path, category)) = candidates.get(index) else { break };
                let size = quick_dir_size(path, cancel);
                if let Ok(mut done) = done.lock() {
                    done.push(JunkItem { path: path.clone(), category: *category, size });
                }
            });
        }
    });
    done.into_inner().unwrap_or_default()
}

/// Cerca cache e artefatti nella Home, con la dimensione di ciascuno (più grandi prima).
/// Le voci vuote o protette non sono proposte. `cancel` interrompe: il risultato è parziale.
pub fn scan_junk(home: &Path, cancel: &AtomicBool) -> Vec<JunkItem> {
    let mut candidates = known_candidates(home);
    candidates.extend(artifact_candidates(home, cancel));
    candidates.retain(|(path, _)| !is_deletion_forbidden(path));
    let mut items = measure(&candidates, cancel);
    items.retain(|item| item.size > 0);
    items.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    items
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; bytes]).unwrap();
    }

    fn scan(home: &Path) -> Vec<JunkItem> {
        scan_junk(home, &AtomicBool::new(false))
    }

    fn has(items: &[JunkItem], path: &Path) -> bool {
        items.iter().any(|item| item.path == path)
    }

    fn temp_home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("mdv-junk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        // Il percorso temporaneo non deve ricadere nelle cartelle di sistema protette.
        home.canonicalize().unwrap()
    }

    #[test]
    fn node_modules_solo_con_package_json_accanto() {
        let home = temp_home("node");
        write(&home.join("app/package.json"), 10);
        write(&home.join("app/node_modules/a/index.js"), 8192);
        write(&home.join("altro/node_modules/b/index.js"), 8192);
        let items = scan(&home);
        assert!(has(&items, &home.join("app/node_modules")));
        assert!(!has(&items, &home.join("altro/node_modules")));
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn target_solo_con_cargo_toml_o_cachedir_tag() {
        let home = temp_home("rust");
        write(&home.join("crate/Cargo.toml"), 10);
        write(&home.join("crate/target/debug/x"), 8192);
        write(&home.join("tag/target/CACHEDIR.TAG"), 8192);
        write(&home.join("nulla/target/x"), 8192);
        let items = scan(&home);
        assert!(has(&items, &home.join("crate/target")));
        assert!(has(&items, &home.join("tag/target")));
        assert!(!has(&items, &home.join("nulla/target")));
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn non_scende_dentro_un_artefatto_e_salta_nascoste_e_library() {
        let home = temp_home("nested");
        write(&home.join("app/package.json"), 10);
        write(&home.join("app/node_modules/pkg/package.json"), 10);
        write(&home.join("app/node_modules/pkg/node_modules/x/y.js"), 8192);
        write(&home.join(".nascosta/p/package.json"), 10);
        write(&home.join(".nascosta/p/node_modules/z.js"), 8192);
        write(&home.join("Library/App/package.json"), 10);
        write(&home.join("Library/App/node_modules/z.js"), 8192);
        let items = scan(&home);
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!(items[0].path, home.join("app/node_modules"));
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn cache_utente_log_derived_data_e_gestori_pacchetti() {
        let home = temp_home("known");
        write(&home.join("Library/Caches/com.demo/a"), 8192);
        write(&home.join("Library/Caches/Homebrew/b"), 8192);
        write(&home.join("Library/Logs/DiagnosticReports/c"), 8192);
        write(&home.join("Library/Developer/Xcode/DerivedData/Prog-abc/d"), 8192);
        write(&home.join(".npm/_cacache/e"), 8192);
        write(&home.join(".cargo/registry/f"), 8192);
        let items = scan(&home);
        let category = |path: &str| items.iter().find(|item| item.path == home.join(path)).map(|item| item.category);
        assert_eq!(category("Library/Caches/com.demo"), Some(JunkCategory::UserCache));
        assert_eq!(category("Library/Caches/Homebrew"), Some(JunkCategory::PackageCache));
        assert_eq!(category("Library/Logs/DiagnosticReports"), Some(JunkCategory::Logs));
        assert_eq!(category("Library/Developer/Xcode/DerivedData/Prog-abc"), Some(JunkCategory::XcodeBuild));
        assert_eq!(category(".npm"), Some(JunkCategory::PackageCache));
        assert_eq!(category(".cargo/registry"), Some(JunkCategory::PackageCache));
        assert_eq!(items.len(), 6, "Homebrew non va contata due volte: {items:?}");
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn cache_linux_in_dot_cache_senza_doppi_conteggi() {
        let home = temp_home("linux");
        write(&home.join(".cache/mozilla/a"), 8192);
        write(&home.join(".cache/pip/b"), 8192);
        write(&home.join(".cache/yarn/c"), 8192);
        write(&home.join("snap/app/package.json"), 10);
        write(&home.join("snap/app/node_modules/z.js"), 8192);
        let items = scan(&home);
        let category = |path: &str| items.iter().find(|item| item.path == home.join(path)).map(|item| item.category);
        assert_eq!(category(".cache/mozilla"), Some(JunkCategory::UserCache));
        assert_eq!(category(".cache/pip"), Some(JunkCategory::PackageCache));
        assert_eq!(category(".cache/yarn"), Some(JunkCategory::PackageCache));
        assert_eq!(items.len(), 3, "snap non si attraversa, pip e yarn non si contano due volte: {items:?}");
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn voci_vuote_escluse_e_ordine_per_dimensione() {
        let home = temp_home("order");
        fs::create_dir_all(home.join("Library/Caches/vuota")).unwrap();
        write(&home.join("Library/Caches/piccola/a"), 4096);
        write(&home.join("Library/Caches/grande/a"), 1 << 20);
        let items = scan(&home);
        assert_eq!(items.len(), 2);
        assert!(items[0].path.ends_with("grande"));
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn symlink_non_seguito() {
        let home = temp_home("link");
        write(&home.join("fuori/a"), 8192);
        fs::create_dir_all(home.join("Library/Caches")).unwrap();
        std::os::unix::fs::symlink(home.join("fuori"), home.join("Library/Caches/link")).unwrap();
        assert!(scan(&home).is_empty());
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn annullamento_non_si_blocca() {
        let home = temp_home("cancel");
        write(&home.join("a/package.json"), 10);
        write(&home.join("a/node_modules/x"), 8192);
        let items = scan_junk(&home, &AtomicBool::new(true));
        assert!(items.is_empty());
        let _ = fs::remove_dir_all(&home);
    }
}
