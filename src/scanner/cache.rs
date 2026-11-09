//! Archivio su disco delle ultime scansioni: formato testo versionato, scritto e letto a mano.
//!
//! Intestazione: `MDVSCAN <versione>`, `root`, `created`, `nodes` (separati da tab), poi una riga
//! per nodo in ordine di id: `genitore \t d|f \t own_size \t mtime|- \t nome`.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::scanner::tree::{DirNode, DirTree, NO_PARENT};
use crate::strings;

pub const FORMAT_VERSION: u32 = 1;
pub const KEEP_PER_ROOT: usize = 5;
const MAGIC: &str = "MDVSCAN";
const EXTENSION: &str = "scan";

#[derive(Debug)]
pub enum CacheError {
    Io(io::Error),
    /// File scritto da una versione diversa del formato.
    Version(u32),
    Corrupt(String),
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => f.write_str(&strings::cache_io_error(&error.to_string())),
            Self::Version(version) => f.write_str(&strings::cache_wrong_version(*version)),
            Self::Corrupt(detail) => f.write_str(&strings::cache_corrupt(detail)),
        }
    }
}

impl From<io::Error> for CacheError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Intestazione di una scansione archiviata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanMeta {
    pub path: PathBuf,
    pub root: String,
    /// Istante di creazione in secondi Unix.
    pub created: u64,
    pub nodes: usize,
}

/// Directory cache dell'utente secondo le convenzioni di ogni sistema (senza dipendenze esterne).
fn user_cache_dir() -> Option<PathBuf> {
    let env_path = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env_path("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        env_path("HOME").map(|home| home.join("Library").join("Caches"))
    } else {
        env_path("XDG_CACHE_HOME").or_else(|| env_path("HOME").map(|home| home.join(".cache")))
    }
}

/// Cartella dell'archivio nella directory cache dell'utente.
pub fn archive_dir() -> Option<PathBuf> {
    user_cache_dir().map(|dir| dir.join("MacDirViews").join("scans"))
}

fn escape(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(text: &str) -> Result<String, CacheError> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            _ => return Err(CacheError::Corrupt("sequenza di escape non valida".to_string())),
        }
    }
    Ok(out)
}

/// Hash FNV-1a della radice, stabile tra versioni (serve solo a dare nomi di file distinti).
fn root_hash(root: &str) -> u64 {
    root.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn file_name(root: &str, created: u64) -> String {
    format!("{:016x}-{created}.{EXTENSION}", root_hash(root))
}

fn write_tree(tree: &DirTree, created: u64, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{MAGIC} {FORMAT_VERSION}")?;
    writeln!(out, "root\t{}", escape(&tree.node(0).name))?;
    writeln!(out, "created\t{created}")?;
    writeln!(out, "nodes\t{}", tree.len())?;
    for id in 0..tree.len() as u32 {
        let node = tree.node(id);
        let mtime = node.mtime.map_or_else(|| "-".to_string(), |value| value.to_string());
        let kind = if node.is_dir { 'd' } else { 'f' };
        writeln!(out, "{}\t{kind}\t{}\t{mtime}\t{}", node.parent, node.own_size, escape(&node.name))?;
    }
    out.flush()
}

/// Salva la scansione in `dir` (file temporaneo poi rinomina: mai un file a metà) e pota le più
/// vecchie della stessa radice.
pub fn save_in(dir: &Path, tree: &DirTree, created: u64) -> Result<PathBuf, CacheError> {
    fs::create_dir_all(dir)?;
    let root = tree.node(0).name.clone();
    let target = dir.join(file_name(&root, created));
    let temp = dir.join(format!(".{}.tmp", file_name(&root, created)));
    let result = File::create(&temp)
        .and_then(|file| write_tree(tree, created, &mut BufWriter::new(file)))
        .and_then(|()| fs::rename(&temp, &target));
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(error.into());
    }
    prune_in(dir, &root, KEEP_PER_ROOT);
    Ok(target)
}

fn read_line(reader: &mut impl BufRead) -> Result<String, CacheError> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(CacheError::Corrupt("intestazione incompleta".to_string()));
    }
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}

fn read_field(reader: &mut impl BufRead, name: &str) -> Result<String, CacheError> {
    let line = read_line(reader)?;
    line.strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('\t'))
        .map(str::to_string)
        .ok_or_else(|| CacheError::Corrupt(format!("campo «{name}» mancante")))
}

fn read_header(reader: &mut impl BufRead, path: &Path) -> Result<ScanMeta, CacheError> {
    let magic = read_line(reader)?;
    let version = magic
        .strip_prefix(MAGIC)
        .and_then(|rest| rest.trim().parse::<u32>().ok())
        .ok_or_else(|| CacheError::Corrupt("non è una scansione di MacDirViews".to_string()))?;
    if version != FORMAT_VERSION {
        return Err(CacheError::Version(version));
    }
    let root = unescape(&read_field(reader, "root")?)?;
    let created = read_field(reader, "created")?
        .parse()
        .map_err(|_| CacheError::Corrupt("data non valida".to_string()))?;
    let nodes = read_field(reader, "nodes")?
        .parse()
        .map_err(|_| CacheError::Corrupt("numero di nodi non valido".to_string()))?;
    Ok(ScanMeta { path: path.to_path_buf(), root, created, nodes })
}

/// Scansioni archiviate in `dir`, dalla più recente; i file illeggibili sono ignorati.
pub fn list_in(dir: &Path) -> Vec<ScanMeta> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut scans: Vec<ScanMeta> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == EXTENSION))
        .filter_map(|path| {
            let mut reader = BufReader::new(File::open(&path).ok()?);
            read_header(&mut reader, &path).ok()
        })
        .collect();
    scans.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.path.cmp(&b.path)));
    scans
}

