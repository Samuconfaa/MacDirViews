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

#[cfg(target_os = "macos")]
pub const MENU_REVEAL: &str = "Apri nel Finder";
#[cfg(windows)]
pub const MENU_REVEAL: &str = "Mostra in Esplora file";
#[cfg(not(any(target_os = "macos", windows)))]
pub const MENU_REVEAL: &str = "Apri nel file manager";
pub const MENU_TRASH: &str = "Sposta nel Cestino";
pub const MENU_DELETE: &str = "Elimina definitivamente…";
pub const MENU_TRASH_CONFIRM: &str = "Sposta nel Cestino";
pub const MENU_DELETE_CONFIRM: &str = "Elimina definitivamente";
pub const BTN_CANCEL: &str = "Annulla";
pub const DELETING: &str = "Eliminazione in corso…";
pub const ERR_PROTECTED: &str = "Percorso protetto: eliminazione non consentita";
pub const ERR_DELETE_BUSY: &str = "Attendi la fine della scansione prima di eliminare.";
pub const ERR_DELETE_PANIC: &str = "L'eliminazione si è interrotta per un errore interno";
pub const DELETE_PERMANENT_WARNING: &str = "L'eliminazione è irreversibile: i file non finiranno nel Cestino.";
pub const DELETE_PERMANENT_CHECK: &str = "Ho capito, elimina definitivamente";

pub fn delete_title(permanent: bool) -> &'static str {
    if permanent {
        "Eliminare definitivamente?"
    } else {
        "Spostare nel Cestino?"
    }
}

pub fn delete_summary(name: &str, items: usize, size: &str) -> String {
    let what = if items == 1 { "1 elemento".to_string() } else { format!("{items} elementi") };
    format!("{name}\n{what}, {size}")
}

pub fn err_trash_failed(detail: &str) -> String {
    format!("Impossibile spostare nel Cestino: {detail}")
}

pub fn err_delete_failed(path: &str, detail: &str) -> String {
    format!("Impossibile eliminare {path}: {detail}")
}

pub fn err_reveal_failed(detail: &str) -> String {
    let manager = if cfg!(target_os = "macos") {
        "il Finder"
    } else if cfg!(windows) {
        "Esplora file"
    } else {
        "il file manager"
    };
    format!("Impossibile aprire {manager}: {detail}")
}

pub fn deleted(name: &str, size: &str, permanent: bool) -> String {
    if permanent {
        format!("Eliminato definitivamente: {name} ({size})")
    } else {
        format!("Spostato nel Cestino: {name} ({size})")
    }
}

pub fn already_gone(name: &str) -> String {
    format!("{name} non esisteva più: rimosso dalla vista")
}

pub const VIEW_TREEMAP: &str = "Treemap";
pub const VIEW_TREE: &str = "Albero";
pub const VIEW_SPLIT: &str = "Split";
pub const NO_FILTER_MATCH: &str = "Nessun elemento corrisponde ai filtri.";
pub const PANEL_FILTERS: &str = "Filtri";
pub const FILTER_SEARCH_HINT: &str = "Cerca per nome…";
pub const FILTER_MIN_SIZE: &str = "Soglia minima";
pub const FILTER_SIZE_OFF: &str = "Nessuna";
pub const FILTER_AGE: &str = "Età";
pub const BTN_RESET: &str = "Resetta";
pub const PANEL_TOP_DIRS: &str = "Top 10 cartelle";
pub const PANEL_TOP_FILES: &str = "Top 20 file";
pub const PANEL_EMPTY_LIST: &str = "Nessun elemento.";
pub const PANEL_SCANNING_HINT: &str = "Le classifiche si completano a fine scansione.";

pub fn aging_label(filter: crate::app::filter::AgingFilter) -> &'static str {
    use crate::app::filter::AgingFilter;
    match filter {
        AgingFilter::Any => "Qualsiasi",
        AgingFilter::Days30 => "> 30 giorni fa",
        AgingFilter::Months6 => "> 6 mesi fa",
        AgingFilter::Year1 => "> 1 anno fa",
    }
}

