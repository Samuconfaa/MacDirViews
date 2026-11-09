# Architettura del progetto

## Obiettivo di questo documento

Descrivere l'organizzazione tecnica di MacDirViews: i layer, le responsabilità, le regole di
dipendenza e il flusso dei dati. Va aggiornato ogni volta che una decisione architetturale cambia.

---

## Principi architetturali adottati

1. **Separazione delle responsabilità**: scanner, albero, duplicati, protezioni e UI sono moduli distinti.
2. **Dipendenze verso l'interno**: la UI dipende da stato e servizi, mai il contrario.
3. **Testabilità**: la logica (scanner, `DirTree`, squarify, protezioni, duplicati) si verifica senza UI.
4. **Esplicitezza degli stati**: ogni stato visibile è un campo esplicito, non derivato da più condizioni.
5. **Nessun errore silenzioso**: ogni errore è intercettato, registrato e mostrato in `status`.
6. **La UI non blocca mai**: ogni operazione su disco gira in un thread worker; il thread UI non tiene mai un lock durante il disegno.
7. **Un solo punto per ogni regola**: protezioni, formattazione dimensioni e colori vivono in un modulo ciascuno.

---

## Pattern architetturale

### Immediate-mode UI con controller di stato

La UI è egui (immediate mode): a ogni frame `update()` ridisegna da zero leggendo lo stato.
`MacDirViewsApp` è lo stato dell'applicazione e fa da controller (equivalente di ViewModel); le funzioni
in `app/ui/` sono la presentazione e si limitano a disegnare e a chiamare azioni di `app/actions.rs`.
Servizi e modelli non conoscono egui.

### Regole di dipendenza tra layer (obbligatorie)

```
[app/ui]            presentazione egui (disegno, input)
       ↓ dipende da
[app (mod, update, actions)]   stato + controller + thread worker
       ↓ dipende da
[scanner, system]   servizi: scansione, junk, duplicati, disco, protezioni, cestino
       ↓ dipende da
[modelli]           DirTree, DirNode, FileInfo, Block (dati puri)
```

- `app/ui` NON contiene logica di business né I/O su disco.
- `scanner` e `system` NON importano `egui`/`eframe`.
- I modelli (`scanner/tree.rs`, `app/block.rs`) non dipendono da altri layer.
- `utils` è senza stato e non dipende da nessun layer.
- Nessun lock tenuto durante il disegno: `refresh()` copia i dati in locale e rilascia.

---

## Componenti principali

