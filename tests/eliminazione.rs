use std::fs;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;

use macdirviews::system::deletion::{delete_path, DeleteMode, DeleteOutcome};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("macdirviews-del-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn elimina_definitivamente_un_file() {
    let dir = temp_dir("file");
    let file = dir.join("a.txt");
    fs::write(&file, b"ciao").unwrap();
    assert_eq!(delete_path(&file, DeleteMode::Permanent), Ok(DeleteOutcome::Deleted));
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn elimina_definitivamente_una_cartella_con_contenuto() {
    let dir = temp_dir("cartella");
    let sub = dir.join("sub/profonda");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("f"), b"x").unwrap();
    assert_eq!(delete_path(&dir.join("sub"), DeleteMode::Permanent), Ok(DeleteOutcome::Deleted));
    assert!(!dir.join("sub").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn un_symlink_si_elimina_senza_toccare_il_bersaglio() {
    let dir = temp_dir("symlink");
    let target = dir.join("bersaglio");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("dato"), b"x").unwrap();
    let link = dir.join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(delete_path(&link, DeleteMode::Permanent), Ok(DeleteOutcome::Deleted));
    assert!(fs::symlink_metadata(&link).is_err());
    assert!(target.join("dato").exists(), "il bersaglio del link è stato toccato");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn un_elemento_gia_sparito_non_e_un_errore() {
    let dir = temp_dir("sparito");
    assert_eq!(delete_path(&dir.join("non-esiste"), DeleteMode::Permanent), Ok(DeleteOutcome::AlreadyGone));
    assert_eq!(delete_path(&dir.join("non-esiste"), DeleteMode::Trash), Ok(DeleteOutcome::AlreadyGone));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn i_percorsi_protetti_sono_rifiutati_in_entrambe_le_modalita() {
    for path in ["/", "/System", "/Library", "/Users", "/usr/bin"] {
        for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
            let result = delete_path(Path::new(path), mode);
            assert!(result.is_err(), "{path} {mode:?} doveva essere rifiutato");
        }
    }
    let home = std::env::var("HOME").unwrap();
    assert!(delete_path(Path::new(&home), DeleteMode::Permanent).is_err());
    assert!(Path::new(&home).exists());
}

#[cfg(target_os = "macos")]
#[test]
fn il_cestino_sposta_il_file_e_lo_rende_recuperabile() {
    let dir = temp_dir("cestino");
    let name = format!("macdirviews-prova-cestino-{}.txt", std::process::id());
    let file = dir.join(&name);
    fs::write(&file, b"recuperami").unwrap();
    assert_eq!(delete_path(&file, DeleteMode::Trash), Ok(DeleteOutcome::Deleted));
    assert!(!file.exists());
    let trashed = PathBuf::from(std::env::var("HOME").unwrap()).join(".Trash").join(&name);
    assert_eq!(fs::read(&trashed).unwrap(), b"recuperami");
    let _ = fs::remove_file(&trashed);
    let _ = fs::remove_dir_all(&dir);
}
