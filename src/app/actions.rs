use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::app::block::build_items;
use crate::app::{BreadcrumbEntry, MacDirViewsApp, ScanOutcome};
use crate::scanner::tree::{NO_PARENT, ROOT_ID};
use crate::scanner::walker;
use crate::strings;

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

fn home_dir() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable).map(PathBuf::from)
}

#[cfg(windows)]
const SYSTEM_ROOT: &str = "C:\\";
#[cfg(not(windows))]
const SYSTEM_ROOT: &str = "/";

impl MacDirViewsApp {
    pub fn start_scan_from_input(&mut self) {
        match resolve_scan_path(&self.path_input) {
            Ok(root) => self.start_scan(root),
            Err(message) => self.error_message = Some(message),
        }
    }

    pub fn start_scan_all(&mut self) {
        self.path_input = SYSTEM_ROOT.to_string();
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
        self.error_message = None;
        self.cancel_flag.store(false, Ordering::Release);
        self.files_counter.store(0, Ordering::Release);
        self.items.clear();
        self.total_size = 0;
        self.selected = None;
        self.has_data = false;
        self.is_empty = false;
        self.scan_finished = false;
        self.current_dir = ROOT_ID;
        self.back_stack.clear();
        self.forward_stack.clear();
        self.breadcrumb.clear();
        self.scan_started = Some(Instant::now());
        self.scan_root = Some(root.clone());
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
        self.selected = None;
        self.refresh();
    }

    /// Copia i dati della cartella corrente dall'albero condiviso e rilascia subito il lock:
    /// il disegno non lo tiene mai.
    pub fn refresh(&mut self) {
        let (items, total, breadcrumb) = {
            let tree = self.tree.lock();
            let breadcrumb: Vec<BreadcrumbEntry> = tree
                .ancestors(self.current_dir)
                .into_iter()
                .map(|id| BreadcrumbEntry { id, name: breadcrumb_name(&tree.node(id).name, id) })
                .collect();
            (build_items(&tree, self.current_dir), tree.node(self.current_dir).size, breadcrumb)
        };
        self.has_data = !items.is_empty();
        self.is_empty = !self.has_data && self.scan_finished;
        self.items = items;
        self.total_size = total;
        self.breadcrumb = breadcrumb;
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
        self.refresh();
        match outcome {
            ScanOutcome::Finished(summary) => {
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
}
