//! Confronto tra due scansioni della stessa radice: cartelle nuove, rimosse, cresciute e diminuite.

use std::collections::HashMap;

use crate::scanner::tree::{DirTree, ROOT_ID};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    New,
    Removed,
    Grown,
    Shrunk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Percorso relativo alla radice, con `/` come separatore.
    pub path: String,
    pub kind: ChangeKind,
    pub old_size: u64,
    pub new_size: u64,
}

impl Change {
    pub fn delta(&self) -> i64 {
        self.new_size as i64 - self.old_size as i64
    }
}

#[derive(Debug, Clone, Default)]
pub struct Comparison {
    pub old_total: u64,
    pub new_total: u64,
    /// Ordinate per variazione assoluta decrescente.
    pub changes: Vec<Change>,
}

impl Comparison {
    pub fn count(&self, kind: ChangeKind) -> usize {
        self.changes.iter().filter(|change| change.kind == kind).count()
    }
}

/// Dimensione di ogni cartella per percorso relativo; la radice ha chiave vuota.
fn dir_sizes(tree: &DirTree) -> HashMap<String, u64> {
    let mut sizes = HashMap::new();
    let mut stack = vec![(ROOT_ID, String::new())];
    while let Some((id, key)) = stack.pop() {
        let node = tree.node(id);
        for &child in &node.children {
            let child_node = tree.node(child);
            if child_node.is_dir {
                let child_key = if key.is_empty() {
                    child_node.name.clone()
                } else {
                    format!("{key}/{}", child_node.name)
                };
                stack.push((child, child_key));
            }
        }
        sizes.insert(key, node.size);
    }
    sizes
}

fn parent_key(key: &str) -> &str {
    key.rfind('/').map_or("", |index| &key[..index])
}

pub fn compare(old: &DirTree, new: &DirTree) -> Comparison {
    let old_sizes = dir_sizes(old);
    let new_sizes = dir_sizes(new);
    let mut changes = Vec::new();
    for (key, &new_size) in &new_sizes {
        if key.is_empty() {
            continue;
        }
        match old_sizes.get(key) {
            Some(&old_size) if old_size != new_size => {
                let kind = if new_size > old_size { ChangeKind::Grown } else { ChangeKind::Shrunk };
                changes.push(Change { path: key.clone(), kind, old_size, new_size });
            }
            Some(_) => {}
            // Una cartella nuova dentro una nuova è già compresa nella dimensione dell'antenato.
            None if old_sizes.contains_key(parent_key(key)) => {
                changes.push(Change { path: key.clone(), kind: ChangeKind::New, old_size: 0, new_size });
            }
            None => {}
        }
    }
    for (key, &old_size) in &old_sizes {
        if !key.is_empty() && !new_sizes.contains_key(key) && new_sizes.contains_key(parent_key(key)) {
            changes.push(Change { path: key.clone(), kind: ChangeKind::Removed, old_size, new_size: 0 });
        }
    }
    changes.sort_by(|a, b| b.delta().unsigned_abs().cmp(&a.delta().unsigned_abs()).then_with(|| a.path.cmp(&b.path)));
    Comparison {
        old_total: old_sizes.get("").copied().unwrap_or(0),
        new_total: new_sizes.get("").copied().unwrap_or(0),
        changes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::tree::DirNode;

    /// Albero: radice con le cartelle date (nome, genitore, dimensione del file contenuto).
    fn tree(dirs: &[(&str, u32, u64)]) -> DirTree {
        let mut tree = DirTree::new_root("/r".to_string(), 0);
        let mut next = 1;
        for &(name, parent, size) in dirs {
            tree.insert(next, DirNode::new(name.to_string(), parent, true, 0));
            if size > 0 {
                tree.insert(next + 1, DirNode::new(format!("f{next}"), next, false, size));
                next += 1;
            }
            next += 1;
        }
        tree
    }

    #[test]
    fn rileva_nuove_rimosse_cresciute_e_diminuite() {
        let old = tree(&[("a", 0, 100), ("b", 0, 50), ("c", 0, 30)]);
        let new = tree(&[("a", 0, 160), ("b", 0, 20), ("d", 0, 70)]);
        let result = compare(&old, &new);
        let find = |path: &str| result.changes.iter().find(|change| change.path == path).cloned();
        assert_eq!(find("a").unwrap().kind, ChangeKind::Grown);
        assert_eq!(find("a").unwrap().delta(), 60);
        assert_eq!(find("b").unwrap().kind, ChangeKind::Shrunk);
        assert_eq!(find("c").unwrap().kind, ChangeKind::Removed);
        assert_eq!(find("c").unwrap().delta(), -30);
        assert_eq!(find("d").unwrap().kind, ChangeKind::New);
        assert_eq!((result.old_total, result.new_total), (180, 250));
        assert_eq!(result.changes[0].path, "d");
        assert_eq!(result.count(ChangeKind::Grown), 1);
    }

    #[test]
    fn una_cartella_nuova_non_elenca_i_discendenti() {
        let old = tree(&[("a", 0, 10)]);
        let new = tree(&[("a", 0, 10), ("n", 0, 5), ("m", 3, 7)]);
        let result = compare(&old, &new);
        let paths: Vec<_> = result.changes.iter().map(|change| change.path.as_str()).collect();
        assert_eq!(paths, vec!["n"]);
    }

    #[test]
    fn scansioni_uguali_non_hanno_differenze() {
        let old = tree(&[("a", 0, 10)]);
        assert!(compare(&old, &old.clone()).changes.is_empty());
    }
}
