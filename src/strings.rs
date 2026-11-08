//! Tutte le stringhe dell'interfaccia (solo italiano).

pub const WINDOW_TITLE: &str = "MacDirViews";

pub const PATH_HINT: &str = "Percorso da scansionare (o trascina qui una cartella)";
pub const BTN_BROWSE: &str = "Sfoglia…";
pub const BTN_SCAN: &str = "Scansiona";
pub const BTN_STOP: &str = "Ferma";
pub const BTN_SCAN_ALL: &str = "Scansiona tutto";
pub const BTN_BACK: &str = "Indietro";
pub const BTN_FORWARD: &str = "Avanti";
pub const BTN_UP: &str = "Su";
pub const BREADCRUMB_SEPARATOR: &str = "›";
pub const BROWSE_TITLE: &str = "Scegli la cartella da scansionare";

pub const STATUS_READY: &str = "Pronto";
pub const EMPTY_PROMPT: &str = "Scegli una cartella e premi Scansiona per vedere dove va lo spazio.";
pub const EMPTY_FOLDER: &str = "La cartella è vuota: nessun elemento da mostrare.";
pub const STOPPING: &str = "Interruzione in corso…";

pub const ERR_EMPTY_PATH: &str = "Inserisci il percorso di una cartella.";
pub const ERR_NO_HOME: &str = "Impossibile determinare la cartella Home.";
pub const ERR_SCAN_PANIC: &str = "La scansione si è interrotta per un errore interno";

pub fn err_not_found(path: &str) -> String {
    format!("Il percorso non esiste: {path}")
}

pub fn err_not_a_dir(path: &str) -> String {
    format!("{path} non è una cartella.")
}

pub fn scanning(files: u64, seconds: f64) -> String {
    format!("Scansione in corso… {files} file, {seconds:.1} s")
}

pub fn scan_done(files: u64, seconds: f64, skipped: usize) -> String {
    let base = format!("Scansione completata: {files} file in {seconds:.1} s");
    if skipped == 0 {
        base
    } else {
        format!("{base}, {skipped} cartelle saltate")
    }
}

pub fn scan_cancelled(files: u64, seconds: f64) -> String {
    format!("Scansione interrotta (risultato parziale): {files} file in {seconds:.1} s")
}

pub fn others_label(count: usize) -> String {
    format!("altri ({count})")
}

pub fn selection_info(name: &str, size: &str, percent: f64) -> String {
    format!("{name} — {size} — {percent:.1}% della cartella")
}
