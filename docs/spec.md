# Specifica del progetto

## Titolo del progetto

DirTreeView

---

## Descrizione sintetica

DirTreeView mostra a colpo d'occhio dove finisce lo spazio su disco: scansiona una cartella o un
intero volume e lo rappresenta come mappa a blocchi proporzionali (treemap) e come albero
espandibile. Permette di liberare spazio in sicurezza (Cestino, pulizia di cache e residui di
sviluppo, ricerca di file duplicati). Stile WinDirStat / DaisyDisk, app desktop nativa per macOS
(primario), Windows e Linux, interamente in italiano.

---

## Utente target

- **Chi**: l'autore del progetto (uso personale), utente avanzato di macOS che sviluppa software
- **Contesto d'uso**: a casa o al lavoro, sul proprio computer, quando il disco si riempie o prima di
  una pulizia periodica
- **Obiettivo principale**: individuare in pochi secondi cartelle e file che occupano più spazio e
  rimuoverli in modo sicuro e recuperabile
- **Livello tecnico**: avanzato
- **Frequenza d'uso prevista**: occasionale (qualche volta al mese)

---

## Problema affrontato

Trovare cosa occupa spazio con Finder o `du` è lento e poco visivo: Finder non mostra le dimensioni
delle cartelle in modo aggregato, `du` richiede di leggere output testuale. Gli strumenti esistenti
(DaisyDisk, WinDirStat) sono a pagamento, non disponibili su tutte le piattaforme o non offrono
insieme pulizia degli artefatti di sviluppo (`node_modules`, `target/`, DerivedData) e ricerca di
duplicati affidabile. Serve uno strumento unico, veloce, con dimensioni reali su disco (non nominali)
e protezioni contro cancellazioni pericolose.

---

## Obiettivi del progetto

### Obiettivi di prodotto

- **O1**: scansionare una cartella da milioni di file mantenendo la UI fluida e un totale coerente con
  `du -sk` (blocchi reali, hard link contati una sola volta)
- **O2**: rendere immediatamente leggibile la distribuzione dello spazio (treemap, albero, split) con
  navigazione fluida tra cartelle
- **O3**: liberare spazio in modo sicuro: Cestino recuperabile, eliminazione definitiva con conferma
  forte, impossibilità di cancellare percorsi di sistema
- **O4**: recuperare spazio da cache, artefatti di sviluppo e file duplicati senza falsi positivi
- **O5**: funzionare su macOS, Windows e Linux con un'unica base di codice

### Obiettivi tecnici o didattici

- **OT1**: applicare concorrenza sicura in Rust (thread worker, stato condiviso, UI mai bloccata)
- **OT2**: tenere la logica (scanner, albero, duplicati, protezioni) separata dalla UI e testabile
  in isolamento

---

## Funzionalità obbligatorie

| ID  | Funzionalità | Collegata a | Input richiesto | Output atteso |
|-----|-------------|-------------|-----------------|---------------|
| F1  | Scansione cartella/volume, annullabile | O1 | cartella scelta (campo, Sfoglia, trascinamento, "Scansiona tutto") | totale occupato, file/s, durata, elenco cartelle illeggibili |
| F2  | Treemap interattiva | O2 | cartella scansionata | blocchi proporzionali (max 50 + "altri"), selezione con nome/dimensione/% |
| F3  | Navigazione | O2 | doppio click, Indietro/Avanti/Su, breadcrumb | vista sulla cartella scelta |
| F4  | Eliminazione sicura | O3 | blocco/file selezionato, scelta Cestino o definitiva | elemento rimosso, albero aggiornato senza riscansione |
| F5  | Filtri e classifiche | O2 | testo, soglia minima (MB, log), filtro età | Top 10 cartelle, Top 20 file, file inutilizzati |
| F6  | Vista Albero e Split | O2 | cambio modalità | albero espandibile con barre proporzionali, affiancabile alla treemap |
| F7  | Barra disco, volumi, privilegi | O1, O5 | selezione volume, riavvio come admin | capienza usato/libero, stato Admin, guida accesso completo al disco |
| F8  | Sincronizzazione live | O3 | modifiche del filesystem esterne | albero aggiornato in modo incrementale |
| F9  | Junk Cleaner | O4 | avvio ricerca, selezione voci | elenco con dimensioni, totale recuperabile, spostamento nel Cestino |
| F10 | Duplicate Finder | O4 | cartella, dimensione minima, opzione file nascosti | gruppi di duplicati verificati, spazio recuperabile, eliminazione sicura |
| F11 | Esportazione report | O2 | azione "Esporta" | file CSV o JSON con il contenuto della scansione |
| F12 | Cache dell'ultima scansione | O1 | avvio dell'app | ultima scansione ricaricata senza riscansionare |
| F13 | Confronto tra due scansioni | O2 | due scansioni (cache o corrente) | cartelle cresciute/diminuite/nuove/rimosse con delta |

