use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::app::block::{build_items, build_tree_rows};
use crate::app::filter::{analyze, now_secs};
use crate::app::{
    BreadcrumbEntry, DeleteResult, DiskResult, MacDirViewsApp, PendingDelete, ScanOutcome, Selection, ViewMode,
};
use crate::scanner::sync::SyncReport;
use crate::scanner::tree::{NO_PARENT, ROOT_ID};
use crate::scanner::walker;
use crate::strings;
use crate::system::deletion::{delete_path, DeleteMode, DeleteOutcome};
use crate::system::protection::home_dir;
use crate::system::{finder, protection};
use crate::utils::format::fmt_size;

/// Trasforma il testo del campo percorso in una cartella esistente: gestisce spazi, `~`,
/// percorso vuoto, inesistente o che punta a un file.
pub fn resolve_scan_path(input: &str) -> Result<PathBuf, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err(strings::ERR_EMPTY_PATH.to_string());
    }
    let path = match input.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            let home = home_dir().ok_or_else(|| strings::ERR_NO_HOME.to_string())?;
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(input),
    };
    match fs::metadata(&path) {
        Err(_) => Err(strings::err_not_found(&path.display().to_string())),
        Ok(metadata) if !metadata.is_dir() => Err(strings::err_not_a_dir(&path.display().to_string())),
        Ok(_) => Ok(path),
    }
}

/// La radice porta il percorso completo: nel breadcrumb basta l'ultimo componente.
fn breadcrumb_name(name: &str, id: u32) -> String {
    if id != ROOT_ID {
        return name.to_string();
    }
    std::path::Path::new(name)
        .file_name()
        .map_or_else(|| name.to_string(), |last| last.to_string_lossy().into_owned())
}

/// Durante la scansione, con filtri attivi, l'analisi si ricalcola al massimo con questo intervallo.
const ANALYSIS_INTERVAL: Duration = Duration::from_secs(1);

impl MacDirViewsApp {
    pub fn start_scan_from_input(&mut self) {
        match resolve_scan_path(&self.path_input) {
            Ok(root) => self.start_scan(root),
            Err(message) => self.error_message = Some(message),
        }
    }

    pub fn start_scan_all(&mut self) {
        self.path_input = protection::system_root_path().display().to_string();
        self.start_scan_from_input();
    }

    /// Selettore di cartelle del sistema; se l'utente sceglie, la scansione parte subito.
    pub fn browse(&mut self) {
        let picked = rfd::FileDialog::new().set_title(strings::BROWSE_TITLE).pick_folder();
        if let Some(folder) = picked {
            self.path_input = folder.display().to_string();
            self.start_scan_from_input();
        }
    }

