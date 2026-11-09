//! Ricerca di file duplicati. Non elimina nulla: produce solo i gruppi.
//!
//! Un gruppo esiste solo se i file hanno stessa dimensione **e** stesso hash BLAKE3 dell'intero
//! contenuto. L'hash parziale (primi byte) serve solo a scartare in fretta: non prova l'uguaglianza.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use blake3::Hash;

use crate::scanner::walker::mtime_secs;
use crate::system::protection::{is_deletion_forbidden, is_scan_skipped};

/// Byte letti dall'hash parziale.
const PARTIAL_LEN: u64 = 64 * 1024;
const BLOCK_LEN: usize = 256 * 1024;

pub const STAGE_LISTING: u8 = 0;
pub const STAGE_PARTIAL: u8 = 1;
pub const STAGE_FULL: u8 = 2;

#[derive(Debug, Clone, Copy)]
pub struct DuplicateOptions {
    /// Dimensione minima (byte) dei file considerati; 0 è trattato come 1 (i file vuoti sono tutti uguali).
    pub min_size: u64,
    pub include_hidden: bool,
}

#[derive(Debug, Clone)]
pub struct DuplicateFile {
    pub path: PathBuf,
    /// Data di modifica in secondi dall'epoca Unix; 0 se non disponibile.
    pub modified: u64,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub size: u64,
    /// Almeno due file, ordinati per percorso.
    pub files: Vec<DuplicateFile>,
}

impl DuplicateGroup {
    /// Spazio recuperabile tenendo una sola copia.
    pub fn reclaimable(&self) -> u64 {
        self.size * (self.files.len() as u64 - 1)
    }
}

#[derive(Debug, Default)]
pub struct DuplicateReport {
    pub groups: Vec<DuplicateGroup>,
    /// File non leggibili durante l'hash: esclusi dai gruppi.
    pub unreadable: usize,
}

/// Avanzamento condiviso con la UI: fase corrente e contatori `done`/`total` della fase.
#[derive(Debug, Default)]
pub struct DuplicateProgress {
    pub stage: std::sync::atomic::AtomicU8,
    pub done: AtomicU64,
    pub total: AtomicU64,
}

impl DuplicateProgress {
    fn begin(&self, stage: u8, total: u64) {
        self.stage.store(stage, Ordering::Release);
        self.done.store(0, Ordering::Release);
        self.total.store(total, Ordering::Release);
    }
}

#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    size: u64,
    modified: u64,
}

/// Cerca i duplicati sotto `root`. `cancel` interrompe: il risultato va scartato da chi lo chiama.
pub fn find_duplicates(
    root: &Path,
    options: DuplicateOptions,
    cancel: &AtomicBool,
    progress: &DuplicateProgress,
) -> DuplicateReport {
    let unreadable = AtomicUsize::new(0);
    progress.begin(STAGE_LISTING, 0);
    let mut groups = group_by_size(root, options, cancel, progress);
    groups.iter_mut().for_each(|group| group.retain(|c| !is_deletion_forbidden(&c.path)));
    groups.retain(|group| group.len() > 1);

    let groups = split_by_hash(groups, Some(PARTIAL_LEN), STAGE_PARTIAL, cancel, progress, &unreadable);
    let (small, large): (Vec<_>, Vec<_>) = groups.into_iter().partition(|group| group[0].size <= PARTIAL_LEN);
    // Sotto la soglia del parziale l'hash parziale copre già l'intero file.
    let large = split_by_hash(large, None, STAGE_FULL, cancel, progress, &unreadable);

    let mut result: Vec<DuplicateGroup> = small
        .into_iter()
        .chain(large)
        .map(|mut group| {
            group.sort_by(|a, b| a.path.cmp(&b.path));
            DuplicateGroup {
                size: group[0].size,
                files: group
                    .into_iter()
                    .map(|c| DuplicateFile { path: c.path, modified: c.modified })
                    .collect(),
            }
        })
        .collect();
    result.sort_by(|a, b| b.reclaimable().cmp(&a.reclaimable()).then_with(|| a.files[0].path.cmp(&b.files[0].path)));
    DuplicateReport { groups: result, unreadable: unreadable.load(Ordering::Relaxed) }
}

