use std::collections::HashSet;

use crate::constants::{MAX_BLOCKS, MAX_TREE_ROWS};
use crate::scanner::tree::DirTree;
use crate::strings;
use crate::utils::color::color_for_name;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn area(&self) -> f64 {
        self.w * self.h
    }
}

/// Un rettangolo della treemap, legato al nodo di `DirTree` che rappresenta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub id: u32,
    pub size: u64,
    pub rect: Rect,
}

/// Elemento da disegnare nella treemap: copia dei dati di un nodo, così la UI non tiene il lock dell'albero.
#[derive(Debug, Clone, PartialEq)]
pub struct TreemapItem {
    /// Nodo di `DirTree`; `None` per il blocco aggregato "altri".
    pub id: Option<u32>,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub color: [u8; 3],
}

const OTHERS_COLOR: [u8; 3] = [110, 110, 118];

/// Figli di `dir_id` con la dimensione da mostrare (quella efficace se c'è un'analisi), senza i
/// nascosti (dimensione 0), dal maggiore al minore.
fn visible_children(tree: &DirTree, dir_id: u32, sizes: Option<&[u64]>) -> Vec<(u32, u64)> {
    let size_of = |id: u32| match sizes {
        Some(sizes) => sizes.get(id as usize).copied().unwrap_or(0),
        None => tree.node(id).size,
    };
    let mut children: Vec<(u32, u64)> = tree
        .node(dir_id)
        .children
        .iter()
        .map(|&id| (id, size_of(id)))
        .filter(|&(_, size)| size > 0)
        .collect();
    children.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| tree.node(a.0).name.cmp(&tree.node(b.0).name)));
    children
}

/// Gli elementi della treemap per i figli di `dir_id`: i `MAX_BLOCKS` più grandi, più un blocco
/// "altri" con la somma dei restanti. I figli a dimensione 0 (o nascosti dai filtri) sono omessi.
pub fn build_items(tree: &DirTree, dir_id: u32, sizes: Option<&[u64]>) -> Vec<TreemapItem> {
    let children = visible_children(tree, dir_id, sizes);
    let mut items: Vec<TreemapItem> = children
        .iter()
        .take(MAX_BLOCKS)
        .map(|&(id, size)| {
            let node = tree.node(id);
            TreemapItem {
                id: Some(id),
                name: node.name.clone(),
                size,
                is_dir: node.is_dir,
                color: color_for_name(&node.name, node.is_dir),
            }
        })
        .collect();
    let rest = children.get(MAX_BLOCKS..).unwrap_or_default();
    if !rest.is_empty() {
        items.push(TreemapItem {
            id: None,
            name: strings::others_label(rest.len()),
            size: rest.iter().map(|&(_, size)| size).sum(),
            is_dir: false,
            color: OTHERS_COLOR,
        });
    }
    items
}

/// Riga della vista Albero: copia dei dati di un nodo, così la UI non tiene il lock dell'albero.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRow {
    pub id: u32,
    pub depth: usize,
    pub name: String,
    pub size: u64,
    /// Quota della dimensione rispetto al genitore, 0.0..=1.0.
    pub fraction: f32,
    pub is_dir: bool,
    /// Vero se il nodo è una cartella con almeno un figlio visibile.
    pub expandable: bool,
    pub expanded: bool,
    pub color: [u8; 3],
}

