//! Il Duplicate Finder su una cartella di prova: gruppi corretti, nessun falso positivo, hard link esclusi.

#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use macdirviews::scanner::duplicates::{find_duplicates, DuplicateOptions, DuplicateProgress};

fn write(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn cartella_di_prova_gruppi_e_falsi_positivi() {
    let dir = std::env::temp_dir().join(format!("mdv-dup-it-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let big = vec![9u8; 300 * 1024];
    let mut big_other = big.clone();
    *big_other.last_mut().unwrap() = 1;
    write(&dir.join("foto/a.raw"), &big);
    write(&dir.join("backup/a.raw"), &big);
    write(&dir.join("backup2/a-copia.raw"), &big);
    write(&dir.join("altro/b.raw"), &big_other);
    write(&dir.join("doc/uno.txt"), &[4u8; 2048]);
    write(&dir.join("doc/due.txt"), &[5u8; 2048]);
    write(&dir.join("hl/x"), &[6u8; 5000]);
    fs::hard_link(dir.join("hl/x"), dir.join("hl/y")).unwrap();
    let dir = dir.canonicalize().unwrap();

    let report = find_duplicates(
        &dir,
        DuplicateOptions { min_size: 1, include_hidden: false },
        &AtomicBool::new(false),
        &DuplicateProgress::default(),
    );
    assert_eq!(report.groups.len(), 1, "{:?}", report.groups);
    let group = &report.groups[0];
    assert_eq!(group.size, 300 * 1024);
    assert_eq!(group.files.len(), 3);
    assert_eq!(group.reclaimable(), 2 * 300 * 1024);
    assert_eq!(report.unreadable, 0);
    let _ = fs::remove_dir_all(&dir);
}
