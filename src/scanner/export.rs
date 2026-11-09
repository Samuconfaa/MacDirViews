//! Esportazione della scansione in CSV o JSON, scritta a mano (nessuna dipendenza).

use std::io::{self, Write};

use crate::scanner::compare::{Change, ChangeKind};
use crate::scanner::tree::{DirTree, ROOT_ID};
use crate::utils::format::fmt_iso_utc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Csv,
    Json,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

const KIND_DIR: &str = "cartella";
const KIND_FILE: &str = "file";

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", control as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn modified_text(mtime: Option<u64>) -> String {
    mtime.map(fmt_iso_utc).unwrap_or_default()
}

/// Scrive tutti i nodi (radice inclusa) in ordine di visita; ritorna quanti elementi sono stati scritti.
/// `created` è la data della scansione in secondi Unix (usata solo dal JSON).
pub fn write_tree(tree: &DirTree, created: u64, format: ExportFormat, out: &mut impl Write) -> io::Result<usize> {
    let mut count = 0;
    let mut stack = vec![ROOT_ID];
    match format {
        ExportFormat::Csv => writeln!(out, "percorso,tipo,dimensione_byte,modificato")?,
        ExportFormat::Json => {
            writeln!(out, "{{")?;
            writeln!(out, "  \"radice\": {},", json_string(&tree.node(ROOT_ID).name))?;
            writeln!(out, "  \"creata\": {},", json_string(&fmt_iso_utc(created)))?;
            writeln!(out, "  \"elementi\": [")?;
        }
    }
    while let Some(id) = stack.pop() {
        let node = tree.node(id);
        let path = tree.path_of(id).to_string_lossy().into_owned();
        let kind = if node.is_dir { KIND_DIR } else { KIND_FILE };
        let modified = modified_text(node.mtime);
        match format {
            ExportFormat::Csv => {
                writeln!(out, "{},{},{},{}", csv_field(&path), kind, node.size, csv_field(&modified))?;
            }
            ExportFormat::Json => {
                if count > 0 {
                    writeln!(out, ",")?;
                }
                write!(
                    out,
                    "    {{\"percorso\": {}, \"tipo\": \"{kind}\", \"dimensione\": {}, \"modificato\": {}}}",
                    json_string(&path),
                    node.size,
                    if modified.is_empty() { "null".to_string() } else { json_string(&modified) },
                )?;
            }
        }
        count += 1;
        stack.extend(node.children.iter().rev());
    }
    if format == ExportFormat::Json {
        writeln!(out, "\n  ]\n}}")?;
    }
    out.flush()?;
    Ok(count)
}

/// Scrive le differenze di un confronto in CSV.
pub fn write_changes_csv(changes: &[Change], out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "percorso,variazione,prima_byte,dopo_byte,delta_byte")?;
    for change in changes {
        let kind = match change.kind {
            ChangeKind::New => "nuova",
            ChangeKind::Removed => "rimossa",
            ChangeKind::Grown => "cresciuta",
            ChangeKind::Shrunk => "diminuita",
        };
        writeln!(
            out,
            "{},{kind},{},{},{}",
            csv_field(&change.path),
            change.old_size,
            change.new_size,
            change.delta()
        )?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::tree::DirNode;

    fn sample() -> DirTree {
        let mut tree = DirTree::new_root("/radice".to_string(), 0);
        tree.insert(1, DirNode::new("a,b".to_string(), 0, true, 0));
        tree.insert(2, DirNode::new("virgolette\"\ne".to_string(), 1, false, 100).with_mtime(Some(1_794_240_345)));
        tree.insert(3, DirNode::new("città — 日本\t".to_string(), 0, false, 50));
        tree
    }

    fn render(format: ExportFormat) -> (String, usize) {
        let mut buffer = Vec::new();
        let count = write_tree(&sample(), 0, format, &mut buffer).unwrap();
        (String::from_utf8(buffer).unwrap(), count)
    }

    #[test]
    fn il_csv_ha_intestazione_e_una_riga_per_nodo_con_escape() {
        let (text, count) = render(ExportFormat::Csv);
        assert_eq!(count, 4);
        assert!(text.starts_with("percorso,tipo,dimensione_byte,modificato\n"));
        // Il separatore dei percorsi dipende dal sistema: la radice resta com'è, i figli la seguono.
        let path = |parts: &[&str]| {
            let mut path = std::path::PathBuf::from("/radice");
            path.extend(parts);
            path.to_string_lossy().into_owned()
        };
        assert!(text.contains(&format!("\"{}\",cartella,100,", path(&["a,b"]))));
        assert!(text.contains(&format!("\"{}\",file,100,2026-11-09T16:05:45Z", path(&["a,b", "virgolette\"\"\ne"]))));
        assert!(text.contains(&format!("{},file,50,\n", path(&["città — 日本\t"]))));
    }

    #[test]
    fn il_json_e_ben_formato_con_escape_e_date_nulle() {
        let (text, count) = render(ExportFormat::Json);
        assert_eq!(count, 4);
        assert!(text.contains("\"radice\": \"/radice\""));
        assert!(text.contains("\\\"\\ne"));
        assert!(text.contains("città — 日本\\t"));
        assert!(text.contains("\"modificato\": null"));
        assert!(text.contains("\"modificato\": \"2026-11-09T16:05:45Z\""));
        assert!(!text.contains(",\n\n"));
    }

    #[test]
    fn i_caratteri_di_controllo_json_sono_in_escape() {
        assert_eq!(json_string("a\u{1}b"), "\"a\\u0001b\"");
    }

    #[test]
    fn il_csv_delle_differenze_riporta_il_delta() {
        let changes = vec![Change { path: "x/y".into(), kind: ChangeKind::Shrunk, old_size: 10, new_size: 4 }];
        let mut buffer = Vec::new();
        write_changes_csv(&changes, &mut buffer).unwrap();
        let text = String::from_utf8(buffer).unwrap();
        assert!(text.ends_with("x/y,diminuita,10,4,-6\n"));
    }
}