/// Attraversa `root` senza seguire i link simbolici e raggruppa per dimensione i file regolari.
/// Gli hard link (stesso `(dev, ino)`) contano una volta sola, quindi non formano mai un gruppo.
fn group_by_size(
    root: &Path,
    options: DuplicateOptions,
    cancel: &AtomicBool,
    progress: &DuplicateProgress,
) -> Vec<Vec<Candidate>> {
    let min_size = options.min_size.max(1);
    let mut by_size: HashMap<u64, Vec<Candidate>> = HashMap::new();
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if !options.include_hidden && is_hidden(&entry) {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                if !is_scan_skipped(&path) {
                    stack.push(path);
                }
            } else if kind.is_file() {
                let Ok(metadata) = entry.metadata() else { continue };
                if metadata.len() < min_size || !first_sighting(&path, &metadata, &mut seen_inodes) {
                    continue;
                }
                progress.done.fetch_add(1, Ordering::Relaxed);
                let modified = mtime_secs(&metadata).unwrap_or(0);
                by_size.entry(metadata.len()).or_default().push(Candidate { path, size: metadata.len(), modified });
            }
        }
    }
    by_size.into_values().filter(|group| group.len() > 1).collect()
}

/// Falso se il file è un altro nome di un inode già visto (hard link).
#[cfg(unix)]
fn first_sighting(_path: &Path, metadata: &fs::Metadata, seen: &mut HashSet<(u64, u64)>) -> bool {
    use std::os::unix::fs::MetadataExt;
    metadata.nlink() <= 1 || seen.insert((metadata.dev(), metadata.ino()))
}

/// Su Windows l'identità `(volume, indice file)` e il numero di link si leggono solo da un handle aperto.
#[cfg(windows)]
fn first_sighting(path: &Path, _metadata: &fs::Metadata, seen: &mut HashSet<(u64, u64)>) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};

    let Ok(file) = fs::File::open(path) else { return true };
    // SAFETY: l'handle appartiene a `file`, vivo per la chiamata; la struttura è scritta solo dall'API.
    let info = unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) == 0 {
            return true;
        }
        info
    };
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    info.nNumberOfLinks <= 1 || seen.insert((u64::from(info.dwVolumeSerialNumber), index))
}

#[cfg(not(any(unix, windows)))]
fn first_sighting(_path: &Path, _metadata: &fs::Metadata, _seen: &mut HashSet<(u64, u64)>) -> bool {
    true
}

/// Nascosto: nome con il punto, o attributo "nascosto" su Windows.
fn is_hidden(entry: &fs::DirEntry) -> bool {
    entry.file_name().to_string_lossy().starts_with('.') || has_hidden_attribute(entry)
}

#[cfg(windows)]
fn has_hidden_attribute(entry: &fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    entry.metadata().is_ok_and(|metadata| metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

#[cfg(not(windows))]
fn has_hidden_attribute(_entry: &fs::DirEntry) -> bool {
    false
}

/// Divide ogni gruppo per hash del contenuto (`limit` byte, o tutto) e scarta i gruppi rimasti da uno.
/// Se `cancel` scatta restituisce un elenco vuoto.
fn split_by_hash(
    groups: Vec<Vec<Candidate>>,
    limit: Option<u64>,
    stage: u8,
    cancel: &AtomicBool,
    progress: &DuplicateProgress,
    unreadable: &AtomicUsize,
) -> Vec<Vec<Candidate>> {
    let paths: Vec<&Path> = groups.iter().flatten().map(|c| c.path.as_path()).collect();
    progress.begin(stage, paths.len() as u64);
    let hashes = hash_parallel(&paths, limit, cancel, progress, unreadable);
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let mut hashes = hashes.into_iter();
    let mut out = Vec::new();
    for group in groups {
        let mut buckets: HashMap<Hash, Vec<Candidate>> = HashMap::new();
        for candidate in group {
            if let Some(Some(hash)) = hashes.next() {
                buckets.entry(hash).or_default().push(candidate);
            }
        }
        out.extend(buckets.into_values().filter(|bucket| bucket.len() > 1));
    }
    out
}

/// Hash di ogni file, in ordine, con un piccolo gruppo di thread (nessuna dipendenza esterna).
/// `None` = non leggibile o annullato.
fn hash_parallel(
    paths: &[&Path],
    limit: Option<u64>,
    cancel: &AtomicBool,
    progress: &DuplicateProgress,
    unreadable: &AtomicUsize,
) -> Vec<Option<Hash>> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![None; paths.len()]);
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get()).min(paths.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(path) = paths.get(index) else { break };
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                match hash_file(path, limit, cancel) {
                    Ok(hash) => {
                        if let Ok(mut results) = results.lock() {
                            results[index] = hash;
                        }
                    }
                    Err(error) => {
                        eprintln!("{}: {error}", path.display());
                        unreadable.fetch_add(1, Ordering::Relaxed);
                    }
                }
                progress.done.fetch_add(1, Ordering::Relaxed);
            });
        }
    });
    results.into_inner().unwrap_or_default()
}

