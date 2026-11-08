use crate::constants::MAX_BLOCKS;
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

/// Gli elementi della treemap per i figli di `dir_id`: i `MAX_BLOCKS` più grandi, più un blocco
/// "altri" con la somma dei restanti. I figli a dimensione 0 non hanno area e sono omessi.
pub fn build_items(tree: &DirTree, dir_id: u32) -> Vec<TreemapItem> {
    let children: Vec<u32> = tree
        .children_by_size(dir_id)
        .into_iter()
        .filter(|&id| tree.node(id).size > 0)
        .collect();
    let mut items: Vec<TreemapItem> = children
        .iter()
        .take(MAX_BLOCKS)
        .map(|&id| {
            let node = tree.node(id);
            TreemapItem {
                id: Some(id),
                name: node.name.clone(),
                size: node.size,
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
            size: rest.iter().map(|&id| tree.node(id).size).sum(),
            is_dir: false,
            color: OTHERS_COLOR,
        });
    }
    items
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
        let items = build_items(&tree_with_files(&[5, 3, 9]), ROOT_ID);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].size, 9);
        assert!(items.iter().all(|item| item.id.is_some()));
    }

    #[test]
    fn oltre_cinquanta_figli_i_restanti_finiscono_in_altri() {
        let sizes: Vec<u64> = (1..=60).collect();
        let items = build_items(&tree_with_files(&sizes), ROOT_ID);
        assert_eq!(items.len(), MAX_BLOCKS + 1);
        let others = items.last().unwrap();
        assert_eq!(others.id, None);
        assert_eq!(others.size, (1..=10).sum::<u64>());
        assert_eq!(items.iter().map(|i| i.size).sum::<u64>(), sizes.iter().sum::<u64>());
    }

    #[test]
    fn i_figli_a_dimensione_zero_sono_omessi() {
        let items = build_items(&tree_with_files(&[0, 4, 0]), ROOT_ID);
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn cartella_vuota_non_ha_elementi() {
        assert!(build_items(&tree_with_files(&[]), ROOT_ID).is_empty());
    }
}
