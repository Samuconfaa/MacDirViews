use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

/// Voce letta dal disco per allineare una cartella dell'albero (vedi `DirTree::resync_dir`).
#[derive(Debug, Clone)]
pub struct EntryInfo {
    pub name: String,
    pub is_dir: bool,
    pub own_size: u64,
    pub mtime: Option<u64>,
}

/// Cosa è cambiato in un allineamento: serve alla UI per ripulire cronologia e selezione.
#[derive(Debug, Default, Clone)]
pub struct Resync {
    pub changed: bool,
    /// Tutti gli id usciti dall'albero (sottoalberi inclusi).
    pub removed: Vec<u32>,
    /// Cartelle nuove, il cui contenuto non è ancora stato letto.
    pub new_dirs: Vec<u32>,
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

    /// Id del nodo raggiunto da `path`, che deve stare sotto la radice scansionata.
    pub fn find_by_path(&self, path: &Path) -> Option<u32> {
        let relative = path.strip_prefix(Path::new(&self.nodes.first()?.name)).ok()?;
        let mut current = ROOT_ID;
        for component in relative.components() {
            let name = component.as_os_str().to_string_lossy();
            current = *self.node(current).children.iter().find(|&&child| self.node(child).name == name)?;
        }
        Some(current)
    }

    /// Somma `new - old` a `id` e a tutti i suoi antenati.
    fn adjust_size(&mut self, id: u32, old: u64, new: u64) {
        let mut current = id;
        while current != NO_PARENT {
            let node = &mut self.nodes[current as usize];
            node.size = if new >= old { node.size + (new - old) } else { node.size.saturating_sub(old - new) };
            current = node.parent;
        }
    }

    /// Allinea i figli diretti di `id` a `entries` (letti dal disco): toglie quelli spariti,
    /// aggiunge i nuovi e aggiorna dimensione e data degli esistenti, senza toccare il resto
    /// dell'albero. Idempotente: ripetuto con le stesse voci non cambia nulla.
    pub fn resync_dir(&mut self, id: u32, entries: Vec<EntryInfo>) -> Resync {
        let mut report = Resync::default();
        let detached = id != ROOT_ID && self.nodes.get(id as usize).is_none_or(|node| node.parent == NO_PARENT);
        if detached || !self.nodes[id as usize].is_dir {
            return report;
        }
        let existing: HashMap<String, u32> =
            self.nodes[id as usize].children.iter().map(|&child| (self.nodes[child as usize].name.clone(), child)).collect();
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            seen.insert(entry.name.clone());
            match existing.get(&entry.name).copied() {
                Some(child) if self.nodes[child as usize].is_dir == entry.is_dir => {
                    let node = &mut self.nodes[child as usize];
                    let (old_size, old_mtime) = (node.own_size, node.mtime);
                    node.own_size = entry.own_size;
                    node.mtime = entry.mtime;
                    if old_size != entry.own_size || old_mtime != entry.mtime {
                        report.changed = true;
                    }
                    self.adjust_size(child, old_size, entry.own_size);
                }
                other => {
                    if let Some(child) = other {
                        report.removed.extend(self.subtree_ids(child));
                        self.remove(child);
                    }
                    let new_id = self.nodes.len() as u32;
                    let node = DirNode::new(entry.name, id, entry.is_dir, entry.own_size).with_mtime(entry.mtime);
                    self.insert(new_id, node);
                    if entry.is_dir {
                        report.new_dirs.push(new_id);
                    }
                    report.changed = true;
                }
            }
        }
        for (name, child) in existing {
            if !seen.contains(&name) {
                report.removed.extend(self.subtree_ids(child));
                self.remove(child);
                report.changed = true;
            }
        }
        report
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

    fn entry(name: &str, is_dir: bool, size: u64) -> EntryInfo {
        EntryInfo { name: name.into(), is_dir, own_size: size, mtime: None }
    }

    #[test]
    fn il_percorso_si_risolve_in_un_nodo() {
        let tree = sample();
        assert_eq!(tree.find_by_path(Path::new("/radice/a/f1")), Some(2));
        assert_eq!(tree.find_by_path(Path::new("/radice")), Some(0));
        assert_eq!(tree.find_by_path(Path::new("/radice/zz")), None);
        assert_eq!(tree.find_by_path(Path::new("/altro")), None);
    }

    #[test]
    fn l_allineamento_aggiunge_toglie_e_ridimensiona() {
        let mut tree = sample();
        // a: f1 cresce da 100 a 300, nasce f3 (40); radice: f2 sparisce.
        let report = tree.resync_dir(1, vec![entry("f1", false, 300), entry("f3", false, 40)]);
        assert!(report.changed && report.removed.is_empty());
        assert_eq!(tree.node(1).size, 340);
        assert_eq!(tree.total_size(), 390);
        let report = tree.resync_dir(0, vec![entry("a", true, 0)]);
        assert_eq!(report.removed, vec![3]);
        assert_eq!(tree.total_size(), 340);
    }

    #[test]
    fn l_allineamento_e_idempotente_e_segnala_le_cartelle_nuove() {
        let mut tree = sample();
        let entries = vec![entry("a", true, 0), entry("f2", false, 50), entry("nuova", true, 0)];
        let report = tree.resync_dir(0, entries.clone());
        assert!(report.changed);
        assert_eq!(report.new_dirs.len(), 1);
        assert!(!tree.resync_dir(0, entries).changed);
    }

    #[test]
    fn un_file_che_diventa_cartella_sostituisce_il_nodo() {
        let mut tree = sample();
        let report = tree.resync_dir(0, vec![entry("a", true, 0), entry("f2", true, 0)]);
        assert_eq!(report.removed, vec![3]);
        assert_eq!(report.new_dirs.len(), 1);
        assert_eq!(tree.total_size(), 100);
    }

    #[test]
    fn un_nodo_staccato_non_si_allinea() {
        let mut tree = sample();
        tree.remove(1);
        assert!(!tree.resync_dir(1, vec![entry("x", false, 9)]).changed);
        assert_eq!(tree.total_size(), 50);
    }
}