/// Hash BLAKE3 dei primi `limit` byte (o dell'intero file), letto a blocchi. `Ok(None)` se annullato.
fn hash_file(path: &Path, limit: Option<u64>, cancel: &AtomicBool) -> std::io::Result<Option<Hash>> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; BLOCK_LEN];
    let mut remaining = limit.unwrap_or(u64::MAX);
    while remaining > 0 {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let want = remaining.min(BLOCK_LEN as u64) as usize;
        let read = file.read(&mut buffer[..want])?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        remaining -= read as u64;
    }
    Ok(Some(hasher.finalize()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdv-dup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn write(path: &Path, content: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn find(root: &Path, min_size: u64, include_hidden: bool) -> DuplicateReport {
        find_duplicates(
            root,
            DuplicateOptions { min_size, include_hidden },
            &AtomicBool::new(false),
            &DuplicateProgress::default(),
        )
    }

    #[test]
    fn file_identici_formano_un_gruppo() {
        let dir = temp_dir("same");
        write(&dir.join("a/x.bin"), &[1u8; 4096]);
        write(&dir.join("b/x.bin"), &[1u8; 4096]);
        write(&dir.join("c/y.bin"), &[2u8; 4096]);
        let report = find(&dir, 1, false);
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].files.len(), 2);
        assert_eq!(report.groups[0].reclaimable(), 4096);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stessa_size_contenuto_diverso_non_e_un_duplicato() {
        let dir = temp_dir("diff");
        write(&dir.join("a"), &[1u8; 4096]);
        write(&dir.join("b"), &[2u8; 4096]);
        assert!(find(&dir, 1, false).groups.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn differenza_oltre_il_blocco_parziale_non_e_un_falso_positivo() {
        let dir = temp_dir("tail");
        let mut a = vec![5u8; 200 * 1024];
        let mut b = a.clone();
        a[150 * 1024] = 1;
        b[150 * 1024] = 2;
        write(&dir.join("a"), &a);
        write(&dir.join("b"), &b);
        write(&dir.join("c"), &a);
        let report = find(&dir, 1, false);
        assert_eq!(report.groups.len(), 1);
        let names: Vec<_> = report.groups[0].files.iter().map(|f| f.path.file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["a", "c"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hard_link_non_sono_duplicati() {
        let dir = temp_dir("hard");
        write(&dir.join("a"), &[3u8; 4096]);
        fs::hard_link(dir.join("a"), dir.join("b")).unwrap();
        assert!(find(&dir, 1, false).groups.is_empty());
        write(&dir.join("c"), &[3u8; 4096]);
        let report = find(&dir, 1, false);
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].files.len(), 2, "a e b sono lo stesso inode: ne conta uno");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn soglia_nascosti_e_symlink() {
        let dir = temp_dir("opts");
        write(&dir.join("piccolo1"), &[1u8; 100]);
        write(&dir.join("piccolo2"), &[1u8; 100]);
        write(&dir.join("grande1"), &[2u8; 8192]);
        write(&dir.join(".nascosto/grande2"), &[2u8; 8192]);
        std::os::unix::fs::symlink(dir.join("grande1"), dir.join("link")).unwrap();
        assert!(find(&dir, 1000, false).groups.is_empty(), "il nascosto è escluso, il link non conta");
        let with_hidden = find(&dir, 1000, true);
        assert_eq!(with_hidden.groups.len(), 1);
        assert_eq!(with_hidden.groups[0].size, 8192);
        assert_eq!(find(&dir, 1, false).groups.len(), 1, "i piccoli sono duplicati con soglia 1");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn annullamento_restituisce_vuoto() {
        let dir = temp_dir("cancel");
        write(&dir.join("a"), &[1u8; 4096]);
        write(&dir.join("b"), &[1u8; 4096]);
        let report = find_duplicates(
            &dir,
            DuplicateOptions { min_size: 1, include_hidden: false },
            &AtomicBool::new(true),
            &DuplicateProgress::default(),
        );
        assert!(report.groups.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