pub fn panel_unused(filter: crate::app::filter::AgingFilter) -> String {
    format!("File inutilizzati ({})", aging_label(filter))
}

pub fn panel_skipped(count: usize) -> String {
    format!("Cartelle saltate ({count})")
}

pub fn filter_matches(count: usize) -> String {
    format!("{count} file corrispondono ai filtri")
}

pub const MENU_VOLUMES: &str = "Volumi";
pub const MENU_NO_VOLUMES: &str = "Nessun volume disponibile";
pub const BADGE_ADMIN: &str = "Admin";
pub const BTN_RESTART_ADMIN: &str = "Riavvia come amministratore";
pub const BTN_RESTART_ADMIN_HINT: &str = "Chiude l'app e la riapre con privilegi elevati (UAC). La scansione corrente andrà persa.";
pub const BADGE_ADMIN_HINT: &str = "L'app gira con privilegi di amministratore";
pub const BTN_FDA_GUIDE: &str = "Accesso completo al disco…";
pub const FDA_TITLE: &str = "Accesso completo al disco";
pub const FDA_INTRO: &str = "Per leggere cartelle protette (Library, Mail, Foto…) macOS richiede l'Accesso completo al disco. Senza, queste cartelle risultano saltate.";
pub const FDA_STEPS: [&str; 4] = [
    "1. Apri le Impostazioni di Sistema con il pulsante qui sotto.",
    "2. Vai in Privacy e sicurezza › Accesso completo al disco.",
    "3. Attiva MacDirViews (o l'app da cui lo avvii, es. Terminale).",
    "4. Chiudi e riapri MacDirViews, poi rilancia la scansione.",
];
pub const BTN_OPEN_SETTINGS: &str = "Apri Impostazioni di Sistema";
pub const BTN_CLOSE: &str = "Chiudi";

#[cfg(windows)]
pub fn err_restart_admin(code: isize) -> String {
    format!("Riavvio come amministratore non riuscito o annullato (codice {code}).")
}

pub fn err_disk_unreadable(path: &str) -> String {
    format!("Impossibile leggere la capienza del disco per {path}.")
}

pub fn err_open_settings_failed(detail: &str) -> String {
    format!("Impossibile aprire le Impostazioni di Sistema: {detail}")
}

pub fn disk_summary(name: &str, used: &str, free: &str, total: &str) -> String {
    format!("{name}: {used} usati · {free} liberi su {total}")
}

pub const LIVE_ON: &str = "● Live";
pub const LIVE_POLLING: &str = "● Live (controllo ogni 2 s)";

pub fn err_live_sync_fallback(reason: &str) -> String {
    format!("Osservazione del disco non disponibile ({reason}): controllo la cartella in vista ogni 2 secondi.")
}

pub const BTN_JUNK: &str = "Junk Cleaner…";
pub const JUNK_TITLE: &str = "Junk Cleaner";
pub const JUNK_SEARCHING: &str = "Ricerca di cache e artefatti nella Home…";
pub const JUNK_EMPTY: &str = "Nessun residuo trovato.";
pub const JUNK_PARTIAL: &str = "Ricerca interrotta: elenco parziale.";
pub const JUNK_SELECT_ALL: &str = "Seleziona tutto";
pub const JUNK_SELECT_NONE: &str = "Deseleziona";
pub const BTN_JUNK_CLEAN: &str = "Pulisci selezionati";
pub const BTN_JUNK_CONFIRM: &str = "Sposta nel Cestino";
pub const JUNK_CLEANING: &str = "Spostamento nel Cestino…";
pub const ERR_JUNK_PANIC: &str = "La ricerca si è interrotta per un errore interno";
pub const JUNK_FAILED_HEADER: &str = "Non spostati:";