---

## Funzionalità opzionali

Nessuna. Tutte le funzionalità sono incluse nell'MVP (decisione dell'autore).

---

## Requisiti non funzionali

### Prestazioni

- L'interfaccia resta a 60 FPS durante scansione, ricerca duplicati, junk ed eliminazione: nessuna
  operazione su disco gira sul thread UI.
- La UI non tiene mai un lock durante il disegno: copia i dati in strutture locali e rilascia subito.
- "Ferma scansione" interrompe il lavoro entro 1 secondo.
- La scansione sfrutta tutti i core disponibili; il percorso comune (file con un solo link) non usa lock.
- Avvio dell'app entro 3 secondi.

### Affidabilità

- Ogni errore (permesso negato, I/O, panic in un thread worker) è intercettato, registrato e mostrato
  in linguaggio comprensibile; nessun crash della UI per un panic di un worker.
- I dati già scansionati restano visibili in caso di errore successivo.
- Le cartelle illeggibili non interrompono la scansione: sono elencate come saltate.

### Usabilità

- Interfaccia interamente in italiano; nessuna stringa fuori dal modulo `strings`.
- Ogni azione produce feedback immediato; azioni distruttive sempre precedute da conferma esplicita.
- Gli errori indicano un'azione correttiva (es. concedere Accesso completo al disco).

### Manutenibilità

- Componenti piccoli a responsabilità unica; nessuna logica di business nelle funzioni di disegno UI.
- Nessun codice morto; `cargo clippy -- -D warnings` pulito.
- Nessuna duplicazione di logica (es. dimensioni, formattazione, protezioni in un solo punto).

### Sicurezza

- Nessuna credenziale nel codice.
- Mai eliminare `/`, figli diretti di `/` e `/Users`, cartelle di sistema, la Home o i suoi antenati
  (equivalenti su Windows e Linux); il controllo è rivalutato nel thread di eliminazione.
- L'eliminazione definitiva non segue symlink e non esce dall'albero scansionato.
- Nei duplicati almeno una copia per gruppo resta sempre non selezionata.
- Nessun processo esterno dove esiste un'API nativa.

### Compatibilità

- macOS (primario, versione corrente e precedente), Windows 10/11, Linux (distribuzioni desktop
  con X11/Wayland).
- Finestra 1100×720, minimo 700×450.
- Nessuna dipendenza hardware speciale; rendering GPU tramite egui.

---

## Schermate principali

| Schermata | Scopo | Dati mostrati | Azioni possibili |
|-----------|-------|---------------|-----------------|
| Finestra principale | scansione e analisi | barra superiore (percorso, volume, disco, privilegi), barra di navigazione, riga di stato, vista centrale, pannello laterale | scansionare, fermare, cambiare modalità, navigare |
| Vista Treemap | mappa a blocchi | blocchi per cartella/file, "file", "altri" | selezionare, entrare (doppio click), menu contestuale |
| Vista Albero | gerarchia | nodi espandibili con barre proporzionali | espandere, selezionare, menu contestuale |
| Vista Split | confronto visivo | treemap + albero | come sopra |
| Pannello laterale | filtri e classifiche | ricerca, soglia, filtro età, Top 10, Top 20, cartelle saltate | filtrare, applicare/resettare, aprire nel Finder |
| Dialog eliminazione | conferma | elementi, dimensione totale, tipo (Cestino/definitiva) | confermare, annullare |
| Dialog Junk Cleaner | pulizia | voci con categoria, dimensione, totale recuperabile | selezionare, pulire |
| Dialog Duplicate Finder | duplicati | gruppi, file, spazio recuperabile, avanzamento | selezionare copie, regola "tieni…", eliminare, annullare |
| Dialog confronto scansioni | differenze | cartelle con delta di dimensione | scegliere le due scansioni, esportare |
| Guida accesso completo al disco | permessi | istruzioni TCC | aprire le Impostazioni di Sistema |

---

## Flussi di navigazione

### Struttura principale

Finestra singola con modalità di vista (Treemap / Albero / Split), barra di navigazione stile browser
e dialog modali per eliminazione, Junk Cleaner, Duplicate Finder e confronto.

### Percorso principale (happy path)

