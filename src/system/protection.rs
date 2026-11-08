use std::path::{Component, Path, PathBuf};

/// Cartelle che la scansione non attraversa: file system virtuali o altri volumi montati,
/// dove la lettura è inutile o genera conteggi doppi.
#[cfg(unix)]
const SKIPPED_PATHS: &[&str] = &["/dev", "/proc", "/sys", "/System/Volumes", "/Volumes"];
#[cfg(not(unix))]
const SKIPPED_PATHS: &[&str] = &[];

/// Vero se `path` è una cartella da non attraversare. Si applica solo alle sottocartelle:
/// la radice scelta dall'utente è sempre scansionata.
pub fn is_scan_skipped(path: &Path) -> bool {
    SKIPPED_PATHS.iter().any(|skipped| path == Path::new(skipped))
}

/// Cartelle di sistema il cui contenuto non si elimina mai (confronto senza distinguere maiuscole,
/// perché i volumi macOS e Windows di solito non le distinguono).
const SYSTEM_TREES: &[&str] = &["system", "bin", "sbin", "usr", "windows", "program files", "program files (x86)"];

/// Sottocartelle di sistema che invece sono dell'utente e si possono eliminare.
const USER_TREES: &[&str] = &["usr/local"];

fn home_dir() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable).map(PathBuf::from)
}

/// Vero se `path` non va mai eliminato: radice, figli diretti della radice e di `/Users`,
/// contenuto delle cartelle di sistema, la Home e i suoi antenati.
pub fn is_deletion_forbidden(path: &Path) -> bool {
    forbidden_with_home(path, home_dir().as_deref())
}

fn normalized(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect()
}

fn forbidden_with_home(path: &Path, home: Option<&Path>) -> bool {
    // Un percorso con `..` o non assoluto non si può valutare con sicurezza: rifiutato.
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return true;
    }
    let parts = normalized(path);
    if parts.len() <= 1 {
        return true;
    }
    if parts[0] == "users" && parts.len() == 2 {
        return true;
    }
    let joined = parts.join("/");
    let in_user_tree = USER_TREES.iter().any(|tree| joined == *tree || joined.starts_with(&format!("{tree}/")));
    if !in_user_tree && SYSTEM_TREES.contains(&parts[0].as_str()) {
        return true;
    }
    match home {
        Some(home) => {
            let home_parts = normalized(home);
            // Home o antenato della Home: i primi componenti di `home` coincidono con `path`.
            home_parts.len() >= parts.len() && home_parts[..parts.len()] == parts[..]
        }
        // Senza Home nota ogni percorso sotto `/Users` resta protetto.
        None => parts[0] == "users",
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn salta_i_percorsi_esclusi() {
        assert!(is_scan_skipped(Path::new("/dev")));
        assert!(is_scan_skipped(Path::new("/Volumes")));
    }

    #[test]
    fn non_salta_i_percorsi_normali_ne_i_loro_figli() {
        assert!(!is_scan_skipped(Path::new("/Users")));
        assert!(!is_scan_skipped(Path::new("/Volumes/Samsung T7")));
    }

    #[test]
    fn radice_figli_della_radice_e_sistema_sono_vietati() {
        let home = Path::new("/Users/mario");
        for path in ["/", "/System", "/Library", "/Applications", "/System/Library/Fonts", "/usr/bin", "/bin/ls", "/Users", "/Users/luigi"] {
            assert!(forbidden_with_home(Path::new(path), Some(home)), "{path}");
        }
    }

    #[test]
    fn la_home_e_i_suoi_antenati_sono_vietati_ma_non_il_contenuto() {
        let home = Path::new("/Users/mario");
        assert!(forbidden_with_home(Path::new("/Users/mario"), Some(home)));
        assert!(!forbidden_with_home(Path::new("/Users/mario/Documents"), Some(home)));
        assert!(!forbidden_with_home(Path::new("/Users/mario/Downloads/file.zip"), Some(home)));
    }

    #[test]
    fn senza_home_noto_resta_protetto_tutto_sotto_users() {
        assert!(forbidden_with_home(Path::new("/Users/mario/Documents"), None));
        assert!(!forbidden_with_home(Path::new("/opt/homebrew/Cellar"), None));
    }

    #[test]
    fn i_percorsi_normali_sono_eliminabili() {
        let home = Path::new("/Users/mario");
        assert!(!forbidden_with_home(Path::new("/opt/homebrew/Cellar/x"), Some(home)));
        assert!(!forbidden_with_home(Path::new("/usr/local/lib/x"), Some(home)));
        assert!(!forbidden_with_home(Path::new("/tmp/prova/file"), Some(home)));
    }

    #[test]
    fn maiuscole_e_percorsi_relativi_non_aggirano_il_controllo() {
        let home = Path::new("/Users/mario");
        assert!(forbidden_with_home(Path::new("/system/Library"), Some(home)));
        assert!(forbidden_with_home(Path::new("relativo/file"), Some(home)));
        assert!(forbidden_with_home(Path::new("/tmp/../System"), Some(home)));
    }
}