pub fn junk_category(category: crate::scanner::junk::JunkCategory) -> &'static str {
    use crate::scanner::junk::JunkCategory::*;
    match category {
        UserCache => "Cache",
        Logs => "Log",
        XcodeBuild => "Xcode",
        PackageCache => "Pacchetti",
        NodeModules => "Node",
        PythonCache => "Python",
        RustTarget => "Rust",
    }
}

pub fn junk_selected(count: usize, size: &str) -> String {
    format!("Selezionate: {count} — recuperabili {size}")
}

pub fn junk_confirm(count: usize, size: &str) -> String {
    let what = if count == 1 { "1 voce".to_string() } else { format!("{count} voci") };
    format!("Spostare nel Cestino {what} ({size})? Si possono ripristinare dal Cestino.")
}

pub fn junk_progress(done: usize, total: usize) -> String {
    format!("Spostamento nel Cestino: {done} di {total}")
}

pub fn junk_cleaned(count: usize, size: &str) -> String {
    format!("Junk Cleaner: {count} voci spostate nel Cestino, recuperati {size}")
}

pub const BTN_DUPLICATES: &str = "Duplicati…";
pub const DUP_TITLE: &str = "Duplicate Finder";
pub const DUP_INTRO: &str = "Cerca file identici (stessa dimensione e stesso contenuto) nella cartella scansionata.";
pub const DUP_ROOT: &str = "Cartella:";
pub const DUP_MIN_SIZE: &str = "Dimensione minima (MB):";
pub const DUP_HIDDEN: &str = "Includi file nascosti";
pub const BTN_DUP_SEARCH: &str = "Cerca duplicati";
pub const BTN_DUP_AGAIN: &str = "Cerca di nuovo";
pub const DUP_APFS_NOTE: &str =
    "I cloni APFS (copy-on-write) e gli hard link non sono rilevati come duplicati: condividono già lo spazio.";
pub const DUP_LISTING: &str = "Elenco dei file…";
pub const DUP_EMPTY: &str = "Nessun duplicato trovato.";
pub const DUP_PARTIAL: &str = "Ricerca interrotta: nessun risultato.";
pub const BTN_DUP_KEEP_NEWEST: &str = "Tieni il più recente";
pub const BTN_DUP_SELECT_NONE: &str = "Deseleziona";
pub const BTN_DUP_CLEAN: &str = "Sposta nel Cestino le copie selezionate";
pub const BTN_DUP_CONFIRM: &str = "Sposta nel Cestino";
pub const DUP_ONE_KEPT: &str = "Almeno una copia per gruppo resta sempre non selezionata.";
pub const DUP_FAILED_HEADER: &str = "Non spostati:";
pub const ERR_DUPLICATES_PANIC: &str = "La ricerca dei duplicati si è interrotta per un errore interno";
pub const ERR_DUPLICATES_NO_KEEPER: &str = "nessuna copia da tenere trovata: file non spostato";

pub fn dup_hashing(stage: &str, done: u64, total: u64) -> String {
    format!("{stage}: {done} di {total} file")
}

pub fn dup_listing(found: u64) -> String {
    format!("Elenco dei file: {found} trovati…")
}

pub const DUP_STAGE_PARTIAL: &str = "Confronto rapido";
pub const DUP_STAGE_FULL: &str = "Verifica del contenuto";

pub fn dup_summary(groups: usize, reclaimable: &str) -> String {
    format!("{groups} gruppi di duplicati — recuperabili {reclaimable}")
}

pub fn dup_unreadable(count: usize) -> String {
    format!("{count} file non leggibili esclusi dai gruppi")
}

pub fn dup_group_title(copies: usize, size: &str) -> String {
    format!("{copies} copie da {size}")
}

pub fn dup_selected(count: usize, size: &str) -> String {
    format!("Selezionate: {count} copie — recuperabili {size}")
}

pub fn dup_confirm(count: usize, size: &str) -> String {
    let what = if count == 1 { "1 copia".to_string() } else { format!("{count} copie") };
    format!("Spostare nel Cestino {what} ({size})? Una copia per gruppo resta al suo posto. Si possono ripristinare dal Cestino.")
}