Avvio → scelta cartella (Sfoglia, trascinamento o percorso) → scansione con avanzamento live →
treemap → doppio click su un blocco → entra nella cartella → selezione di un file → "Sposta nel
Cestino" → conferma → albero aggiornato.

### Navigazione verso la vista di dettaglio

Il doppio click su un blocco o su un nodo dell'albero entra nella cartella; il percorso corrente è
l'unico stato di navigazione, condiviso tra treemap, albero e breadcrumb.

### Gestione di "indietro"

Indietro/Avanti usano due pile di cronologia (`back_stack`, `fwd_stack`); "Su" va alla cartella padre;
un nuovo ingresso in una cartella svuota la pila Avanti. Escape chiude i dialog.

---

## Integrazioni esterne

Nessuna API di rete o servizio remoto. Il progetto usa solo API di sistema operativo:

| Integrazione | Scopo | Criticità | Alternativa se non disponibile |
|-------------|-------|-----------|-------------------------------|
| statvfs / GetDiskFreeSpaceExW | capienza del volume | Media | barra disco nascosta con messaggio |
| FSEvents / ReadDirectoryChangesW / inotify (via libreria) | sincronizzazione live | Bassa | polling ogni 2 s |
| Cestino di sistema | eliminazione recuperabile | Alta | eliminazione bloccata con messaggio |
| Finder / Esplora File / gestore file Linux | "Apri nel Finder" | Bassa | voce disabilitata |

---

## Dati locali

| Dato | Scopo | Durata prevista | Impatto se perso |
|------|-------|----------------|-----------------|
| Cache dell'ultima scansione | riapertura immediata, base per il confronto | fino a nuova scansione | nessuno: si riscansiona |
| Report esportati (CSV/JSON) | consultazione esterna | scelta dell'utente | nessuno |

---

## Permessi richiesti

| Permesso | Motivazione | Comportamento se negato |
|---------|-------------|------------------------|
| Accesso completo al disco (macOS, TCC) | leggere cartelle protette (Library, Mail…) | cartelle elencate come saltate; guida per concederlo |
| Elevazione amministratore (UAC / prompt) | leggere cartelle di altri utenti o di sistema | scansione parziale, cartelle saltate segnalate |

---

## Vincoli di progetto

- **Tempo disponibile**: nessuna scadenza
- **Complessità massima**: nessun backend, nessun account, nessuna rete; runtime nativo senza web
- **Risorse esterne**: nessuna (solo crate open source approvati)
- **Limitazioni del team**: uno sviluppatore, progetto per uso personale
- **Limitazioni tecniche**: i cloni APFS (copy-on-write) non sono rilevabili con `stat`: non vengono
  deduplicati e la limitazione è dichiarata in UI e nella documentazione

---

## Criteri di accettazione

### F1 — Scansione

- **Dato** che esiste una cartella con milioni di file
- **Quando** avvio la scansione
- **Allora** la UI resta fluida, il totale coincide con `du -sk` (blocchi reali), un file con più hard
  link è contato una sola volta e "Ferma" risponde entro 1 secondo

### F2 — Treemap

- **Dato** che una scansione è completata
- **Quando** osservo la treemap
- **Allora** vedo al massimo 50 blocchi più "altri", la somma delle aree coincide con l'area disponibile,
  nessun blocco si sovrappone; il click seleziona e mostra nome, dimensione, % del padre

### F3 — Navigazione

- **Dato** che sono in una cartella scansionata
- **Quando** faccio doppio click su un blocco, poi Indietro, Avanti, Su o un elemento del breadcrumb
- **Allora** la vista segue la cronologia attesa; i blocchi "file" e "altri" non sono navigabili

### F4 — Eliminazione sicura

- **Dato** che seleziono un elemento
- **Quando** scelgo "Sposta nel Cestino" e confermo
- **Allora** l'elemento è recuperabile dal Finder e l'albero si aggiorna senza riscansione;
  per `/`, `/System`, Home o cartelle di primo livello l'azione è rifiutata, anche nel thread di eliminazione

### F5 — Filtri e classifiche

- **Dato** che ho una scansione
- **Quando** scrivo nella ricerca, imposto una soglia o il filtro "> 1 Anno fa"
- **Allora** viste, Top 10 e "File inutilizzati" si aggiornano coerentemente; Resetta ripristina tutto

### F6 — Albero e Split

- **Dato** che ho una scansione
- **Quando** cambio modalità
- **Allora** l'albero mostra nodi espandibili ordinati per dimensione con barre proporzionali e Split mostra
  entrambe le viste sincronizzate sulla stessa cartella

