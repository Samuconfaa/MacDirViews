# Piano di lavoro

## Titolo del progetto

MacDirViews

---

## Obiettivo del piano

Trasformare le funzionalità F1–F13 descritte in `spec.md` in 13 iterazioni incrementali, ognuna
consegnabile e verificabile in modo autonomo. Il piano segue l'ordine: scheletro e scanner → UI
treemap → navigazione → eliminazione → filtri/albero → disco → sync → junk → duplicati → Windows →
export/cache/confronto → Linux → CI e README.

---

## Architettura prevista

- **Pattern**: immediate-mode UI (egui) con controller di stato (`MacDirViewsApp`) e servizi separati
- **Navigazione**: finestra singola con modalità (Treemap / Albero / Split) e barra stile browser (Indietro/Avanti/Su/breadcrumb)
- **Layer principali**: `app/ui` → `app` (stato + azioni) → `scanner` / `system` → modelli (`DirTree`, `Block`)
- **Persistenza locale**: file di cache versionato per l'ultima scansione; export CSV/JSON
- **Comunicazione remota**: nessuna
- **Iniezione dipendenze**: manuale (argomenti espliciti, `Arc` condivisi)

---

## Struttura prevista delle cartelle

```
MacDirViews/
├── .git/
├── .gitignore
├── Cargo.toml
├── assets/            ← icon.png, icon.icns
├── src/
│   ├── main.rs, constants.rs, icon.rs, strings.rs
│   ├── app/           ← mod, update, actions, block, squarify, ui/*
│   ├── scanner/       ← walker, tree, junk, duplicates, export, cache, compare
│   ├── system/        ← disk, finder, process, protection, watcher
│   └── utils/         ← color, format
├── tests/             ← integrazione
├── .github/workflows/ ← CI e release
├── docs/
│   ├── spec.md, plan.md, architecture.md, test-matrix.md, changelog.md
│   └── iterations/    ← it-01.md … it-13.md
└── README.md
```

Eccezione al template: `Cargo.toml` alla radice e codice direttamente in `src/` (un solo crate, nessun servizio separato).

---

## Dipendenze previste

Approvate dall'autore (con la sostituzione di `dirs-next` con `dirs`). La versione esatta è la più
recente stabile compatibile, verificata con `cargo` al momento dell'aggiunta e riportata nel file di iterazione.

| Dipendenza | Versione | Scopo | Obbligatoria / Opzionale | Motivazione | Aggiunta in |
|-----------|---------|-------|--------------------------|-------------|------------|
| `eframe` | 0.29 | finestra e UI immediate-mode (egui) | Obbligatoria | UI nativa GPU senza web runtime | it-02 |
| `rfd` | 0.15 | dialog di scelta cartella nativo | Obbligatoria | nessuna alternativa built-in | it-02 |
| `dirs` | — | home e directory cache | Non usata | sostituita da `std::env` (home) e variabili d'ambiente per la cache; mai aggiunta | — |
| `rayon` | 1.10 | parallelismo scansione/duplicati | Obbligatoria | work-stealing già pronto | it-01 |
| `crossbeam-channel` | 0.5 | coda di directory MPMC del walker | Obbligatoria | `std::mpsc` non è multi-consumatore | it-01 |
| `parking_lot` | ultima stabile | `Mutex` senza poisoning | Obbligatoria | nessun `unwrap()` sui lock | it-01 |
| `libc` | ultima stabile | `statvfs`, `geteuid` (unix) | Obbligatoria | API native senza processi esterni | it-06 |
| `trash` | ultima stabile | Cestino cross-platform | Obbligatoria | niente osascript/PowerShell | it-04 |
| `notify` | ultima stabile | watcher FSEvents/inotify | Obbligatoria | sync live; debounce scritto a mano | it-07 |
| `blake3` | 1 (feature predefinite: nessun `rayon`/`mmap`) | hash dei duplicati | Obbligatoria | veloce, 256 bit; thread std e letture a blocchi con annullamento | it-09 |
| `windows-sys` | ultima stabile | `GetDiskFreeSpaceExW`, elevazione (solo Windows) | Obbligatoria su Windows | API native | it-10 |
| `serde` + formato | — | cache e export JSON | Scartata | scrittura manuale (decisione approvata in it-11) | — |

### Regole per le dipendenze

- Nessuna dipendenza viene aggiunta senza discussione esplicita e motivazione documentata.
- Preferire sempre ciò che è già disponibile nel linguaggio o nel framework base.
- Valutare: maturità, manutenzione attiva, licenza, dimensione del pacchetto.
- Documentare le dipendenze rimosse con la motivazione.
- Sostituiti rispetto alla bozza iniziale: `dirs-next` → `dirs`; `dashmap` non usato (set a shard con `std`).

