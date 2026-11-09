//! Filtri (ricerca, soglia, età) e classifiche: logica pura sull'albero, senza UI.

use crate::constants::{TOP_DIRS, TOP_FILES};
use crate::scanner::tree::{DirTree, ROOT_ID};

const MB: f64 = 1024.0 * 1024.0;
const DAY_SECS: u64 = 86_400;
/// Posizioni dello slider della soglia: 0 = disattivata, 1 = 1 MB, `SIZE_STEP_MAX` = 100 000 MB.
pub const SIZE_STEP_MAX: u32 = 100;
const SIZE_DECADES: f64 = 5.0;

/// Soglia minima in byte per una posizione dello slider (scala logaritmica, 1 MB … 100 000 MB).
pub fn min_size_for_step(step: u32) -> u64 {
    if step == 0 {
        return 0;
    }
    let step = step.min(SIZE_STEP_MAX);
    let exponent = f64::from(step - 1) / f64::from(SIZE_STEP_MAX - 1) * SIZE_DECADES;
    (MB * 10f64.powf(exponent)) as u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgingFilter {
    #[default]
    Any,
    Days30,
    Months6,
    Year1,
}

impl AgingFilter {
    pub const ALL: [Self; 4] = [Self::Any, Self::Days30, Self::Months6, Self::Year1];

    /// Età minima in secondi; `None` per "Qualsiasi".
    pub fn min_age_secs(self) -> Option<u64> {
        match self {
            Self::Any => None,
            Self::Days30 => Some(30 * DAY_SECS),
            Self::Months6 => Some(182 * DAY_SECS),
            Self::Year1 => Some(365 * DAY_SECS),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    pub text: String,
    /// Posizione dello slider della soglia (0 = disattivata).
    pub size_step: u32,
    pub aging: AgingFilter,
}

impl Filters {
    pub fn is_active(&self) -> bool {
        !self.text.trim().is_empty() || self.size_step > 0 || self.aging != AgingFilter::Any
    }

    pub fn min_size(&self) -> u64 {
        min_size_for_step(self.size_step)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Voce di una classifica, con nome e percorso già pronti per il disegno.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankEntry {
    pub id: u32,
    pub size: u64,
    pub name: String,
    pub path: String,
}

/// Risultato di un'analisi: dimensioni "efficaci" per nodo e classifiche, calcolati insieme.
#[derive(Debug, Clone, Default)]
pub struct Analysis {
    /// Dimensione di ogni nodo considerando solo i file che passano i filtri; 0 = nodo nascosto.
    /// Senza filtri coincide con `DirTree::size`.
    pub sizes: Vec<u64>,
    pub top_dirs: Vec<RankEntry>,
    pub top_files: Vec<RankEntry>,
    /// File fermi da più di `unused_aging` (se i filtri non fissano un'età, 1 anno).
    pub unused: Vec<RankEntry>,
    pub unused_aging: AgingFilter,
    /// File che passano i filtri.
    pub matches: usize,
}

impl Analysis {
    pub fn size_of(&self, id: u32) -> u64 {
        self.sizes.get(id as usize).copied().unwrap_or(0)
    }
}

fn top_n(tree: &DirTree, mut items: Vec<(u32, u64)>, n: usize) -> Vec<RankEntry> {
    items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    items.truncate(n);
    items
        .into_iter()
        .map(|(id, size)| RankEntry {
            id,
            size,
            name: tree.node(id).name.clone(),
            path: tree.path_of(id).display().to_string(),
        })
        .collect()
}

/// Un file passa se il suo nome (o quello di un antenato) contiene il testo, supera la soglia
/// e ha l'età richiesta. I file senza data di modifica non passano il filtro età.
pub fn analyze(tree: &DirTree, filters: &Filters, now_secs: u64) -> Analysis {
    let needle = filters.text.trim().to_lowercase();
    let min_size = filters.min_size();
    let active = filters.is_active();
    let unused_aging = if filters.aging == AgingFilter::Any { AgingFilter::Year1 } else { filters.aging };
    let unused_age = unused_aging.min_age_secs().unwrap_or(0);
    let is_old = |mtime: Option<u64>, age: u64| mtime.is_some_and(|m| now_secs.saturating_sub(m) > age);

    let mut sizes = vec![0u64; tree.len()];
    let mut order = Vec::new();
    let mut stack = vec![(ROOT_ID, needle.is_empty())];
    while let Some((id, inherited)) = stack.pop() {
        order.push(id);
        let node = tree.node(id);
        let name_match =
            inherited || (id != ROOT_ID && node.name.to_lowercase().contains(&needle));
        if node.is_dir {
            stack.extend(node.children.iter().map(|&child| (child, name_match)));
        } else if name_match
            && node.own_size > 0
            && node.own_size >= min_size
            && filters.aging.min_age_secs().is_none_or(|age| is_old(node.mtime, age))
        {
            sizes[id as usize] = node.own_size;
        }
    }

    let (mut dirs, mut files, mut unused) = (Vec::new(), Vec::new(), Vec::new());
    for &id in order.iter().rev() {
        let node = tree.node(id);
        if node.is_dir {
            let own = if active { 0 } else { node.own_size };
            let total = own + node.children.iter().map(|&child| sizes[child as usize]).sum::<u64>();
            sizes[id as usize] = total;
            if id != ROOT_ID && total > 0 {
                dirs.push((id, total));
            }
        } else if sizes[id as usize] > 0 {
            let size = sizes[id as usize];
            files.push((id, size));
            if is_old(node.mtime, unused_age) {
                unused.push((id, size));
            }
        }
    }
    Analysis {
        sizes,
        top_dirs: top_n(tree, dirs, TOP_DIRS),
        matches: files.len(),
        top_files: top_n(tree, files, TOP_FILES),
        unused: top_n(tree, unused, TOP_FILES),
        unused_aging,
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::tree::DirNode;

    const NOW: u64 = 100 * 365 * DAY_SECS;

    /// 0 radice; 1 cartella "docs"; 2 "Foto.png" (2 MB, vecchio 2 anni) in docs;
    /// 3 "note.txt" (10 B, recente) in docs; 4 "film.mkv" (5 MB, 40 giorni) nella radice;
    /// 5 cartella "vuota"; 6 "senza_data.bin" (3 MB, mtime ignoto).
    fn sample() -> DirTree {
        let mb = 1024 * 1024;
        let mut tree = DirTree::new_root("/r".into(), 0);
        tree.insert(1, DirNode::new("docs".into(), 0, true, 4096));
        tree.insert(2, DirNode::new("Foto.png".into(), 1, false, 2 * mb).with_mtime(Some(NOW - 730 * DAY_SECS)));
        tree.insert(3, DirNode::new("note.txt".into(), 1, false, 10).with_mtime(Some(NOW - DAY_SECS)));
        tree.insert(4, DirNode::new("film.mkv".into(), 0, false, 5 * mb).with_mtime(Some(NOW - 40 * DAY_SECS)));
        tree.insert(5, DirNode::new("vuota".into(), 0, true, 0));
        tree.insert(6, DirNode::new("senza_data.bin".into(), 0, false, 3 * mb));
        tree
    }

    #[test]
    fn senza_filtri_le_dimensioni_coincidono_con_l_albero() {
        let tree = sample();
        let analysis = analyze(&tree, &Filters::default(), NOW);
        for id in 0..tree.len() as u32 {
            assert_eq!(analysis.size_of(id), tree.node(id).size, "nodo {id}");
        }
        assert_eq!(analysis.matches, 4);
    }

    #[test]
    fn la_ricerca_ignora_le_maiuscole_e_nasconde_il_resto() {
        let filters = Filters { text: "FOTO".into(), ..Filters::default() };
        let analysis = analyze(&sample(), &filters, NOW);
        assert_eq!(analysis.size_of(2), 2 * 1024 * 1024);
        assert_eq!(analysis.size_of(1), 2 * 1024 * 1024);
        assert_eq!((analysis.size_of(3), analysis.size_of(4), analysis.size_of(5)), (0, 0, 0));
        assert_eq!(analysis.matches, 1);
    }

    #[test]
    fn il_nome_di_una_cartella_include_il_suo_contenuto() {
        let filters = Filters { text: "docs".into(), ..Filters::default() };
        let analysis = analyze(&sample(), &filters, NOW);
        assert_eq!(analysis.matches, 2);
        assert_eq!(analysis.size_of(1), 2 * 1024 * 1024 + 10);
    }

    #[test]
    fn la_soglia_scarta_i_file_piccoli() {
        let filters = Filters { size_step: 1, ..Filters::default() };
        let analysis = analyze(&sample(), &filters, NOW);
        assert_eq!(analysis.size_of(3), 0);
        assert_eq!(analysis.matches, 3);
    }

    #[test]
    fn il_filtro_eta_scarta_recenti_e_senza_data() {
        let filters = Filters { aging: AgingFilter::Year1, ..Filters::default() };
        let analysis = analyze(&sample(), &filters, NOW);
        assert_eq!(analysis.matches, 1);
        assert_eq!(analysis.top_files.iter().map(|e| (e.id, e.size)).collect::<Vec<_>>(), vec![(2, 2 * 1024 * 1024)]);
        let trenta_giorni = analyze(&sample(), &Filters { aging: AgingFilter::Days30, ..Filters::default() }, NOW);
        assert_eq!(trenta_giorni.matches, 2);
    }

    #[test]
    fn nessuna_corrispondenza_da_albero_vuoto() {
        let filters = Filters { text: "inesistente".into(), ..Filters::default() };
        let analysis = analyze(&sample(), &filters, NOW);
        assert_eq!(analysis.size_of(ROOT_ID), 0);
        assert!(analysis.top_files.is_empty() && analysis.top_dirs.is_empty());
    }

    #[test]
    fn classifiche_ordinate_e_limitate() {
        let mut tree = DirTree::new_root("/r".into(), 0);
        for i in 0..30u32 {
            tree.insert(i + 1, DirNode::new(format!("f{i}"), 0, false, u64::from(i + 1)));
        }
        let analysis = analyze(&tree, &Filters::default(), NOW);
        assert_eq!(analysis.top_files.len(), TOP_FILES);
        assert_eq!((analysis.top_files[0].id, analysis.top_files[0].size), (30, 30));
        assert!(analysis.top_files.windows(2).all(|w| w[0].size >= w[1].size));
    }

    #[test]
    fn inutilizzati_usano_un_anno_se_il_filtro_non_fissa_l_eta() {
        let analysis = analyze(&sample(), &Filters::default(), NOW);
        assert_eq!(analysis.unused_aging, AgingFilter::Year1);
        assert_eq!(analysis.unused.len(), 1);
        assert_eq!(analysis.unused[0].name, "Foto.png");
        assert_eq!(analysis.unused[0].path, std::path::Path::new("/r").join("docs").join("Foto.png").to_string_lossy());
    }

    #[test]
    fn la_soglia_logaritmica_ha_limiti_corretti() {
        assert_eq!(min_size_for_step(0), 0);
        assert_eq!(min_size_for_step(1), 1024 * 1024);
        assert_eq!(min_size_for_step(SIZE_STEP_MAX), 100_000 * 1024 * 1024);
        assert_eq!(min_size_for_step(SIZE_STEP_MAX + 50), min_size_for_step(SIZE_STEP_MAX));
        assert!((1..SIZE_STEP_MAX).all(|s| min_size_for_step(s) < min_size_for_step(s + 1)));
    }

    #[test]
    fn resetta_ripristina_i_filtri() {
        let mut filters = Filters { text: "x".into(), size_step: 5, aging: AgingFilter::Year1 };
        assert!(filters.is_active());
        filters.reset();
        assert!(!filters.is_active());
    }
}
