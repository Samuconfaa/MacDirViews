use std::path::PathBuf;

pub const ROOT_ID: u32 = 0;
pub const NO_PARENT: u32 = u32::MAX;

#[derive(Debug, Clone)]
pub struct DirNode {
    /// Nome del nodo; per la radice è il percorso completo scansionato.
    pub name: String,
    pub parent: u32,
    pub is_dir: bool,
    /// Dimensione reale su disco del solo nodo (senza figli).
    pub own_size: u64,
    /// Dimensione cumulativa: `own_size` più quella di tutti i discendenti.
    pub size: u64,
    pub children: Vec<u32>,
    /// Ultima modifica in secondi dall'epoca Unix; `None` se illeggibile.
    pub mtime: Option<u64>,
}

impl DirNode {
    pub fn new(name: String, parent: u32, is_dir: bool, own_size: u64) -> Self {
        Self { name, parent, is_dir, own_size, size: own_size, children: Vec::new(), mtime: None }
    }

    pub fn with_mtime(mut self, mtime: Option<u64>) -> Self {
        self.mtime = mtime;
        self
    }

    /// Segnaposto per un id non ancora ricevuto: non è collegato a nessun genitore.
    fn placeholder() -> Self {
        Self::new(String::new(), NO_PARENT, true, 0)
    }
}

/// Albero delle cartelle in un'arena: i nodi si riferiscono tra loro per indice (`u32`).
/// Il nodo 0 è la radice.
#[derive(Debug, Clone)]
pub struct DirTree {
    nodes: Vec<DirNode>,
}

impl DirTree {
    /// Albero con la sola radice; i nodi si aggiungono poi con `insert`.
    pub fn new_root(name: String, own_size: u64) -> Self {
        Self { nodes: vec![DirNode::new(name, NO_PARENT, true, own_size)] }
    }

    /// Inserisce il nodo `id` (con `parent` valorizzato), lo collega al genitore e somma la sua
    /// dimensione a tutti gli antenati. Il genitore deve essere già presente: lo scanner invia
    /// il batch di una cartella prima di accodarne le sottocartelle. Gli id possono arrivare
    /// in disordine: quelli mancanti restano segnaposto finché non arrivano.
    pub fn insert(&mut self, id: u32, node: DirNode) {
        let index = id as usize;
        if self.nodes.len() <= index {
            self.nodes.resize_with(index + 1, DirNode::placeholder);
        }
        let (parent, size) = (node.parent, node.own_size);
        self.nodes[index] = node;
        if parent == NO_PARENT {
            return;
        }
        self.nodes[parent as usize].children.push(id);
        let mut ancestor = parent;
        while ancestor != NO_PARENT {
            let node = &mut self.nodes[ancestor as usize];
            node.size += size;
            ancestor = node.parent;
        }
    }

    /// Costruisce l'albero da nodi con `parent` valorizzato (`nodes[0]` è la radice):
    /// collega i figli e calcola le dimensioni cumulative.
    pub fn from_nodes(nodes: Vec<DirNode>) -> Self {
        let mut tree = Self { nodes };
        tree.link_children();
        tree.rebuild_cumulative_sizes();
        tree
    }

    fn link_children(&mut self) {
        for node in &mut self.nodes {
            node.children.clear();
        }
        for id in 1..self.nodes.len() {
            let parent = self.nodes[id].parent;
            if parent != NO_PARENT {
                self.nodes[parent as usize].children.push(id as u32);
            }
        }
    }

    /// Ricalcola `size` di ogni nodo da `own_size` e dai figli, senza ricorsione.
    pub fn rebuild_cumulative_sizes(&mut self) {
        let mut order = Vec::with_capacity(self.nodes.len());
        let mut stack = vec![ROOT_ID];
        while let Some(id) = stack.pop() {
            order.push(id);
            stack.extend_from_slice(&self.nodes[id as usize].children);
        }
        for &id in order.iter().rev() {
            let node = &self.nodes[id as usize];
            let total = node.own_size
                + node.children.iter().map(|&child| self.nodes[child as usize].size).sum::<u64>();
            self.nodes[id as usize].size = total;
        }
    }

