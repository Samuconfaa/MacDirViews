use std::path::{Component, Path, PathBuf};

/// Cartelle che la scansione non attraversa: file system virtuali o altri volumi montati,
/// dove la lettura è inutile o genera conteggi doppi.
#[cfg(target_os = "macos")]
const SKIPPED_PATHS: &[&str] = &["/dev", "/proc", "/sys", "/System/Volumes", "/Volumes"];
#[cfg(all(unix, not(target_os = "macos")))]
const SKIPPED_PATHS: &[&str] = &["/dev", "/proc", "/sys", "/run", "/media", "/mnt", "/snap"];
#[cfg(not(unix))]
const SKIPPED_PATHS: &[&str] = &[];

/// Cartelle di sistema di Windows, escluse a qualunque profondità (confronto senza maiuscole).
#[cfg(windows)]
const SKIPPED_NAMES: &[&str] = &["$recycle.bin", "system volume information"];

/// Vero se `path` è una cartella da non attraversare. Si applica solo alle sottocartelle:
/// la radice scelta dall'utente è sempre scansionata.
pub fn is_scan_skipped(path: &Path) -> bool {
    #[cfg(windows)]
    if path.file_name().is_some_and(|name| SKIPPED_NAMES.contains(&name.to_string_lossy().to_lowercase().as_str())) {
        return true;
    }
    SKIPPED_PATHS.iter().any(|skipped| path == Path::new(skipped))
}

/// Un volume selezionabile: nome da mostrare e punto di montaggio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    pub path: PathBuf,
}

/// Radice del volume di sistema.
pub fn system_root_path() -> PathBuf {
    PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" })
}

fn system_volume_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "Macintosh HD"
    } else {
        "Sistema"
    }
}

/// Volumi disponibili: quello di sistema più i montaggi in `/Volumes` (macOS) o nelle cartelle
/// dei file manager (Linux). Il collegamento
/// simbolico verso `/` che macOS crea in `/Volumes` non è un volume a sé e viene scartato.
pub fn list_volumes() -> Vec<Volume> {
    let root = system_root_path();
    let mut volumes = vec![Volume { name: system_volume_name().to_string(), path: root.clone() }];
    if cfg!(target_os = "macos") {
        volumes.extend(mounted_volumes(Path::new("/Volumes"), &root));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    volumes.extend(linux_volumes(&root));
    #[cfg(windows)]
    {
        volumes = windows_drives();
    }
    volumes
}

/// Cartelle in cui i file manager Linux montano i dischi rimovibili, più `/mnt`.
#[cfg(all(unix, not(target_os = "macos")))]
fn linux_mount_dirs(user: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(user) = user.filter(|user| !user.is_empty() && !user.contains('/')) {
        dirs.push(PathBuf::from("/media").join(user));
        dirs.push(PathBuf::from("/run/media").join(user));
    }
    dirs.push(PathBuf::from("/mnt"));
    dirs
}

/// Volumi montati su Linux: solo quelli su un dispositivo diverso dalla radice, così le cartelle
/// vuote di `/mnt` non compaiono come dischi.
#[cfg(all(unix, not(target_os = "macos")))]
fn linux_volumes(root: &Path) -> Vec<Volume> {
    use std::os::unix::fs::MetadataExt;

    let Ok(root_device) = std::fs::metadata(root).map(|metadata| metadata.dev()) else { return Vec::new() };
    let user = std::env::var("USER").ok().or_else(|| {
        home_dir().and_then(|home| home.file_name().map(|name| name.to_string_lossy().into_owned()))
    });
    linux_mount_dirs(user.as_deref())
        .iter()
        .flat_map(|dir| mounted_volumes(dir, root))
        .filter(|volume| std::fs::metadata(&volume.path).is_ok_and(|metadata| metadata.dev() != root_device))
        .collect()
}

/// Unità fisse e rimovibili (`C:\`, `D:\`…), con l'etichetta del volume se esiste.
#[cfg(windows)]
fn windows_drives() -> Vec<Volume> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };

    // Valori di `GetDriveTypeW` (definiti in un modulo di windows-sys che non vale la pena abilitare).
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;

    // SAFETY: nessuna precondizione; restituisce una maschera di bit, una per lettera.
    let mask = unsafe { GetLogicalDrives() };
    let mut found = Vec::new();
    for index in 0..26u8 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = (b'A' + index) as char;
        let path = PathBuf::from(format!("{letter}:\\"));
        let wide = crate::system::winutil::to_wide(path.as_os_str());
        // SAFETY: `wide` è terminata da NUL; `label` ha la capienza dichiarata; i puntatori nulli sono ammessi.
        let (kind, label) = unsafe {
            let kind = GetDriveTypeW(wide.as_ptr());
            let mut label = [0u16; 261];
            let ok = GetVolumeInformationW(
                wide.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
            let length = label.iter().position(|&unit| unit == 0).unwrap_or(0);
            (kind, if ok != 0 { String::from_utf16_lossy(&label[..length]) } else { String::new() })
        };
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
            continue;
        }
        let name = if label.is_empty() { format!("{letter}:") } else { format!("{label} ({letter}:)") };
        found.push(Volume { name, path });
    }
    found
}

