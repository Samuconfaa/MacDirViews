use std::path::Path;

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
}
