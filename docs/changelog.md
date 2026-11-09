# Changelog

Tutte le modifiche significative al progetto sono documentate in questo file.

Il formato segue [Keep a Changelog](https://keepachangelog.com/it/1.0.0/).
Il versionamento segue [Semantic Versioning](https://semver.org/lang/it/): `MAJOR.MINOR.PATCH`

- **MAJOR**: cambiamento incompatibile con le versioni precedenti
- **MINOR**: nuova funzionalità compatibile con le versioni precedenti
- **PATCH**: correzione di bug compatibile con le versioni precedenti

---

## [Non rilasciato]

<!-- Questa sezione raccoglie le modifiche su `develop` non ancora rilasciate su `main`.
     Quando si fa un rilascio, questa sezione diventa la nuova versione
     e viene creata una nuova sezione [Non rilasciato] vuota. -->

---

## [0.1.0] — 2026-11-09

### Corretto
- Lo stop della scansione è controllato anche mentre si legge una cartella con moltissime voci

### Aggiunto
- Scansione parallela con dimensioni reali su disco (come `du`), hard link contati una volta e i 20 file più grandi
- Albero delle cartelle `DirTree` e algoritmo squarified treemap
- Harness da riga di comando per confrontare il totale con `du -sk`
- Finestra egui: scelta cartella (campo, Sfoglia, trascinamento, Scansiona tutto), scansione annullabile e treemap che si aggiorna in tempo reale
- Navigazione: doppio click per entrare nelle cartelle, Indietro/Avanti/Su e breadcrumb cliccabile
- Selezione dei blocchi con nome, dimensione e percentuale; blocco "altri" oltre i 50 elementi
- Eliminazione dal menu contestuale (click destro): Sposta nel Cestino, Elimina definitivamente (con casella di conferma) e Apri nel Finder
- Protezioni: `/`, figli di `/` e `/Users`, cartelle di sistema, Home e antenati non eliminabili, controllo anche nel thread
- L'albero e il totale si aggiornano dopo l'eliminazione senza riscansione
- Pannello laterale: ricerca per nome, soglia minima logaritmica, filtro età, Top 10 cartelle, Top 20 file, file inutilizzati e cartelle saltate
- Viste Albero (nodi espandibili con barre proporzionali) e Split, con selezione condivisa
- Data di modifica salvata per ogni nodo durante la scansione
- Barra disco usato/libero del volume corrente, menu Volumi (scelta = scansione), badge Admin e guida all'Accesso completo al disco con apertura delle Impostazioni di Sistema
- Sincronizzazione live: a scansione finita l'albero si aggiorna entro ~1 s a creazioni, eliminazioni e variazioni di dimensione fatte da altri programmi, rileggendo solo le cartelle toccate (debounce 300 ms, tetto di 500 cartelle per ciclo); indicatore "● Live" nella barra di stato, polling ogni 2 s se l'osservazione nativa non parte
- Duplicate Finder: cerca nella radice dell'ultima scansione file con stessa dimensione e stesso hash BLAKE3 (hard link esclusi, soglia minima e file nascosti opzionali); regola "tieni il più recente", almeno una copia per gruppo sempre conservata, spostamento nel Cestino con conferma
- Junk Cleaner: cerca nella Home cache utente, log, DerivedData, cache dei gestori di pacchetti, `node_modules`, `__pycache__` e `target/` riconosciuti dai file marcatori; elenco con dimensioni e totale selezionato, conferma e spostamento nel Cestino in un thread (mai eliminazione definitiva)
- Supporto Windows (compilazione verificata, comportamento non ancora provato su una macchina Windows): capienza disco, elenco unità, cartelle di sistema escluse, hard link nei duplicati, cartelle di Junk Cleaner, badge Admin e "Riavvia come amministratore" con UAC, data locale
- Dipendenza `windows-sys` (solo Windows)
- Esporta in CSV o JSON tutti gli elementi della scansione (percorso, tipo, dimensione, data ISO UTC)
- Archivio delle ultime 5 scansioni complete per cartella (formato testo versionato, nella directory cache dell'utente); l'ultima si riapre all'avvio con data visibile e in sola lettura (eliminazione bloccata finché non si riscansiona)
- Confronto tra due scansioni della stessa cartella: nuove, rimosse, cresciute e diminuite con delta in byte, filtro per tipo, esportazione CSV delle differenze
- Cache corrotta o di versione diversa ignorata con messaggio; disco pieno comunicato senza perdere i dati
- Supporto Linux (compilazione, clippy e test verificati in un container Linux; interfaccia non ancora provata su un desktop Linux): volumi in `/media/<utente>`, `/run/media/<utente>` e `/mnt`, protezioni per `/etc`, `/var`, `/boot`, `/home`… e simili, scansione di `/` senza `/proc`, `/sys`, `/dev`, `/run`, `/media`, `/mnt`, `/snap`
- Junk Cleaner: cache in `~/.cache` (con `pip` e `yarn` come cache dei pacchetti); `snap` non attraversato

### Modificato
- La voce "Apri nel Finder" si chiama "Apri nel file manager" su Linux e "Mostra in Esplora file" su Windows; l'apertura del file manager non lascia più processi zombie
- App rinominata in MacDirViews
- Lo scanner scrive i risultati nell'albero condiviso invece di restituirlo a fine scansione

### Corretto
-

- CI su GitHub Actions (macOS, Windows, Ubuntu: build, clippy, test) e workflow di rilascio su tag (`.dmg`, `.zip`, `.tar.gz`, non ancora eseguito)
- Bundle macOS con `cargo bundle --release` (`MacDirViews.app` e `.dmg`) e icona `assets/icon.icns`
- README in italiano con installazione, nota Gatekeeper (`xattr -cr`), build, Accesso completo al disco e limitazioni

### Modificato
- Su macOS il Dock usa l'icona del bundle (con i bordi arrotondati del sistema) invece di un quadrato impostato a runtime; su Windows e Linux l'icona ha gli angoli arrotondati

### Corretto
- Test dipendenti dal sistema (separatore dei percorsi, utente root, dimensione su Windows): ora passano anche su Windows

### Rimosso
- Harness da riga di comando di it-01 (sostituito dalla finestra)

---

<!-- Esempio di sezione di versione rilasciata. Copiare il blocco qui sotto
     per ogni nuovo rilascio. -->

<!--
## [1.0.0] — AAAA-MM-GG

### Aggiunto
- Prima versione rilasciata.
- [Funzionalità F1]: descrizione della funzionalità aggiunta.
- [Funzionalità F2]: descrizione della funzionalità aggiunta.

### Modificato
- [Componente X]: descrizione della modifica.

### Corretto
- [Bug Y]: descrizione del bug corretto e comportamento atteso.

### Rimosso
- [Funzionalità Z]: rimossa perché [motivazione].
-->