    /// Avvia la scansione in un thread. Un secondo avvio mentre la scansione è in corso è ignorato.
    pub fn start_scan(&mut self, root: PathBuf) {
        if self
            .scanning
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        self.stop_live_sync();
        self.error_message = None;
        self.cancel_flag.store(false, Ordering::Release);
        self.files_counter.store(0, Ordering::Release);
        self.items.clear();
        self.tree_rows.clear();
        self.expanded_tree_nodes.clear();
        self.analysis = None;
        self.last_analysis = None;
        self.no_filter_match = false;
        self.skipped.clear();
        self.total_size = 0;
        self.selected = None;
        self.has_data = false;
        self.is_empty = false;
        self.scan_finished = false;
        self.current_dir = ROOT_ID;
        self.back_stack.clear();
        self.forward_stack.clear();
        self.breadcrumb.clear();
        self.archive.from_cache = None;
        self.archive.current_created = None;
        self.scan_started = Some(Instant::now());
        self.scan_root = Some(root.clone());
        self.refresh_disk_usage(root.clone());
        self.status = strings::scanning(0, 0.0);

        let scanning = self.scanning.clone();
        let cancel = self.cancel_flag.clone();
        let counter = self.files_counter.clone();
        let tree = self.tree.clone();
        let outcome_slot = self.scan_outcome.clone();
        std::thread::spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| walker::scan(&root, &cancel, &counter, &tree)));
            let outcome = match result {
                Ok(Ok(summary)) => ScanOutcome::Finished(summary),
                Ok(Err(error)) => ScanOutcome::Failed(error.to_string()),
                Err(_) => ScanOutcome::Failed(strings::ERR_SCAN_PANIC.to_string()),
            };
            // Prima il risultato, poi il flag: quando la UI vede `scanning == false` il risultato c'è.
            *outcome_slot.lock() = Some(outcome);
            scanning.store(false, Ordering::Release);
        });
    }

    pub fn stop_scan(&mut self) {
        self.cancel_flag.store(true, Ordering::Release);
        self.status = strings::STOPPING.to_string();
    }

    /// Entra in una cartella: la corrente va in Indietro e Avanti viene svuotato. I file e gli id
    /// sconosciuti sono ignorati.
    pub fn navigate_to(&mut self, id: u32) {
        if id == self.current_dir || !self.is_dir(id) {
            return;
        }
        self.back_stack.push(self.current_dir);
        self.forward_stack.clear();
        self.set_current_dir(id);
    }

    pub fn go_back(&mut self) {
        if let Some(previous) = self.back_stack.pop() {
            self.forward_stack.push(self.current_dir);
            self.set_current_dir(previous);
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.forward_stack.pop() {
            self.back_stack.push(self.current_dir);
            self.set_current_dir(next);
        }
    }

    pub fn go_up(&mut self) {
        let parent = self.tree.lock().node(self.current_dir).parent;
        if parent != NO_PARENT {
            self.navigate_to(parent);
        }
    }

    fn is_dir(&self, id: u32) -> bool {
        let tree = self.tree.lock();
        (id as usize) < tree.len() && tree.node(id).is_dir
    }

    fn set_current_dir(&mut self, id: u32) {
        self.current_dir = id;
        self.update_watch_focus();
        self.selected = None;
        self.refresh();
    }

    /// Copia i dati della cartella corrente dall'albero condiviso e rilascia subito il lock:
    /// il disegno non lo tiene mai. L'analisi dei filtri si ricalcola qui, mai nel disegno.
    pub fn refresh(&mut self) {
        let tree = self.tree.lock();
        let filtering = self.filters.is_active();
        let scanning = self.is_scanning();
        let stale = self.analysis.is_none()
            || self.last_analysis.is_none_or(|last| scanning && last.elapsed() >= ANALYSIS_INTERVAL);
        if scanning && !filtering {
            self.analysis = None;
        } else if stale {
            self.analysis = Some(analyze(&tree, &self.filters, now_secs()));
            self.last_analysis = Some(Instant::now());
        }
        let sizes = self.analysis.as_ref().map(|analysis| analysis.sizes.as_slice());
        let breadcrumb: Vec<BreadcrumbEntry> = tree
            .ancestors(self.current_dir)
            .into_iter()
            .map(|id| BreadcrumbEntry { id, name: breadcrumb_name(&tree.node(id).name, id) })
            .collect();
        let items = build_items(&tree, self.current_dir, sizes);
        self.tree_rows = if self.view_mode.shows_tree() {
            build_tree_rows(&tree, self.current_dir, &self.expanded_tree_nodes, sizes)
        } else {
            Vec::new()
        };
        let total = tree.node(self.current_dir).size;
        drop(tree);
        self.no_filter_match = filtering && items.is_empty() && total > 0;
        self.has_data = !items.is_empty();
        self.is_empty = !self.has_data && self.scan_finished && !self.no_filter_match;
        self.items = items;
        self.total_size = total;
        self.breadcrumb = breadcrumb;
    }

    /// Cambia un filtro: ricalcola subito, anche durante la scansione.
    pub fn filters_changed(&mut self) {
        self.last_analysis = None;
        self.refresh();
    }

    pub fn reset_filters(&mut self) {
        self.filters.reset();
        self.filters_changed();
    }

    pub fn set_view_mode(&mut self, mode: ViewMode) {
        self.view_mode = mode;
        self.refresh();
    }

    /// Espande o comprime una cartella della vista Albero.
    pub fn toggle_expanded(&mut self, id: u32) {
        if !self.expanded_tree_nodes.remove(&id) {
            self.expanded_tree_nodes.insert(id);
        }
        self.refresh();
    }

    /// Porta alla cartella che contiene `id`, espande il percorso nell'albero e lo seleziona
    /// (usato dalle classifiche del pannello laterale).
    pub fn go_to_node(&mut self, id: u32) {
        let (parent, chain) = {
            let tree = self.tree.lock();
            if id as usize >= tree.len() {
                return;
            }
            let parent = tree.node(id).parent;
            (parent, tree.ancestors(id))
        };
        if parent == NO_PARENT {
            return;
        }
        self.navigate_to(parent);
        self.expanded_tree_nodes.extend(chain.iter().copied().filter(|&ancestor| ancestor != id));
        self.selected = Some(Selection::Node(id));
        self.refresh();
    }

    /// Percorso del nodo selezionato, se la selezione è un nodo dell'albero.
    pub fn selected_path(&self) -> Option<PathBuf> {
        match self.selected? {
            Selection::Node(id) => Some(self.tree.lock().path_of(id)),
            Selection::Others => None,
        }
    }

    /// Vero se l'elemento selezionato si può eliminare ora (non protetto, nessuna scansione o
    /// eliminazione in corso).
    pub fn can_delete_selected(&self) -> bool {
        !self.is_scanning()
            && !self.is_deleting()
            && self.pending_delete.is_none()
            && self.archive.from_cache.is_none()
            && self.selected_path().is_some_and(|path| !protection::is_deletion_forbidden(&path))
    }

    /// Prepara l'eliminazione dell'elemento selezionato e apre il dialog di conferma.
    pub fn request_delete(&mut self, mode: DeleteMode) {
        if self.is_scanning() {
            self.error_message = Some(strings::ERR_DELETE_BUSY.to_string());
            return;
        }
        let Some(Selection::Node(id)) = self.selected else { return };
        let (path, name, size, items) = {
            let tree = self.tree.lock();
            (tree.path_of(id), tree.node(id).name.clone(), tree.node(id).size, tree.subtree_ids(id).len())
        };
        if protection::is_deletion_forbidden(&path) {
            self.error_message = Some(strings::ERR_PROTECTED.to_string());
            return;
        }
        self.error_message = None;
        self.pending_delete = Some(PendingDelete { id, path, name, size, items, mode, acknowledged: false });
    }

    pub fn cancel_delete(&mut self) {
        self.pending_delete = None;
    }

    /// Esegue l'eliminazione confermata in un thread; l'esito arriva con `collect_delete_result`.
    pub fn confirm_delete(&mut self) {
        let Some(pending) = self.pending_delete.take() else { return };
        if self
            .deleting
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        self.error_message = None;
        self.status = strings::DELETING.to_string();
        let deleting = self.deleting.clone();
        let slot = self.delete_result.clone();
        std::thread::spawn(move || {
            let (path, mode) = (pending.path.clone(), pending.mode);
            let outcome = catch_unwind(AssertUnwindSafe(|| delete_path(&path, mode)))
                .unwrap_or_else(|_| Err(strings::ERR_DELETE_PANIC.to_string()));
            // Prima il risultato, poi il flag, come per la scansione.
            *slot.lock() = Some(DeleteResult { pending, outcome });
            deleting.store(false, Ordering::Release);
        });
    }

    /// Ritira l'esito dell'eliminazione (se pronto): in caso di successo aggiorna l'albero senza riscansione.
    pub fn collect_delete_result(&mut self) {
        let Some(DeleteResult { pending, outcome }) = self.delete_result.lock().take() else { return };
        match outcome {
            Ok(done) => {
                self.apply_deletion(pending.id);
                let size = fmt_size(pending.size);
                self.status = match done {
                    DeleteOutcome::Deleted => {
                        strings::deleted(&pending.name, &size, pending.mode == DeleteMode::Permanent)
                    }
                    DeleteOutcome::AlreadyGone => strings::already_gone(&pending.name),
                };
            }
            Err(message) => {
                eprintln!("{message}");
                self.error_message = Some(message);
                self.status = strings::STATUS_READY.to_string();
            }
        }
    }

    /// Toglie dall'albero il nodo eliminato, ripulisce cronologia e selezione e ridisegna.
    pub fn apply_deletion(&mut self, id: u32) {
        let removed = {
            let mut tree = self.tree.lock();
            let ids = tree.subtree_ids(id);
            tree.remove(id).then_some(ids)
        };
        if let Some(ids) = removed {
            self.back_stack.retain(|entry| !ids.contains(entry));
            self.forward_stack.retain(|entry| !ids.contains(entry));
            self.expanded_tree_nodes.retain(|entry| !ids.contains(entry));
        }
        self.last_analysis = None;
        self.selected = None;
        self.refresh();
        if let Some(root) = self.scan_root.clone() {
            self.refresh_disk_usage(root);
        }
    }

    /// Mostra l'elemento selezionato nel Finder; un errore finisce nel messaggio in alto.
    pub fn reveal_selected(&mut self) {
        let Some(path) = self.selected_path() else { return };
        if let Err(detail) = finder::reveal_in_file_manager(&path) {
            self.error_message = Some(strings::err_reveal_failed(&detail));
        }
    }

    /// Calcola capienza e volumi in un thread: `statvfs` su un volume lento non deve bloccare la UI.
    pub fn refresh_disk_usage(&mut self, path: PathBuf) {
        self.disk_target = path.clone();
        let slot = self.disk_result.clone();
        std::thread::spawn(move || {
            let usage = crate::system::disk::disk_usage(&path);
            let volumes = protection::list_volumes();
            *slot.lock() = Some(DiskResult { path, usage, volumes });
        });
    }

    /// Ritira il risultato del thread del disco; se riguarda un percorso ormai cambiato lo scarta.
    pub fn collect_disk_result(&mut self) {
        let Some(DiskResult { path, usage, volumes }) = self.disk_result.lock().take() else { return };
        self.volumes = volumes;
        if path != self.disk_target {
            return;
        }
        match usage {
            Ok(usage) => {
                self.disk_usage = Some(usage);
                self.disk_error = None;
            }
            Err(message) => {
                eprintln!("{message}");
                self.disk_usage = None;
                self.disk_error = Some(message);
            }
        }
    }

    /// Sceglie un volume dal menu: il campo percorso si riempie e la scansione parte.
    pub fn scan_volume(&mut self, path: PathBuf) {
        self.path_input = path.display().to_string();
        self.start_scan_from_input();
    }

    /// Windows: rilancia l'app elevata (UAC) e chiude questa istanza solo se il lancio è riuscito.
    #[cfg(windows)]
    pub fn restart_as_admin(&mut self) {
        match crate::system::process::restart_as_admin() {
            Ok(()) => {
                if let Some(ctx) = &self.repaint_ctx {
                    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                }
            }
            Err(message) => self.error_message = Some(message),
        }
    }

    pub fn open_fda_settings(&mut self) {
        if let Err(detail) = crate::system::process::open_full_disk_access_settings() {
            self.error_message = Some(strings::err_open_settings_failed(&detail));
        }
    }

    /// Ferma l'osservatore: dopo il ritorno non scrive più nell'albero.
    pub fn stop_live_sync(&mut self) {
        self.live_watcher = None;
        *self.sync_report.lock() = SyncReport::default();
    }

    /// Avvia l'osservazione della radice scansionata (mai durante una scansione).
    pub fn start_live_sync(&mut self) {
        let Some(root) = self.scan_root.clone() else { return };
        self.stop_live_sync();
        self.update_watch_focus();
        let ctx = self.repaint_ctx.clone();
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(move || {
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        let watcher =
            crate::system::watcher::start(root, self.watch_focus.clone(), self.tree.clone(), self.sync_report.clone(), wake);
        if let Some(reason) = &watcher.fallback_reason {
            self.error_message = Some(strings::err_live_sync_fallback(reason));
        }
        self.live_watcher = Some(watcher);
    }

    fn update_watch_focus(&self) {
        let path = self.tree.lock().path_of(self.current_dir);
        *self.watch_focus.lock() = path;
    }

    /// Applica alla UI i cambiamenti già scritti nell'albero dall'osservatore: ripulisce
    /// cronologia e selezione dai nodi spariti e ridisegna.
    pub fn collect_sync_report(&mut self) {
        let report = std::mem::take(&mut *self.sync_report.lock());
        if !report.changed {
            return;
        }
        if !report.removed.is_empty() {
            let removed: std::collections::HashSet<u32> = report.removed.into_iter().collect();
            self.back_stack.retain(|entry| !removed.contains(entry));
            self.forward_stack.retain(|entry| !removed.contains(entry));
            self.expanded_tree_nodes.retain(|entry| !removed.contains(entry));
            if matches!(self.selected, Some(Selection::Node(id)) if removed.contains(&id)) {
                self.selected = None;
            }
            if removed.contains(&self.current_dir) {
                self.current_dir = ROOT_ID;
                self.update_watch_focus();
            }
        }
        self.last_analysis = None;
        self.refresh();
        if let Some(root) = self.scan_root.clone() {
            self.refresh_disk_usage(root);
        }
    }

    /// Testo dell'indicatore nella barra di stato, se la sincronizzazione live è attiva.
    pub fn live_sync_label(&self) -> Option<&'static str> {
        self.live_watcher.as_ref().map(|w| if w.polling { strings::LIVE_POLLING } else { strings::LIVE_ON })
    }

    pub fn update_scanning_status(&mut self) {
        if self.cancel_flag.load(Ordering::Acquire) {
            return;
        }
        let seconds = self.scan_started.map_or(0.0, |start| start.elapsed().as_secs_f64());
        self.status = strings::scanning(self.files_counter.load(Ordering::Relaxed), seconds);
    }

    /// Ritira l'esito della scansione (se pronto) e aggiorna stato, messaggi e dati.
    pub fn collect_scan_outcome(&mut self) {
        let Some(outcome) = self.scan_outcome.lock().take() else {
            return;
        };
        let seconds = self.scan_started.map_or(0.0, |start| start.elapsed().as_secs_f64());
        self.scan_finished = matches!(&outcome, ScanOutcome::Finished(summary) if !summary.cancelled);
        self.last_analysis = None;
        self.refresh();
        if let Some(root) = self.scan_root.clone() {
            self.refresh_disk_usage(root);
        }
        if self.scan_finished {
            self.start_live_sync();
            self.save_scan_to_archive();
        }
        match outcome {
            ScanOutcome::Finished(summary) => {
                self.skipped = summary.skipped.clone();
                self.status = if summary.cancelled {
                    strings::scan_cancelled(summary.file_count, seconds)
                } else {
                    strings::scan_done(summary.file_count, seconds, summary.skipped.len())
                };
            }
            ScanOutcome::Failed(message) => {
                eprintln!("{message}");
                self.error_message = Some(message);
                self.status = strings::STATUS_READY.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::scanner::tree::DirNode;

    /// App con un albero già pronto: 0 radice, 1 cartella "a", 2 cartella "b" dentro "a", 3 file.
    fn app_with_tree() -> MacDirViewsApp {
        let app = MacDirViewsApp::new();
        {
            let mut tree = app.tree.lock();
            *tree = crate::scanner::tree::DirTree::new_root("/radice".into(), 0);
            tree.insert(1, DirNode::new("a".into(), 0, true, 0));
            tree.insert(2, DirNode::new("b".into(), 1, true, 10));
            tree.insert(3, DirNode::new("f".into(), 0, false, 5));
        }
        app
    }

    #[test]
    fn l_eliminazione_aggiorna_albero_cronologia_e_selezione() {
        let mut app = app_with_tree();
        app.navigate_to(1);
        app.navigate_to(2);
        app.go_back();
        assert_eq!(app.forward_stack, vec![2]);
        app.go_up();
        app.selected = Some(Selection::Node(1));
        app.apply_deletion(1);
        assert_eq!(app.total_size, 5);
        assert!(app.forward_stack.is_empty() && !app.back_stack.contains(&1));
        assert_eq!(app.selected, None);
        assert_eq!(app.items.len(), 1);
    }

    #[test]
    fn la_sincronizzazione_ripulisce_stato_e_torna_alla_radice_se_la_cartella_sparisce() {
        let mut app = app_with_tree();
        app.navigate_to(1);
        app.navigate_to(2);
        app.selected = Some(Selection::Node(2));
        app.tree.lock().remove(1);
        *app.sync_report.lock() = SyncReport { changed: true, removed: vec![1, 2] };
        app.collect_sync_report();
        assert_eq!(app.current_dir, ROOT_ID);
        assert_eq!(app.selected, None);
        assert!(app.back_stack.iter().all(|&id| id == ROOT_ID));
        assert_eq!(app.total_size, 5);
        assert!(!app.sync_report.lock().changed);
    }

    #[test]
    fn la_richiesta_su_percorso_protetto_e_rifiutata() {
        let mut app = app_with_tree();
        *app.tree.lock() = {
            let mut t = crate::scanner::tree::DirTree::new_root("/".into(), 0);
            t.insert(1, DirNode::new("System".into(), 0, true, 1));
            t
        };
        app.selected = Some(Selection::Node(1));
        app.request_delete(DeleteMode::Trash);
        assert!(app.pending_delete.is_none());
        assert_eq!(app.error_message.as_deref(), Some(strings::ERR_PROTECTED));
        assert!(!app.can_delete_selected());
    }

    #[test]
    fn entrare_in_una_cartella_aggiorna_vista_e_cronologia() {
        let mut app = app_with_tree();
        app.navigate_to(1);
        assert_eq!(app.current_dir, 1);
        assert_eq!(app.back_stack, vec![0]);
        assert_eq!(app.items.len(), 1);
        let names: Vec<&str> = app.breadcrumb.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["radice", "a"]);
    }

    #[test]
    fn indietro_e_avanti_si_alternano() {
        let mut app = app_with_tree();
        app.navigate_to(1);
        app.navigate_to(2);
        app.go_back();
        assert_eq!(app.current_dir, 1);
        app.go_back();
        assert_eq!(app.current_dir, 0);
        app.go_forward();
        assert_eq!(app.current_dir, 1);
        assert_eq!(app.forward_stack, vec![2]);
    }

    #[test]
    fn un_nuovo_ingresso_svuota_avanti() {
        let mut app = app_with_tree();
        app.navigate_to(1);
        app.go_back();
        assert_eq!(app.forward_stack, vec![1]);
        app.navigate_to(1);
        assert!(app.forward_stack.is_empty());
    }

    #[test]
    fn su_porta_al_genitore_e_dalla_radice_non_fa_nulla() {
        let mut app = app_with_tree();
        app.go_up();
        assert_eq!(app.current_dir, 0);
        assert!(app.back_stack.is_empty());
        app.navigate_to(2);
        app.go_up();
        assert_eq!(app.current_dir, 1);
    }

    #[test]
    fn file_e_id_sconosciuti_non_sono_navigabili() {
        let mut app = app_with_tree();
        app.navigate_to(3);
        app.navigate_to(99);
        app.navigate_to(0);
        assert_eq!(app.current_dir, 0);
        assert!(app.back_stack.is_empty());
    }

    #[test]
    fn cartella_vuota_a_scansione_finita_e_nello_stato_vuoto() {
        let mut app = app_with_tree();
        app.tree.lock().insert(4, DirNode::new("vuota".into(), 0, true, 0));
        app.scan_finished = true;
        app.navigate_to(4);
        assert!(app.is_empty && !app.has_data);
    }

    #[test]
    fn percorso_vuoto_o_di_soli_spazi_e_rifiutato() {
        assert_eq!(resolve_scan_path(""), Err(strings::ERR_EMPTY_PATH.to_string()));
        assert_eq!(resolve_scan_path("   "), Err(strings::ERR_EMPTY_PATH.to_string()));
    }

    #[test]
    fn percorso_inesistente_e_rifiutato() {
        assert!(resolve_scan_path("/percorso/che/non/esiste").is_err());
    }

    #[test]
    fn un_file_non_e_una_cartella() {
        let file = std::env::temp_dir().join(format!("macdirviews-path-{}.txt", std::process::id()));
        fs::write(&file, b"x").unwrap();
        let result = resolve_scan_path(&file.display().to_string());
        let _ = fs::remove_file(&file);
        assert!(result.unwrap_err().contains("non è una cartella"));
    }

    #[test]
    fn la_tilde_diventa_la_home_e_gli_spazi_sono_ignorati() {
        let Some(home) = home_dir() else { return };
        assert_eq!(resolve_scan_path("~"), Ok(home.clone()));
        assert_eq!(resolve_scan_path(&format!("  {}  ", home.display())), Ok(home));
    }

    #[test]
    fn una_cartella_esistente_e_accettata() {
        let dir = std::env::temp_dir();
        assert_eq!(resolve_scan_path(&dir.display().to_string()), Ok(dir));
    }

    #[test]
    fn un_risultato_disco_per_un_percorso_vecchio_e_scartato() {
        use crate::app::DiskResult;
        use crate::system::disk::DiskUsage;
        let mut app = MacDirViewsApp::new();
        app.disk_target = PathBuf::from("/nuovo");
        let usage = Ok(DiskUsage { total: 10, free: 4 });
        *app.disk_result.lock() = Some(DiskResult { path: PathBuf::from("/vecchio"), usage, volumes: vec![] });
        app.collect_disk_result();
        assert!(app.disk_usage.is_none());

        let usage = Ok(DiskUsage { total: 10, free: 4 });
        *app.disk_result.lock() = Some(DiskResult { path: PathBuf::from("/nuovo"), usage, volumes: vec![] });
        app.collect_disk_result();
        assert_eq!(app.disk_usage.map(|u| u.used()), Some(6));
    }

    #[test]
    fn un_errore_disco_nasconde_la_barra_e_lo_comunica() {
        use crate::app::DiskResult;
        let mut app = MacDirViewsApp::new();
        app.disk_target = PathBuf::from("/x");
        *app.disk_result.lock() =
            Some(DiskResult { path: PathBuf::from("/x"), usage: Err("errore".into()), volumes: vec![] });
        app.collect_disk_result();
        assert!(app.disk_usage.is_none());
        assert_eq!(app.disk_error.as_deref(), Some("errore"));
    }
}