fn mounted_volumes(mount_dir: &Path, root: &Path) -> Vec<Volume> {
    let Ok(entries) = std::fs::read_dir(mount_dir) else { return Vec::new() };
    let mut found: Vec<Volume> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let resolved = std::fs::canonicalize(&path).ok()?;
            if resolved == root || !resolved.is_dir() {
                return None;
            }
            Some(Volume { name: entry.file_name().to_string_lossy().into_owned(), path })
        })
        .collect();
    found.sort_by_key(|volume| volume.name.to_lowercase());
    found
}

/// Il volume che contiene `path`: quello con il punto di montaggio più lungo.
pub fn volume_for<'a>(volumes: &'a [Volume], path: &Path) -> Option<&'a Volume> {
    volumes
        .iter()
        .filter(|volume| path.starts_with(&volume.path))
        .max_by_key(|volume| volume.path.components().count())
}

/// Cartelle di sistema il cui contenuto non si elimina mai (confronto senza distinguere maiuscole,
/// perché i volumi macOS e Windows di solito non le distinguono).
#[cfg(not(target_os = "linux"))]
const SYSTEM_TREES: &[&str] = &["system", "bin", "sbin", "usr", "windows", "program files", "program files (x86)"];
#[cfg(target_os = "linux")]
const SYSTEM_TREES: &[&str] = &[
    "bin", "sbin", "usr", "etc", "lib", "lib32", "lib64", "libx32", "boot", "var", "opt", "root", "srv", "run",
    "dev", "proc", "sys", "snap",
];

/// Sottocartelle di sistema che invece sono dell'utente e si possono eliminare.
#[cfg(not(target_os = "linux"))]
const USER_TREES: &[&str] = &["usr/local"];
#[cfg(target_os = "linux")]
const USER_TREES: &[&str] = &["usr/local", "var/tmp"];

/// Cartella che contiene le Home degli utenti (i suoi figli diretti non si eliminano).
#[cfg(target_os = "linux")]
const USERS_DIR: &str = "home";
#[cfg(not(target_os = "linux"))]
const USERS_DIR: &str = "users";

pub fn home_dir() -> Option<PathBuf> {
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
    if parts[0] == USERS_DIR && parts.len() == 2 {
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
        // Senza Home nota ogni percorso sotto la cartella delle Home resta protetto.
        None => parts[0] == USERS_DIR,
    }
}