/// Righe dell'albero sotto `dir_id`, in ordine di visita: le cartelle in `expanded` mostrano i figli.
/// Si ferma a `MAX_TREE_ROWS` righe.
pub fn build_tree_rows(
    tree: &DirTree,
    dir_id: u32,
    expanded: &HashSet<u32>,
    sizes: Option<&[u64]>,
) -> Vec<TreeRow> {
    let size_of = |id: u32| match sizes {
        Some(sizes) => sizes.get(id as usize).copied().unwrap_or(0),
        None => tree.node(id).size,
    };
    let mut rows = Vec::new();
    // Le pile contengono (id, profondità, dimensione del genitore), il più grande in cima.
    let mut stack: Vec<(u32, usize, u64)> = Vec::new();
    let push_children = |stack: &mut Vec<(u32, usize, u64)>, parent: u32, depth: usize| {
        let parent_size = size_of(parent);
        for (id, _) in visible_children(tree, parent, sizes).into_iter().rev() {
            stack.push((id, depth, parent_size));
        }
    };
    push_children(&mut stack, dir_id, 0);
    while let Some((id, depth, parent_size)) = stack.pop() {
        if rows.len() >= MAX_TREE_ROWS {
            break;
        }
        let node = tree.node(id);
        let size = size_of(id);
        let expandable = node.is_dir && node.children.iter().any(|&child| size_of(child) > 0);
        let is_expanded = expandable && expanded.contains(&id);
        rows.push(TreeRow {
            id,
            depth,
            name: node.name.clone(),
            size,
            fraction: if parent_size == 0 { 0.0 } else { (size as f64 / parent_size as f64) as f32 },
            is_dir: node.is_dir,
            expandable,
            expanded: is_expanded,
            color: color_for_name(&node.name, node.is_dir),
        });
        if is_expanded {
            push_children(&mut stack, id, depth + 1);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::tree::{DirNode, ROOT_ID};

    fn tree_with_files(sizes: &[u64]) -> DirTree {
        let mut tree = DirTree::new_root("/r".into(), 0);
        for (i, &size) in sizes.iter().enumerate() {
            tree.insert(i as u32 + 1, DirNode::new(format!("f{i}"), ROOT_ID, false, size));
        }
        tree
    }

    #[test]
    fn meno_di_cinquanta_figli_nessun_blocco_altri() {
        let items = build_items(&tree_with_files(&[5, 3, 9]), ROOT_ID, None);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].size, 9);
        assert!(items.iter().all(|item| item.id.is_some()));
    }

    #[test]
    fn oltre_cinquanta_figli_i_restanti_finiscono_in_altri() {
        let sizes: Vec<u64> = (1..=60).collect();
        let items = build_items(&tree_with_files(&sizes), ROOT_ID, None);
        assert_eq!(items.len(), MAX_BLOCKS + 1);
        let others = items.last().unwrap();
        assert_eq!(others.id, None);
        assert_eq!(others.size, (1..=10).sum::<u64>());
        assert_eq!(items.iter().map(|i| i.size).sum::<u64>(), sizes.iter().sum::<u64>());
    }

    #[test]
    fn i_figli_a_dimensione_zero_sono_omessi() {
        let items = build_items(&tree_with_files(&[0, 4, 0]), ROOT_ID, None);
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn cartella_vuota_non_ha_elementi() {
        assert!(build_items(&tree_with_files(&[]), ROOT_ID, None).is_empty());
    }

    #[test]
    fn le_dimensioni_efficaci_nascondono_e_riordinano() {
        let tree = tree_with_files(&[5, 3, 9]);
        let sizes = [17, 0, 3, 8];
        let items = build_items(&tree, ROOT_ID, Some(&sizes));
        assert_eq!(items.iter().map(|i| i.size).collect::<Vec<_>>(), vec![8, 3]);
    }

    /// 0 radice; 1 cartella "a" (10) con file 2 (6) e 3 (4); 4 file (30) nella radice.
    fn tree_for_rows() -> DirTree {
        let mut tree = DirTree::new_root("/r".into(), 0);
        tree.insert(1, DirNode::new("a".into(), ROOT_ID, true, 0));
        tree.insert(2, DirNode::new("g".into(), 1, false, 6));
        tree.insert(3, DirNode::new("h".into(), 1, false, 4));
        tree.insert(4, DirNode::new("z".into(), ROOT_ID, false, 30));
        tree
    }

    #[test]
    fn l_albero_mostra_solo_le_cartelle_espanse() {
        let tree = tree_for_rows();
        let rows = build_tree_rows(&tree, ROOT_ID, &HashSet::new(), None);
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![4, 1]);
        assert!(rows[1].expandable && !rows[1].expanded && !rows[0].expandable);
        let rows = build_tree_rows(&tree, ROOT_ID, &HashSet::from([1]), None);
        assert_eq!(rows.iter().map(|r| (r.id, r.depth)).collect::<Vec<_>>(), vec![(4, 0), (1, 0), (2, 1), (3, 1)]);
        assert!((rows[2].fraction - 0.6).abs() < 1e-6);
        assert!((rows[0].fraction - 0.75).abs() < 1e-6);
    }

    #[test]
    fn l_albero_rispetta_i_filtri() {
        let tree = tree_for_rows();
        let sizes = [6, 6, 6, 0, 0];
        let rows = build_tree_rows(&tree, ROOT_ID, &HashSet::from([1]), Some(&sizes));
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![1, 2]);
    }
}