### F7 — Barra disco, volumi, privilegi

- **Dato** che l'app è avviata
- **Quando** scelgo un volume dal menu
- **Allora** vedo nome, usato e libero; il badge indica se l'app è Admin e la guida apre le Impostazioni di Sistema

### F8 — Sincronizzazione live

- **Dato** che la scansione è finita
- **Quando** un file della cartella viene creato o eliminato da un altro programma
- **Allora** entro circa 1 secondo l'albero aggiorna solo il ramo toccato; durante una scansione il watcher è spento

### F9 — Junk Cleaner

- **Dato** che avvio il Junk Cleaner
- **Quando** seleziono voci e premo "Pulisci selezionati"
- **Allora** vengono spostate nel Cestino e il totale recuperato è mostrato; la UI non si blocca

### F10 — Duplicate Finder

- **Dato** che due file hanno stessa dimensione e contenuto diverso
- **Quando** eseguo la ricerca
- **Allora** non risultano duplicati; i hard link allo stesso inode non risultano duplicati;
  in ogni gruppo il pulsante elimina è disabilitato se tutte le copie sono selezionate

### F11 — Esportazione

- **Dato** che ho una scansione
- **Quando** scelgo Esporta CSV o JSON
- **Allora** il file contiene percorso, dimensione, tipo e data per ogni elemento mostrato

### F12 — Cache

- **Dato** che ho completato una scansione e chiuso l'app
- **Quando** riapro l'app
- **Allora** l'ultima scansione è disponibile senza riscansionare, con data di creazione visibile

### F13 — Confronto

- **Dato** che ho due scansioni della stessa radice
- **Quando** le confronto
- **Allora** vedo cartelle nuove, rimosse, cresciute e diminuite con il delta in byte

---

## Casi limite da gestire obbligatoriamente

### Input

- [ ] Percorso vuoto, inesistente o con `~`
- [ ] Percorso che è un file e non una cartella
- [ ] Avvio ripetuto rapido della scansione (doppio click su Start)

### Filesystem

- [ ] Cartelle senza permesso di lettura
- [ ] Symlink ciclici o verso l'esterno (mai seguiti)
- [ ] Hard link multipli, file sparse
- [ ] File eliminato durante la scansione
- [ ] Volume scollegato durante la scansione
- [ ] Nomi con caratteri speciali o Unicode, percorsi molto lunghi
- [ ] Cartella vuota (stato empty)

### Dati locali

- [ ] Cache corrotta o di versione diversa: ignorata con messaggio, nessun crash
- [ ] Disco pieno durante esportazione o salvataggio cache

### Stato dell'app

- [ ] Eliminazione di un elemento già sparito
- [ ] Chiusura dell'app con scansione o ricerca duplicati in corso
- [ ] Panic in un thread worker: errore in `status`, UI viva

---

## Rischi principali

| ID  | Rischio | Prob. | Impatto | Mitigazione |
|-----|---------|-------|---------|-------------|
| R1  | Cancellazione di dati importanti | Bassa | Alto | protezioni doppie, Cestino predefinito, conferma esplicita |
| R2  | Falsi positivi nei duplicati | Media | Alto | hash completo BLAKE3 + dedup per inode + vincolo "almeno una copia" |
| R3  | Dimensioni diverse da `du` | Media | Medio | blocchi reali, hard link, test con tempdir |
| R4  | Prestazioni su milioni di file | Media | Alto | walker parallelo, solo `d_type`, batch, nessun lock nel disegno |
| R5  | Differenze di piattaforma (Windows/Linux) | Alta | Medio | `cfg` isolati in `system/`, CI su tre sistemi |
| R6  | Scope creep | Alta | Medio | MVP definito qui, nessuna aggiunta fuori dalle iterazioni |
| R7  | Cloni APFS non rilevabili | Certa | Basso | limitazione documentata, nessuna promessa di deduplicazione |

---

## Versione MVP

L'applicazione è considerata consegnabile quando:

1. F1–F13 funzionano correttamente su macOS, Windows e Linux
2. I criteri di accettazione F1–F13 sono tutti verificati
3. Tutti i casi limite sono gestiti
4. `cargo build --release`, `cargo clippy -- -D warnings` e `cargo test` passano su CI (macOS, Windows, Linux)
5. `cargo bundle --release` produce `DirTreeView.app` con icona
6. Nessun crash riproducibile
7. README in italiano e documentazione aggiornati

Non esistono funzionalità opzionali: tutto ciò che è elencato fa parte del MVP.