| Componente | Responsabilità | NON deve | Comunica con |
|-----------|---------------|----------|--------------|
| **app/ui/** | Disegno di barre, treemap, albero, pannello, dialog; intercetta input | Fare I/O, contenere regole di business | `MacDirViewsApp`, `actions` |
| **app/mod.rs, update.rs** | Stato (`MacDirViewsApp`), enum di vista/filtro/strumento, ciclo `update()` | Conoscere dettagli di scansione | `actions`, `ui`, risultati dei thread |
| **app/actions.rs** | Avvio/stop scansione, navigazione, eliminazione, sync live, avvio junk/duplicati, `refresh()` | Disegnare | `scanner`, `system` |
| **app/block.rs, squarify.rs** | Modello `Block`, algoritmo squarified treemap | Conoscere egui o il disco | `app/ui` |
| **scanner/walker.rs** | Scansione parallela, dimensioni reali, hard link, top file, directory saltate | Conoscere la UI | `tree`, `system/protection` |
| **scanner/tree.rs** | `DirTree`, nodi, rollup, rimozione propagata | Fare I/O | tutti (dati) |
| **scanner/junk.rs** | Ricerca artefatti e cache | Eliminare file | `system/protection` |
| **scanner/duplicates.rs** | Ricerca duplicati verificati | Eliminare file | `system/protection` |
| **system/disk.rs** | Capienza volume (statvfs / GetDiskFreeSpaceExW) | Spawnare processi esterni | OS |
| **system/protection.rs** | Cartelle da saltare, percorsi non eliminabili, elenco volumi | Avere stato | `walker`, `actions` |
| **system/finder.rs** | Apri nel file manager, Cestino (crate `trash`), etichette per SO | Conoscere la UI | OS |
| **system/process.rs** | Privilegi (root/elevato), riavvio come admin | Conoscere la UI | OS |
| **utils/** | Colore per nome/estensione, `fmt_size` | Avere stato | chiunque |
| **strings.rs** | Tutte le stringhe UI in italiano | Contenere logica | `app/ui` |

---

## Struttura delle cartelle

Il progetto è un singolo crate Rust con `Cargo.toml` alla radice e il codice direttamente in `src/`
(eccezione documentata alla struttura `src/<servizio>/` del template: non esistono servizi separati).

```
MacDirViews/
├── Cargo.toml
├── assets/                    ← icon.png, icon.icns
├── src/
│   ├── lib.rs                 ← espone i moduli ai test di integrazione
│   ├── main.rs                ← NativeOptions + run_native
│   ├── constants.rs           ← APP_NAME, MAX_BLOCKS = 50, MAX_TOP_FILES = 20
│   ├── icon.rs
│   ├── strings.rs             ← tutte le stringhe UI (italiano)
│   ├── app/
│   │   ├── mod.rs             ← MacDirViewsApp, ViewMode, AgingFilter, ActiveTool
│   │   ├── update.rs
│   │   ├── actions.rs
│   │   ├── block.rs
│   │   ├── squarify.rs
│   │   └── ui/                ← top_bar, nav_bar, side_panel, central, tree_view,
│   │                             folder_menu, delete_dialog, junk_dialog, duplicates_dialog,
│   │                             compare_dialog
│   ├── scanner/               ← walker, tree, junk, duplicates, export, cache, compare
│   ├── system/                ← disk, finder, process, protection, watcher
│   └── utils/                 ← color, format
├── tests/                     ← test di integrazione (hard link, duplicati, scansione)
├── .github/workflows/         ← CI
└── docs/
```

---

## Concorrenza e stato condiviso

Regola cardine: scansione, calcolo disco, junk, duplicati, eliminazione, export, cache e confronto
girano in `std::thread::spawn` (la scansione usa in più `rayon`/`crossbeam`).

| Stato | Tipo | Scritto da | Letto da |
|-------|------|-----------|----------|
| `scanning`, `scan_completed`, `cancel_flag` | `Arc<AtomicBool>` | actions / worker | UI |
| `tree` | `Arc<Mutex<DirTree>>` (`parking_lot`) | thread di scansione, sync, eliminazione | `refresh()` |
| `files_counter` | `Arc<AtomicU64>` | worker | UI |
| risultati dei thread (`disk_usage_result`, `junk_result`, `duplicates_result`, `delete_result`, `admin_msg`, …) | `Arc<Mutex<Option<T>>>` | worker | `update()` con `.take()` |

- `refresh()` copia `top10`, `blocks`, `total_size`, `top_files`, `skipped_*` in campi locali e rilascia il lock.
- Un panic in un worker è catturato con `catch_unwind`; l'errore finisce in `status`, la UI non crasha.
- Durante la scansione: `ctx.request_repaint_after(100 ms)`; a fine scansione `refresh()` + `refresh_disk_usage()`.

---

## Iniezione delle dipendenze

Non esiste un contenitore DI. Le dipendenze sono passate esplicitamente come argomenti: le funzioni dei
servizi ricevono `Arc` condivisi, flag di cancellazione e callback di avanzamento; `MacDirViewsApp`
costruisce e possiede lo stato in `new()`. Nessun singleton globale mutabile.

---

## Flusso dati tipico

### Scansione

```
Utente
  → [ui/top_bar] preme "Avvia scansione"
  → [actions::start_scan] azzera lo stato, imposta scanning = true, spawn del thread
  → [scanner::walker] N worker leggono le directory, accumulano batch (DirBatch)
  → [thread principale scanner] inserisce nel DirTree locale, pubblica periodicamente nel Mutex condiviso
  → [update] a ogni frame: refresh() copia i dati e rilascia il lock
  → [ui/central] ridisegna treemap con i blocchi correnti
  → a fine scansione: rebuild_cumulative_sizes, scan_completed = true, durata e file contati in status
```

### Eliminazione

```
Utente
  → [ui/delete_dialog] conferma
  → [actions] spawn del thread di eliminazione
  → [thread] rivaluta is_deletion_forbidden, poi trash::delete o remove (senza seguire symlink)
  → [thread] scrive l'esito in delete_result
  → [update] .take() → apply_deletion aggiorna DirTree (rimozione + rollup) → refresh()
```

---

## Gestione degli stati UI

La scansione e ogni strumento hanno stato esplicito, non derivato.

| Campo | Tipo | Descrizione |
|-------|------|-------------|
| `scanning` | `AtomicBool` | scansione in corso (loading) |
| `status` / `error_message` | `String` | messaggio di errore o informazione; vuoto = nessun errore |
| `has_data` | `bool` | albero popolato e visualizzabile |
| `is_empty` | `bool` | scansione terminata senza elementi |

In ogni momento è vero uno solo tra: scansione in corso, errore senza dati, vuoto, dati presenti.
Lo stesso schema (in corso / errore / vuoto / risultati) vale per Junk Cleaner, Duplicate Finder,
export, cache e confronto.

| Stato | Elemento visivo atteso |
|-------|----------------------|
| in corso | indicatore di avanzamento, file/s, pulsante Ferma |
| errore | messaggio rosso con azione suggerita |
| vuoto | "Nessun elemento" appropriato al contesto |
| dati | contenuto principale |

---

## Gestione degli errori

1. **Servizi** (`scanner`, `system`): restituiscono `Result` con errori tipizzati o messaggi; non usano `unwrap()` su I/O né sui lock (`parking_lot`).
2. **Thread worker**: avvolgono il lavoro in `catch_unwind`; scrivono l'esito (ok o errore) nel risultato condiviso.
3. **Controller (`app`)**: converte l'errore in testo italiano in `status`, mai stack trace.
4. **UI**: non cattura errori, mostra solo lo stato.

| Categoria | Causa | Messaggio utente | Azione suggerita |
|-----------|-------|-----------------|-----------------|
| Permesso negato | cartella non leggibile | elenco "Cartelle saltate" | guida Accesso completo / riavvia come admin |
| Percorso non valido | inesistente o file | "Il percorso non è una cartella" | correggere il percorso |
| Eliminazione rifiutata | percorso protetto | "Percorso protetto: eliminazione non consentita" | nessuna |
| Cestino fallito | errore `trash` | "Impossibile spostare nel Cestino" | riprovare |
| Cache non valida | file corrotto/versione | "Cache non valida, ignorata" | riscansionare |
| Disco pieno | scrittura export/cache | "Spazio insufficiente" | liberare spazio |
| Panic worker | bug | "Errore interno nell'operazione" (dettaglio in log) | riprovare |

Regole: ogni `catch`/ramo di errore fa almeno una cosa utile (gestisce, logga, propaga); nessun
errore ignorato con `let _ =` senza motivazione; nessun `unwrap()` su valori che possono fallire a runtime.

---

## Persistenza locale

| Dato | Tecnologia scelta | Motivazione | Ciclo di vita |
|------|------------------|-------------|--------------|
| Archivio delle ultime 5 scansioni per radice | file `.scan` nella directory cache dell'utente (calcolata da variabili d'ambiente), formato testo versionato scritto a mano | riapertura rapida, base per il confronto | fino a nuova scansione |
| Report esportati | CSV / JSON scelti dall'utente | consultazione esterna | decisi dall'utente |

- Il formato della cache ha un numero di versione; versione diversa o file corrotto → ignorata con messaggio.
- Nessun accesso diretto allo storage dalla UI: passa dal controller e dai servizi in `scanner/`.
- Formato: testo `MDVSCAN 1` (intestazione `root`/`created`/`nodes`, una riga per nodo), scrittura su file temporaneo e rinomina. Nessuna dipendenza (`serde` scartato); l'export JSON/CSV è scritto a mano.

---

## Sicurezza

### Credenziali e segreti

- Nessuna chiave, password o token nel codice; il progetto non usa servizi remoti.

### Validazione degli input

- Percorsi espansi (`~`), verificati come cartelle esistenti prima di scansionare.
- Eliminazione: `is_deletion_forbidden` valutato nel dialog **e** nel thread; `symlink_metadata` per non seguire symlink;
  mai fuori dall'albero scansionato.
- Duplicati: hash BLAKE3 a 256 bit dell'intero file (prefiltro parziale mai usato come prova);
  hard link (stesso `(dev, ino)`) esclusi; in ogni gruppo almeno una copia resta non selezionata.

### Dati locali sensibili

- Nessun dato sensibile salvato; la cache contiene solo percorsi e dimensioni, nella directory cache dell'utente.

---

## Estendibilità

L'architettura consente di:

- aggiungere un nuovo strumento (come Junk Cleaner) con un modulo in `scanner/` + un dialog in `app/ui/` + una variante di `ActiveTool`;
- aggiungere una piattaforma isolando il codice in `system/` con `#[cfg(...)]`;
- sostituire il formato di cache cambiando solo `scanner/cache.rs`.

**Non progettare per requisiti non presenti nella specifica.**

---

## Decisioni architetturali rilevanti

| Data | Decisione | Motivazione | Alternative considerate |
|------|-----------|-------------|------------------------|
| 08/11/2026 | UI nativa con egui/eframe, senza web runtime | prestazioni, binario unico, GPU | Tauri, Electron, iced, slint |
| 08/11/2026 | Crate singolo con `src/` radice (eccezione al template `src/<servizio>/`) | un solo eseguibile, nessun servizio separato | `src/desktop/` annidato |
| 08/11/2026 | Dimensione reale su disco (`blocks * 512`) e dedup hard link per `(dev, ino)` | coerenza con `du`, sparse file | dimensione nominale |
| 08/11/2026 | `parking_lot::Mutex` + `AtomicBool` | niente poisoning, lock veloci | `std::sync::Mutex` |
| 08/11/2026 | `dirs` al posto di `dirs-next` | `dirs-next` non più mantenuto | `dirs-next`, `std::env::home_dir` |
| 08/11/2026 | Set di hard link a shard con `std` invece di `dashmap` | zero dipendenze extra | `dashmap` |
| 08/11/2026 | UI solo in italiano, stringhe in `strings.rs` | uso personale; scelta dell'autore | i18n IT/EN con locale di sistema |
| 08/11/2026 | Cloni APFS non deduplicati | non rilevabili con `stat`; documentato | API `clonefile` specifiche |
| 08/11/2026 | Crate con `lib.rs` + `main.rs`; walker con `std::thread::scope` e `crossbeam` (senza `rayon`); `DirTree` in arena con id `u32` | test di integrazione, meno dipendenze, nessuna mappa dei percorsi | solo binario, `rayon`, `Rc` per nodo |
| 08/11/2026 | Lo scanner pubblica i nodi nell'albero condiviso a ogni batch; la UI copia al massimo 51 elementi con `refresh()` | treemap live senza copie O(n) né lock durante il disegno | snapshot periodici dell'albero |
| 08/11/2026 | `system/deletion.rs` con `delete_path` (protezione, `symlink_metadata`, Cestino o rimozione) fuori dalla UI; Cestino via `trash` con `NSFileManager` su macOS | testabile senza UI; evita il permesso di automazione del Finder | `osascript`, logica nel thread in `actions` |
| 08/11/2026 | `DirTree::remove` stacca il nodo e sottrae la dimensione agli antenati senza compattare l'arena | id stabili per cronologia e selezione, costo O(profondità) | ricompattare l'albero, riscansione |
| 09/11/2026 | Filtri e classifiche in `app/filter.rs` (`analyze`): un solo passaggio sull'albero produce le dimensioni efficaci per nodo e le classifiche; treemap e albero le leggono da `refresh()` | logica pura e testabile; i filtri agiscono su file, le cartelle sommano i file visibili; nessun lock nel disegno | filtrare nel disegno, filtro per nodo con ricerca ricorsiva |
| 09/11/2026 | `mtime` salvato in `DirNode` dallo scanner | serve al filtro età e ai file inutilizzati senza rileggere il disco | leggere la data al bisogno |
| 09/11/2026 | Vista Albero come righe appiattite (`TreeRow`) costruite in `refresh()` con `show_rows` | scorrimento fluido, nessun lock nel disegno, limite a 20 000 righe | disegno ricorsivo con `CollapsingHeader` |
| 09/11/2026 | Capienza (`statvfs` via `libc`) e volumi calcolati in un thread; il risultato porta il percorso e la UI scarta quelli di un percorso ormai cambiato | `statvfs` su volumi lenti non deve bloccare la UI; niente corse tra scansioni | calcolo nel frame di disegno |
| 09/11/2026 | Junk Cleaner: `scan_junk` (thread) trova voci per cartella nella Home con marcatori obbligatori (`package.json`, `Cargo.toml`/`CACHEDIR.TAG`) e dimensioni calcolate da un piccolo gruppo di thread senza nuove dipendenze; stato in `JunkState` con fasi esplicite (`JunkPhase`); pulizia solo nel Cestino via `delete_path`, che rivaluta le protezioni | nessuna eliminazione irreversibile, UI mai bloccata | preselezione delle voci sicure; rayon per le dimensioni |
| 09/11/2026 | Sincronizzazione live: `notify` osserva la radice, un thread aggrega gli eventi (debounce 300 ms, attesa massima 1 s) e `sync_dirs` rilegge solo le cartelle toccate, applicando `DirTree::resync_dir` con lock breve; il watcher si ferma (con join) prima di ogni nuova scansione | niente riscansione, nessun accesso concorrente con lo scanner sugli id dei nodi | riscansione periodica; aggiornamento per singolo evento |
| 09/11/2026 | Supporto Windows: tutto il codice di piattaforma resta in rami `cfg(windows)` dentro `system/`, `scanner/` e `utils/format.rs`, con utilità Win32 in `system/winutil.rs`; `windows-sys` (solo Windows) per capienza, unità, token UAC, `ShellExecuteW "runas"`, ora locale e identità dei file; lo scanner NON deduplica gli hard link su Windows (servirebbe aprire ogni file), i duplicati sì (solo file ≥ soglia); junction non attraversate perché `FileType::is_dir` di std le tratta come link | nessuna chiamata Win32 fuori da `cfg(windows)`; costo accettabile | aprire ogni file nello scanner; crate `windows` |
| 09/11/2026 | Duplicate Finder: `find_duplicates` raggruppa per dimensione, esclude gli hard link `(dev, ino)`, scarta con hash parziale (64 KiB) e raggruppa solo con BLAKE3 dell'intero file, letto a blocchi con annullamento; thread std, niente `rayon`/`mmap`; stato in `DuplicatesState` (`DuplicatesPhase`); vincolo "almeno una copia" imposto dalla UI, da `can_clean` e ricontrollato nel thread di pulizia | nessun falso positivo, annullamento fine, nessuna dipendenza oltre `blake3` | feature `rayon`+`mmap` di blake3; confronto byte a byte |
| 09/11/2026 | Export, archivio e confronto senza `serde`: JSON/CSV scritti a mano, archivio in testo versionato con lettore proprio, directory cache dalle variabili d'ambiente (la dipendenza `dirs`, prevista in piano, non è mai stata aggiunta). Dati da cache in sola lettura (eliminazione bloccata) perché possono non riflettere il disco | zero dipendenze nuove, formato leggibile e verificabile; evitare di cancellare file in base a dati vecchi | `serde` + `serde_json`; archivio binario |