/// File più recente dell'archivio, deciso dalla data nel nome: anche se l'intestazione è rovinata
/// viene scelto, così `load` può segnalare l'errore invece di ignorarlo in silenzio.
pub fn newest_file(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == EXTENSION))
        .filter_map(|path| {
            let created: u64 = path.file_stem()?.to_str()?.rsplit('-').next()?.parse().ok()?;
            Some((created, path))
        })
        .max()
        .map(|(_, path)| path)
}

fn prune_in(dir: &Path, root: &str, keep: usize) {
    for old in list_in(dir).into_iter().filter(|scan| scan.root == root).skip(keep) {
        let _ = fs::remove_file(old.path);
    }
}

/// Carica una scansione archiviata; verifica numero di nodi, genitori e radice.
pub fn load(path: &Path) -> Result<(ScanMeta, DirTree), CacheError> {
    let mut reader = BufReader::new(File::open(path)?);
    let meta = read_header(&mut reader, path)?;
    if meta.nodes == 0 {
        return Err(CacheError::Corrupt("nessun nodo".to_string()));
    }
    let mut nodes = Vec::with_capacity(meta.nodes.min(10_000_000));
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let mut parts = line.splitn(5, '\t');
        let corrupt = || CacheError::Corrupt(format!("riga {} non valida", index + 1));
        let parent: u32 = parts.next().and_then(|text| text.parse().ok()).ok_or_else(corrupt)?;
        let is_dir = match parts.next() {
            Some("d") => true,
            Some("f") => false,
            _ => return Err(corrupt()),
        };
        let own_size: u64 = parts.next().and_then(|text| text.parse().ok()).ok_or_else(corrupt)?;
        let mtime = match parts.next() {
            Some("-") => None,
            Some(text) => Some(text.parse().map_err(|_| corrupt())?),
            None => return Err(corrupt()),
        };
        let name = unescape(parts.next().ok_or_else(corrupt)?)?;
        let valid_parent = if index == 0 { parent == NO_PARENT } else { (parent as usize) < meta.nodes };
        if !valid_parent {
            return Err(corrupt());
        }
        nodes.push(DirNode::new(name, parent, is_dir, own_size).with_mtime(mtime));
    }
    if nodes.len() != meta.nodes {
        return Err(CacheError::Corrupt("numero di nodi diverso da quello dichiarato".to_string()));
    }
    Ok((meta, DirTree::from_nodes(nodes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DirTree {
        let mut tree = DirTree::new_root("/radice\tstrana".to_string(), 0);
        tree.insert(1, DirNode::new("a\\b\nc".to_string(), 0, true, 0));
        tree.insert(2, DirNode::new("città 日本".to_string(), 1, false, 300).with_mtime(Some(42)));
        tree.insert(3, DirNode::new("x".to_string(), 0, false, 7));
        tree
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdv-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn salva_e_ricarica_lo_stesso_albero() {
        let dir = temp_dir("roundtrip");
        let path = save_in(&dir, &sample(), 1000).unwrap();
        let (meta, tree) = load(&path).unwrap();
        assert_eq!((meta.root.as_str(), meta.created, meta.nodes), ("/radice\tstrana", 1000, 4));
        assert_eq!(tree.len(), 4);
        assert_eq!(tree.total_size(), 307);
        assert_eq!(tree.node(1).name, "a\\b\nc");
        assert_eq!(tree.node(2).mtime, Some(42));
        assert_eq!(tree.node(3).mtime, None);
        assert_eq!(list_in(&dir).len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn mantiene_solo_le_ultime_scansioni_per_radice() {
        let dir = temp_dir("prune");
        for created in 1..=KEEP_PER_ROOT as u64 + 2 {
            save_in(&dir, &sample(), created).unwrap();
        }
        let scans = list_in(&dir);
        assert_eq!(scans.len(), KEEP_PER_ROOT);
        assert_eq!(scans[0].created, KEEP_PER_ROOT as u64 + 2);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn versione_diversa_e_contenuto_corrotto_sono_errori_non_panic() {
        let dir = temp_dir("errors");
        fs::create_dir_all(&dir).unwrap();
        let cases = [
            ("v2.scan", "MDVSCAN 2\n"),
            ("vuoto.scan", ""),
            ("altro.scan", "ciao\n"),
            ("troncato.scan", "MDVSCAN 1\nroot\t/r\ncreated\t1\nnodes\t3\n4294967295\td\t0\t-\t/r\n"),
            ("genitore.scan", "MDVSCAN 1\nroot\t/r\ncreated\t1\nnodes\t2\n4294967295\td\t0\t-\t/r\n9\tf\t1\t-\tx\n"),
            ("riga.scan", "MDVSCAN 1\nroot\t/r\ncreated\t1\nnodes\t1\nrotta\n"),
            ("escape.scan", "MDVSCAN 1\nroot\t/r\ncreated\t1\nnodes\t1\n4294967295\td\t0\t-\t/r\\q\n"),
        ];
        for (name, content) in cases {
            fs::write(dir.join(name), content).unwrap();
            assert!(load(&dir.join(name)).is_err(), "{name} doveva fallire");
        }
        assert!(matches!(load(&dir.join("v2.scan")), Err(CacheError::Version(2))));
        assert!(matches!(load(&dir.join("non-esiste.scan")), Err(CacheError::Io(_))));
        let _ = fs::remove_dir_all(dir);
    }
}