    pub fn node(&self, id: u32) -> &DirNode {
        &self.nodes[id as usize]
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn total_size(&self) -> u64 {
        self.nodes.first().map_or(0, |root| root.size)
    }

    /// Percorso completo di un nodo, ricostruito risalendo fino alla radice.
    pub fn path_of(&self, id: u32) -> PathBuf {
        let mut names = Vec::new();
        let mut current = id;
        while current != NO_PARENT {
            let node = self.node(current);
            names.push(node.name.as_str());
            current = node.parent;
        }
        names.iter().rev().collect()
    }

    /// Nodi dalla radice fino a `id` incluso (utile per il breadcrumb).
    pub fn ancestors(&self, id: u32) -> Vec<u32> {
        let mut chain = Vec::new();
        let mut current = id;
        while current != NO_PARENT {
            chain.push(current);
            current = self.node(current).parent;
        }
        chain.reverse();
        chain
    }

    /// `id` e tutti i suoi discendenti.
    pub fn subtree_ids(&self, id: u32) -> Vec<u32> {
        let mut ids = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            ids.push(current);
            stack.extend_from_slice(&self.node(current).children);
        }
        ids
    }

    /// Stacca `id` dal genitore e sottrae la sua dimensione a tutti gli antenati, senza riscansione.
    /// I nodi restano nell'arena (gli id non si riusano) ma non sono più raggiungibili.
    /// La radice e gli id sconosciuti o già rimossi sono ignorati; ritorna se qualcosa è cambiato.
    pub fn remove(&mut self, id: u32) -> bool {
        if id == ROOT_ID || id as usize >= self.nodes.len() {
            return false;
        }
        let (parent, size) = (self.nodes[id as usize].parent, self.nodes[id as usize].size);
        if parent == NO_PARENT {
            return false;
        }
        self.nodes[parent as usize].children.retain(|&child| child != id);
        self.nodes[id as usize].parent = NO_PARENT;
        let mut ancestor = parent;
        while ancestor != NO_PARENT {
            let node = &mut self.nodes[ancestor as usize];
            node.size = node.size.saturating_sub(size);
            ancestor = node.parent;
        }
        true
    }

    /// Figli ordinati per dimensione decrescente (a parità, per nome).
    pub fn children_by_size(&self, id: u32) -> Vec<u32> {
        let mut children = self.node(id).children.clone();
        children.sort_by(|&a, &b| {
            let (a, b) = (self.node(a), self.node(b));
            b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name))
        });
        children
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DirTree {
        DirTree::from_nodes(vec![
            DirNode::new("/radice".into(), NO_PARENT, true, 0),
            DirNode::new("a".into(), 0, true, 0),
            DirNode::new("f1".into(), 1, false, 100),
            DirNode::new("f2".into(), 0, false, 50),
        ])
    }

    #[test]
    fn somma_le_dimensioni_verso_la_radice() {
        let tree = sample();
        assert_eq!(tree.node(1).size, 100);
        assert_eq!(tree.total_size(), 150);
    }

    #[test]
    fn ricostruisce_il_percorso() {
        assert_eq!(sample().path_of(2), PathBuf::from("/radice/a/f1"));
    }

    #[test]
    fn la_catena_degli_antenati_parte_dalla_radice() {
        let tree = sample();
        assert_eq!(tree.ancestors(2), vec![0, 1, 2]);
        assert_eq!(tree.ancestors(0), vec![0]);
    }

    #[test]
    fn ordina_i_figli_per_dimensione() {
        assert_eq!(sample().children_by_size(0), vec![1, 3]);
    }

    #[test]
    fn l_inserimento_incrementale_equivale_alla_costruzione_completa() {
        let mut tree = DirTree::new_root("/radice".into(), 0);
        tree.insert(1, DirNode::new("a".into(), 0, true, 0));
        tree.insert(3, DirNode::new("f2".into(), 0, false, 50));
        tree.insert(2, DirNode::new("f1".into(), 1, false, 100));
        assert_eq!(tree.node(1).size, 100);
        assert_eq!(tree.total_size(), 150);
        assert_eq!(tree.path_of(2), PathBuf::from("/radice/a/f1"));
        assert_eq!(tree.children_by_size(0), vec![1, 3]);
    }

    #[test]
    fn il_ricalcolo_e_idempotente() {
        let mut tree = sample();
        tree.rebuild_cumulative_sizes();
        assert_eq!(tree.total_size(), 150);
    }

    #[test]
    fn la_rimozione_sottrae_la_dimensione_agli_antenati() {
        let mut tree = sample();
        assert!(tree.remove(1));
        assert_eq!(tree.total_size(), 50);
        assert_eq!(tree.node(0).children, vec![3]);
    }

    #[test]
    fn la_rimozione_di_radice_ignoti_o_gia_rimossi_non_fa_nulla() {
        let mut tree = sample();
        assert!(!tree.remove(0));
        assert!(!tree.remove(99));
        assert!(tree.remove(2));
        assert!(!tree.remove(2));
        assert_eq!(tree.total_size(), 50);
        assert_eq!(tree.node(1).size, 0);
    }

    #[test]
    fn il_sottoalbero_include_i_discendenti() {
        let mut ids = sample().subtree_ids(1);
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2]);
    }
}