---

## Strategia di versioning e branch

### Nomenclatura dei branch

- `main` — versione rilasciata, solo merge da `develop` a milestone
- `develop` — integrazione delle iterazioni completate
- `iter/XX-nome-feature` — un branch per ogni iterazione, sempre da `develop`
- `fix/nome-bug` — hotfix su problemi critici

### Commit semantici (obbligatori)

Formato Conventional Commits, tipo in inglese, descrizione in italiano, minuscola, imperativa, senza punto.

| Prefisso | Quando usarlo |
|----------|--------------|
| `feat:` | Nuova funzionalità aggiunta |
| `fix:` | Correzione di un bug |
| `refactor:` | Modifica che non aggiunge funzionalità né corregge bug |
| `docs:` | Aggiornamento documentazione |
| `test:` | Aggiunta o modifica di test |
| `chore:` | Dipendenze, configurazione, CI |
| `style:` | Formattazione (nessuna logica cambiata) |
| `perf:` | Miglioramento prestazioni |

Esempio: `feat(scanner): aggiungi scansione parallela con dedup hard link`.
Nessun co-autore automatico nei commit.

### Regola di merge

- Un branch di iterazione viene unito a `develop` con `--no-ff` solo dopo che tutti i criteri della
  Definition of Done sono soddisfatti.
- Nessun merge con conflitti non risolti o test falliti.
- `main` riceve solo merge da `develop` a milestone (MVP completato).

---

## Iterazioni previste

### Iterazione 1 — Scanner e squarify

- **Obiettivo**: scansione parallela accurata (blocchi reali, hard link) con `DirTree`, top file e squarify, verificabili da test
- **Branch**: `iter/01-scanner-squarify`
- **File da creare**: `Cargo.toml`, `.gitignore`, `src/main.rs` (harness da riga di comando), `src/constants.rs`, `src/utils/{mod,color,format}.rs`, `src/scanner/{mod,tree,walker}.rs`, `src/app/{block,squarify}.rs`, `src/system/{mod,protection}.rs`, `tests/scansione.rs`
- **File da modificare**: nessuno (codice nuovo)
- **Risultato verificabile**: `cargo test` passa; il totale stampato su `~` coincide con `du -sk`; hard link contati una volta
- **Dipendenze**: nessuna

### Iterazione 2 — UI treemap e scansione

