//! Il Junk Cleaner su una Home di prova: voci, dimensioni coerenti con lo scanner, nessuna voce protetta.

#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use macdirviews::scanner::junk::{scan_junk, JunkCategory};
use macdirviews::system::protection::is_deletion_forbidden;

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

#[test]
fn home_di_prova_voci_dimensioni_e_protezioni() {
    let home = std::env::temp_dir().join(format!("mdv-junk-it-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    write(&home.join("web/package.json"), 20);
    write(&home.join("web/node_modules/a/b.js"), 1 << 20);
    write(&home.join("rs/Cargo.toml"), 20);
    write(&home.join("rs/target/debug/bin"), 2 << 20);
    write(&home.join("Library/Caches/app/x"), 512 << 10);
    write(&home.join("documenti/relazione.txt"), 1 << 20);
    let home = home.canonicalize().unwrap();

    let items = scan_junk(&home, &AtomicBool::new(false));
    let categories: Vec<_> = items.iter().map(|item| item.category).collect();
    assert_eq!(items.len(), 3, "{items:?}");
    assert!(categories.contains(&JunkCategory::NodeModules));
    assert!(categories.contains(&JunkCategory::RustTarget));
    assert!(categories.contains(&JunkCategory::UserCache));
    assert!(items[0].size >= items[1].size && items[1].size >= items[2].size);
    assert!(items.iter().all(|item| !is_deletion_forbidden(&item.path)));
    assert!(items.iter().all(|item| !item.path.starts_with(home.join("documenti"))));
    let _ = fs::remove_dir_all(&home);
}