pub fn dup_progress(done: usize, total: usize) -> String {
    format!("Spostamento nel Cestino: {done} di {total}")
}

pub fn duplicates_cleaned(count: usize, size: &str) -> String {
    format!("Duplicate Finder: {count} copie spostate nel Cestino, recuperati {size}")
}

// Export, cache e confronto
pub const BTN_EXPORT: &str = "Esporta…";
pub const MENU_EXPORT_CSV: &str = "CSV…";
pub const MENU_EXPORT_JSON: &str = "JSON…";
pub const BTN_COMPARE: &str = "Confronta…";
pub const BTN_COMPARE_RUN: &str = "Confronta";
pub const BTN_EXPORT_CHANGES: &str = "Esporta differenze (CSV)…";
pub const EXPORT_TITLE: &str = "Esporta la scansione";
pub const EXPORT_CHANGES_TITLE: &str = "Esporta le differenze";
pub const CMP_TITLE: &str = "Confronto tra scansioni";
pub const CMP_INTRO: &str = "Scegli due scansioni della stessa cartella: la prima è il punto di partenza.";
pub const CMP_BEFORE: &str = "Prima:";
pub const CMP_AFTER: &str = "Dopo:";
pub const CMP_CURRENT: &str = "Scansione corrente";
pub const CMP_COMPUTING: &str = "Confronto in corso…";
pub const CMP_SAME: &str = "Scegli due scansioni diverse.";
pub const CMP_NONE: &str = "Nessuna differenza tra le due scansioni.";
pub const CMP_FILTER_ALL: &str = "Tutte";
pub const CMP_FILTER_NEW: &str = "Nuove";
pub const CMP_FILTER_REMOVED: &str = "Rimosse";
pub const CMP_FILTER_GROWN: &str = "Cresciute";
pub const CMP_FILTER_SHRUNK: &str = "Diminuite";
pub const CMP_KIND_NEW: &str = "nuova";
pub const CMP_KIND_REMOVED: &str = "rimossa";
pub const CMP_KIND_GROWN: &str = "cresciuta";
pub const CMP_KIND_SHRUNK: &str = "diminuita";
pub const CMP_NEED_TWO: &str = "Servono almeno due scansioni della stessa cartella: completane un'altra.";

pub fn cache_io_error(detail: &str) -> String {
    format!("errore di lettura o scrittura ({detail})")
}

pub fn cache_wrong_version(version: u32) -> String {
    format!("formato versione {version} non supportato")
}

pub fn cache_corrupt(detail: &str) -> String {
    format!("file danneggiato ({detail})")
}

pub fn cache_ignored(reason: &str) -> String {
    format!("Cache ignorata: {reason}")
}

pub fn cache_not_saved(reason: &str) -> String {
    format!("Scansione non salvata in cache: {reason}")
}

pub fn from_cache(date: &str, nodes: usize) -> String {
    format!("Da cache: scansione del {date}, {nodes} elementi. Riscansiona per aggiornare.")
}

pub fn exported(count: usize, path: &str) -> String {
    format!("Esportati {count} elementi in {path}")
}

pub fn export_failed(reason: &str) -> String {
    format!("Esportazione non riuscita: {reason}")
}

pub fn changes_exported(count: usize, path: &str) -> String {
    format!("Esportate {count} differenze in {path}")
}

pub fn cmp_load_failed(reason: &str) -> String {
    format!("Confronto non riuscito: {reason}")
}

pub fn cmp_source_label(date: &str, nodes: usize) -> String {
    format!("{date} — {nodes} elementi")
}

pub fn cmp_totals(before: &str, after: &str, delta: &str) -> String {
    format!("Totale: {before} → {after} ({delta})")
}

pub fn cmp_truncated(shown: usize, total: usize) -> String {
    format!("Mostrate le prime {shown} di {total} differenze (le più grandi). L'esportazione le contiene tutte.")
}
