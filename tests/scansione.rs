use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use macdirviews::scanner::walker::{scan, ScanError, ScanResult};

/// Cartella temporanea unica, eliminata al drop (anche se il test fallisce).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("macdirviews-{name}-{}-{unique}", std::process::id()));
        fs::create_dir_all(&path).expect("creazione cartella temporanea");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        restore_permissions(&self.0);
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn restore_permissions(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o755));
        }
    }
}

#[cfg(not(unix))]
fn restore_permissions(_root: &Path) {}

fn run_scan(root: &Path) -> ScanResult {
    scan(root, &AtomicBool::new(false), &AtomicU64::new(0)).expect("scansione riuscita")
}

fn write_file(path: &Path, bytes: usize) {
    fs::write(path, vec![7u8; bytes]).expect("scrittura file");
}

fn file_sizes(result: &ScanResult) -> Vec<u64> {
    (0..result.tree.len() as u32)
        .map(|id| result.tree.node(id))
        .filter(|node| !node.is_dir)
        .map(|node| node.size)
        .collect()
}

#[test]
fn la_dimensione_e_reale_e_cumulativa() {
    let dir = TempDir::new("cumulativa");
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    write_file(&dir.path().join("a/b/grande.bin"), 300_000);
    write_file(&dir.path().join("a/piccolo.txt"), 10);
    let result = run_scan(dir.path());

    assert_eq!(result.file_count, 2);
    let files: u64 = file_sizes(&result).iter().sum();
    assert!(files >= 300_010, "la dimensione su disco non è inferiore a quella nominale");
    assert_eq!(files % 512, 0, "la dimensione è multipla del blocco da 512 byte");
    assert!(result.tree.total_size() >= files);
}

#[cfg(unix)]
#[test]
fn hard_link_contati_una_volta() {
    let dir = TempDir::new("hardlink");
    let original = dir.path().join("originale.bin");
    write_file(&original, 200_000);
    fs::hard_link(&original, dir.path().join("link1.bin")).unwrap();
    fs::hard_link(&original, dir.path().join("link2.bin")).unwrap();
    let result = run_scan(dir.path());

    let sizes = file_sizes(&result);
    assert_eq!(sizes.len(), 3);
    assert_eq!(sizes.iter().filter(|&&s| s > 0).count(), 1, "solo un nome porta la dimensione");
    assert_eq!(result.top_files.len(), 1);
}

#[cfg(unix)]
#[test]
fn cartella_illeggibile_e_saltata_senza_errore() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new("illeggibile");
    let chiusa = dir.path().join("chiusa");
    fs::create_dir(&chiusa).unwrap();
    write_file(&chiusa.join("nascosto.bin"), 1000);
    write_file(&dir.path().join("visibile.bin"), 1000);
    fs::set_permissions(&chiusa, fs::Permissions::from_mode(0o000)).unwrap();
    let result = run_scan(dir.path());

    // Con permessi 000 la lettura fallisce solo se non si è root.
    if fs::read_dir(&chiusa).is_err() {
        assert_eq!(result.skipped.len(), 1);
        assert_eq!(result.skipped[0].path, chiusa);
    }
    assert!(file_sizes(&result).iter().any(|&s| s > 0));
}

#[test]
fn cartella_vuota_non_produce_file() {
    let dir = TempDir::new("vuota");
    let result = run_scan(dir.path());
    assert_eq!(result.file_count, 0);
    assert!(result.top_files.is_empty());
    assert_eq!(result.tree.len(), 1);
    assert!(result.skipped.is_empty());
}

#[test]
fn i_file_piu_grandi_sono_ordinati_e_limitati_a_venti() {
    let dir = TempDir::new("top");
    for n in 1..=25 {
        write_file(&dir.path().join(format!("f{n:02}.bin")), n * 10_000);
    }
    let result = run_scan(dir.path());

    assert_eq!(result.top_files.len(), 20);
    assert!(result.top_files.windows(2).all(|pair| pair[0].size >= pair[1].size));
    let largest = result.tree.node(result.top_files[0].id);
    assert_eq!(largest.name, "f25.bin");
    assert!(result.top_files.iter().all(|top| result.tree.node(top.id).name.as_str() >= "f06.bin"));
}

#[test]
fn percorso_inesistente_o_file_danno_errore() {
    let dir = TempDir::new("errori");
    let file = dir.path().join("file.txt");
    write_file(&file, 5);
    let cancel = AtomicBool::new(false);
    let counter = AtomicU64::new(0);

    assert!(matches!(
        scan(&dir.path().join("manca"), &cancel, &counter),
        Err(ScanError::RootUnreadable { .. })
    ));
    assert!(matches!(scan(&file, &cancel, &counter), Err(ScanError::NotADirectory(_))));
}

#[test]
fn la_cancellazione_restituisce_un_risultato_parziale() {
    let dir = TempDir::new("annullata");
    for n in 0..20 {
        fs::create_dir(dir.path().join(format!("d{n}"))).unwrap();
        write_file(&dir.path().join(format!("d{n}/f.bin")), 1000);
    }
    let result = scan(dir.path(), &AtomicBool::new(true), &AtomicU64::new(0)).unwrap();
    assert!(result.cancelled);
    assert!(result.file_count < 20);
}

#[test]
fn il_contatore_di_avanzamento_conta_i_file() {
    let dir = TempDir::new("contatore");
    fs::create_dir(dir.path().join("sub")).unwrap();
    write_file(&dir.path().join("a"), 1);
    write_file(&dir.path().join("sub/b"), 1);
    let counter = AtomicU64::new(0);
    scan(dir.path(), &AtomicBool::new(false), &counter).unwrap();
    assert_eq!(counter.load(Ordering::Relaxed), 2);
}