#[cfg(all(test, target_os = "macos"))]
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

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;

    #[test]
    fn il_volume_di_sistema_e_il_primo() {
        let volumes = list_volumes();
        assert_eq!(volumes[0].path, system_root_path());
        if cfg!(target_os = "macos") {
            assert_eq!(volumes[0].name, "Macintosh HD");
        }
    }

    #[test]
    fn il_volume_piu_specifico_vince() {
        let volumes = vec![
            Volume { name: "Sistema".into(), path: PathBuf::from("/") },
            Volume { name: "T7".into(), path: PathBuf::from("/Volumes/T7") },
        ];
        assert_eq!(volume_for(&volumes, Path::new("/Users/a")).unwrap().name, "Sistema");
        assert_eq!(volume_for(&volumes, Path::new("/Volumes/T7/Dev")).unwrap().name, "T7");
        assert_eq!(volume_for(&volumes, Path::new("/Volumes/T7bis")).unwrap().name, "Sistema");
    }

    #[test]
    fn i_collegamenti_alla_radice_non_sono_volumi() {
        let dir = std::env::temp_dir().join(format!("mdv-vol-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Disco")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/", dir.join("Sistema")).unwrap();
        let found = mounted_volumes(&dir, Path::new("/"));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Disco");
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use super::*;

    const HOME: &str = "/home/mario";

    fn forbidden(path: &str) -> bool {
        forbidden_with_home(Path::new(path), Some(Path::new(HOME)))
    }

    #[test]
    fn salta_i_file_system_virtuali_e_i_volumi_montati() {
        for path in ["/dev", "/proc", "/sys", "/run", "/media", "/mnt", "/snap"] {
            assert!(is_scan_skipped(Path::new(path)), "{path}");
        }
        assert!(!is_scan_skipped(Path::new("/home")));
        assert!(!is_scan_skipped(Path::new("/mnt/dati")));
    }

    #[test]
    fn alberi_di_sistema_linux_vietati() {
        for path in [
            "/", "/etc", "/etc/passwd", "/var/lib/dpkg", "/boot/vmlinuz", "/lib/x86_64-linux-gnu/a.so", "/lib64/ld.so",
            "/usr/bin/ls", "/bin/sh", "/sbin/init", "/opt/app", "/root/.ssh", "/proc/1", "/snap/core", "/home", "/home/luigi",
        ] {
            assert!(forbidden(path), "{path}");
        }
    }

    #[test]
    fn percorsi_dell_utente_eliminabili_su_linux() {
        for path in ["/home/mario/Scaricati/a.zip", "/usr/local/lib/x", "/var/tmp/prova", "/tmp/prova/file", "/mnt/dati/x"] {
            assert!(!forbidden(path), "{path}");
        }
        assert!(forbidden("/home/mario"));
    }

    #[test]
    fn senza_home_noto_resta_protetto_tutto_sotto_home() {
        assert!(forbidden_with_home(Path::new("/home/mario/x"), None));
        assert!(!forbidden_with_home(Path::new("/mnt/dati/x"), None));
    }

    #[test]
    fn cartelle_di_montaggio_dei_file_manager() {
        let dirs = linux_mount_dirs(Some("mario"));
        assert_eq!(dirs, [PathBuf::from("/media/mario"), PathBuf::from("/run/media/mario"), PathBuf::from("/mnt")]);
        assert_eq!(linux_mount_dirs(None), [PathBuf::from("/mnt")]);
        assert_eq!(linux_mount_dirs(Some("../x/y")), [PathBuf::from("/mnt")]);
    }

    #[test]
    fn il_volume_di_sistema_si_chiama_sistema() {
        assert_eq!(list_volumes()[0].name, "Sistema");
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn cartelle_di_sistema_windows_escluse_a_ogni_profondita() {
        assert!(is_scan_skipped(Path::new(r"C:\$Recycle.Bin")));
        assert!(is_scan_skipped(Path::new(r"D:\System Volume Information")));
        assert!(!is_scan_skipped(Path::new(r"C:\Users")));
    }

    #[test]
    fn percorsi_protetti_su_windows() {
        let home = Path::new(r"C:\Users\mario");
        assert!(forbidden_with_home(Path::new(r"C:\"), Some(home)));
        assert!(forbidden_with_home(Path::new(r"C:\Windows\System32\x.dll"), Some(home)));
        assert!(forbidden_with_home(Path::new(r"C:\PROGRAM FILES\App"), Some(home)));
        assert!(forbidden_with_home(Path::new(r"C:\Users\mario"), Some(home)));
        assert!(!forbidden_with_home(Path::new(r"C:\Users\mario\Downloads\a.zip"), Some(home)));
    }
}