- **Obiettivo**: finestra nativa che scansiona senza bloccarsi e mostra la treemap con selezione
- **Branch**: `iter/02-ui-treemap`
- **File da creare**: `src/main.rs` (sostituisce l'harness), `src/icon.rs`, `src/strings.rs`, `src/app/{mod,update,actions}.rs`, `src/app/ui/{mod,top_bar,central}.rs`, `assets/icon.png`
- **File da modificare**: `Cargo.toml`
- **Risultato verificabile**: avvio, scelta cartella, scansione fluida, "Ferma" immediato, treemap con max 50 blocchi
- **Dipendenze**: Iterazione 1

### Iterazione 3 — Navigazione

- **Obiettivo**: entrare nelle cartelle e muoversi con Indietro/Avanti/Su e breadcrumb
- **Branch**: `iter/03-navigazione`
- **File da creare**: `src/app/ui/nav_bar.rs`
- **File da modificare**: `src/app/{mod,actions}.rs`, `src/app/ui/central.rs`
- **Risultato verificabile**: doppio click entra, cronologia coerente, blocchi "file"/"altri" non navigabili
- **Dipendenze**: Iterazione 2

### Iterazione 4 — Eliminazione e protezioni

- **Obiettivo**: eliminare in sicurezza (Cestino o definitiva) con protezioni doppie e albero aggiornato senza riscansione
- **Branch**: `iter/04-eliminazione-protezioni`
- **File da creare**: `src/system/finder.rs`, `src/app/ui/{folder_menu,delete_dialog}.rs`
- **File da modificare**: `Cargo.toml`, `src/system/protection.rs`, `src/scanner/tree.rs`, `src/app/{mod,actions,update}.rs`, `src/app/ui/central.rs`
- **Risultato verificabile**: `/`, `/System`, Home rifiutate; Cestino recuperabile dal Finder; albero aggiornato
- **Dipendenze**: Iterazione 3

### Iterazione 5 — Filtri, albero e split

- **Obiettivo**: pannello laterale con filtri e classifiche, vista Albero e modalità Split
- **Branch**: `iter/05-filtri-albero-split`
- **File da creare**: `src/app/ui/{side_panel,tree_view}.rs`
- **File da modificare**: `src/app/{mod,actions}.rs`, `src/app/ui/central.rs`, `src/scanner/tree.rs`
- **Risultato verificabile**: ricerca in tempo reale, soglia logaritmica, filtro età, Top 10/Top 20, albero espandibile, Split
- **Dipendenze**: Iterazione 4

### Iterazione 6 — Barra disco, volumi e privilegi

- **Obiettivo**: mostrare capienza del volume, scegliere i volumi, indicare i privilegi e guidare l'Accesso completo al disco
- **Branch**: `iter/06-disco-volumi-privilegi`
- **File da creare**: `src/system/{disk,process}.rs`
- **File da modificare**: `Cargo.toml`, `src/system/protection.rs`, `src/app/{mod,actions,update}.rs`, `src/app/ui/top_bar.rs`
- **Risultato verificabile**: barra usato/libero corretta, menu volumi, badge Admin, guida che apre le Impostazioni di Sistema
- **Dipendenze**: Iterazione 2

### Iterazione 7 — Sincronizzazione live

- **Obiettivo**: aggiornare l'albero in modo incrementale quando il filesystem cambia
- **Branch**: `iter/07-sync-live`
- **File da creare**: `src/system/watcher.rs`
- **File da modificare**: `Cargo.toml`, `src/scanner/tree.rs`, `src/app/{mod,actions,update}.rs`
- **Risultato verificabile**: creare/eliminare un file da terminale aggiorna la vista entro ~1 s; spento durante la scansione
- **Dipendenze**: Iterazione 4

### Iterazione 8 — Junk Cleaner

- **Obiettivo**: trovare e pulire cache e artefatti di sviluppo verso il Cestino
- **Branch**: `iter/08-junk-cleaner`
- **File da creare**: `src/scanner/junk.rs`, `src/app/ui/junk_dialog.rs`
- **File da modificare**: `src/app/{mod,actions,update}.rs`, `src/app/ui/top_bar.rs`
- **Risultato verificabile**: elenco con dimensioni e totale, pulizia senza blocco UI, nessuna voce protetta
- **Dipendenze**: Iterazione 4

### Iterazione 9 — Duplicate Finder

- **Obiettivo**: trovare duplicati senza falsi positivi e permettere di eliminarli senza perdere tutte le copie
- **Branch**: `iter/09-duplicate-finder`
- **File da creare**: `src/scanner/duplicates.rs`, `src/app/ui/duplicates_dialog.rs`, `tests/duplicati.rs`
- **File da modificare**: `Cargo.toml`, `src/app/{mod,actions,update}.rs`, `src/app/ui/top_bar.rs`
- **Risultato verificabile**: stessa size/contenuto diverso non raggruppati; hard link esclusi; almeno una copia sempre tenuta
- **Dipendenze**: Iterazione 4

### Iterazione 10 — Supporto Windows

- **Obiettivo**: far funzionare tutte le funzioni esistenti su Windows
- **Branch**: `iter/10-windows`
- **File da creare**: nessuno previsto
- **File da modificare**: `Cargo.toml`, `src/system/{disk,finder,process,protection}.rs`, `src/scanner/{walker,junk}.rs`
- **Risultato verificabile**: build, clippy e test passano su Windows; scansione, disco, Cestino, UAC funzionano
- **Dipendenze**: Iterazioni 1–9

### Iterazione 11 — Export, cache e confronto

- **Obiettivo**: esportare in CSV/JSON, riaprire l'ultima scansione dalla cache e confrontare due scansioni
- **Branch**: `iter/11-export-cache-confronto`
- **File da creare**: `src/scanner/{export,cache,compare}.rs`, `src/app/ui/compare_dialog.rs`
- **File da modificare**: `Cargo.toml` (solo se approvato un formato), `src/app/{mod,actions,update}.rs`, `src/app/ui/top_bar.rs`
- **Risultato verificabile**: file export corretti, riapertura app con ultima scansione, differenze tra scansioni con delta
- **Dipendenze**: Iterazione 5

### Iterazione 12 — Supporto Linux

- **Obiettivo**: far funzionare l'app su Linux
- **Branch**: `iter/12-linux`
- **File da creare**: nessuno previsto
- **File da modificare**: `src/system/{finder,protection,disk,process}.rs`, `src/scanner/junk.rs`
- **Risultato verificabile**: build, clippy e test passano su Linux; funzioni principali verificate
- **Esito**: completata il 09/11/2026; build, clippy e test verificati in un container Linux; comportamento sul desktop Linux ancora 🔄 (CI/VM in it-13)
- **Dipendenze**: Iterazione 10

### Iterazione 13 — CI, bundle e README

- **Obiettivo**: pipeline CI su macOS/Windows/Linux, bundle `.app` e README onesto in italiano
- **Branch**: `iter/13-ci-readme`
- **File da creare**: `.github/workflows/{ci,release}.yml`, `assets/icon.icns`
- **File da modificare**: `Cargo.toml` (metadata bundle), `README.md`, `docs/changelog.md`
- **Risultato verificabile**: CI verde su tre sistemi; `cargo bundle --release` produce `MacDirViews.app` con icona
- **Dipendenze**: Iterazioni 1–12
- **Esito**: completata il 09/11/2026; CI verde su tre sistemi, bundle con icona provato; release su tag e icona nel Dock dal vivo ancora 🔄

### Iterazione 14 — Stop immediato della scansione

- **Obiettivo**: «Ferma» interrompe la scansione anche dentro cartelle enormi
- **Branch**: `iter/14-stop-scansione`
- **File da modificare**: `src/scanner/walker.rs`, `tests/scansione.rs`
- **Esito**: completata il 09/11/2026; blocco sul T7 non riproducibile, Ferma sul T7 ancora 🔄

---

## Rischi tecnici

| ID  | Rischio | Probabilità | Impatto | Mitigazione | Stato |
|-----|---------|------------|---------|-------------|-------|
| RT1 | Totale diverso da `du -sk` | Media | Alto | `blocks * 512`, test hard link, confronto manuale su `~` | Aperto |
| RT2 | Contesa sui lock durante scansione/disegno | Media | Alto | batch, copia locale in `refresh()`, nessun lock nel disegno | Aperto |
| RT3 | Cancellazione di un percorso critico | Bassa | Alto | `is_deletion_forbidden` doppio, Cestino di default, test | Aperto |
| RT4 | Falsi positivi duplicati | Media | Alto | hash completo, dedup inode, test dedicati | Aperto |
| RT5 | Nessuna macchina Windows/Linux per verifica manuale | Media | Medio | `cargo check --target`, container Linux per i test (it-12), CI su runner nativi, VM | Aperto |
| RT6 | Scope creep | Alta | Medio | scope bloccato in `spec.md` | Aperto |
| RT7 | Dipendenze aggiunte senza valutazione | Media | Basso | revisione a ogni iterazione | Aperto |
| RT8 | Formato cache/export (`serde`) non deciso | Media | Basso | decisione esplicita in it-11: formato scritto a mano | Chiuso |

---

## Strategia di testing

### Test manuali (obbligatori per ogni iterazione)

- Eseguire ogni caso documentato in `docs/test-matrix.md` dopo ogni iterazione.
- Testare sull'app reale (`cargo run --release`) con cartelle vere, inclusa `~`.
- Documentare l'esito in `docs/iterations/it-XX.md`.

### Test automatici

- Unitari per: `squarify`, `DirTree`, `protection`, `fmt_size`, parsing capienza disco.
- Integrazione in `tests/` con cartelle temporanee: hard link contati una volta, duplicati (contenuto diverso, hard link esclusi), scansione.
- `cargo clippy -- -D warnings` e `cargo test` a ogni iterazione.

### Criteri di accettazione dei test

Un'iterazione non è completa se:
- un test del caso limite documentato in `spec.md` fallisce;
- si verifica un crash non intercettato durante i test manuali;
- uno stato UI (in corso / errore / vuoto / dati) non viene mostrato correttamente.

---

## Strategia di documentazione

Dopo ogni iterazione aggiornare **obbligatoriamente**:

- `docs/iterations/it-XX.md` — log dell'iterazione (sempre)
- `docs/test-matrix.md` — se sono stati aggiunti o modificati test
- `docs/architecture.md` — se è stata presa una decisione architetturale rilevante
- `docs/spec.md` — solo se lo scope è cambiato (con motivazione esplicita)
- `docs/plan.md` — se il piano è stato rivisto
- `docs/changelog.md` — sezione [Non rilasciato]

---

## Definition of Done

Un'iterazione si considera **completata** quando:

- [ ] Il codice compila senza errori e senza warning non giustificati (`clippy -D warnings`)
- [ ] La funzionalità è testata sull'app reale
- [ ] Tutti i casi limite della funzionalità sono stati verificati
- [ ] Gli stati UI (in corso / errore / vuoto) sono gestiti dove applicabile
- [ ] Nessuna credenziale o dato sensibile è presente nel codice committato
- [ ] Il codice è stato letto e compreso dall'autore dopo la scrittura
- [ ] Il file `docs/iterations/it-XX.md` è aggiornato
- [ ] Il branch è stato unito a `develop` con `--no-ff` e commit semantico corretto
- [ ] Nessuna funzionalità esistente è stata rotta (regressione verificata manualmente)
