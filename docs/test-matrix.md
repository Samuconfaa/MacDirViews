# Matrice dei test

Questo file raccoglie tutti i casi di test manuali del progetto, organizzati
per area funzionale. Va aggiornato ogni volta che viene aggiunta o modificata
una funzionalità.

I test qui documentati sono il riferimento per la verifica al termine di ogni
iterazione e per il controllo delle regressioni nelle iterazioni successive.

---

## Convenzioni

**ID test**: `TC-[AREA]-[numero]`
- `TC-F1-01` = primo test della funzionalità F1
- `TC-CL-01` = primo test di un caso limite (cross-feature)
- `TC-REG-01` = test di regressione

**Esito**:
- ✅ Superato
- ❌ Fallito
- ⏭ Saltato (motivare)
- 🔄 Da eseguire

---

## Area: F1 — Scansione e dimensioni reali

Verifica in it-01 tramite harness da riga di comando (`cargo run --release -- <percorso>`) e `cargo test`.

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|--------------|-------|-----------------|-------|------|
| TC-F1-01 | Totale uguale a `du -sk` | cartella reale con molti file | 1. `du -sk <cartella>` 2. `cargo run --release -- <cartella>` | KiB stampati uguali a `du -sk` | ✅ | |
| TC-F1-02 | Hard link contati una volta | cartella con un file e due hard link | `cargo test hard_link_contati_una_volta` | un solo nome porta la dimensione | ✅ | automatico |
| TC-F1-03 | Cartella illeggibile saltata | sottocartella con permessi 000 | `cargo test cartella_illeggibile_e_saltata_senza_errore` | scansione riuscita, cartella in `skipped` | ✅ | automatico |
| TC-F1-04 | Top 20 file ordinati | 25 file di dimensioni diverse | `cargo test i_file_piu_grandi_sono_ordinati_e_limitati_a_venti` | 20 file, dal maggiore al minore | ✅ | automatico |
| TC-F1-05 | Annullamento | flag di annullamento attivo | `cargo test la_cancellazione_restituisce_un_risultato_parziale` | `cancelled == true`, risultato parziale | ✅ | automatico |
| TC-F1-06 | Nessuna sovrapposizione nella treemap | elementi di dimensioni molto diverse | `cargo test squarify` | blocchi dentro i limiti, senza sovrapposizioni, aree proporzionali | ✅ | automatico |

---

## Area: F2 — Treemap e scansione da interfaccia (it-02)

Verifica manuale con `cargo run --release`.

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|--------------|-------|-----------------|-------|------|
| TC-F2-01 | Scansione da campo | app avviata | 1. scrivi `~/Downloads` 2. premi Scansiona (o Invio) | treemap che cresce, stato "Scansione in corso… N file", al termine "Scansione completata" e totale in basso a destra | ✅ | /opt: 112899 file in 0,5 s, treemap live |
| TC-F2-02 | Sfoglia | app avviata | premi Sfoglia… e scegli una cartella | la scansione parte da sola sulla cartella scelta | 🔄 | |
| TC-F2-03 | Trascinamento | app avviata | trascina una cartella dal Finder sulla finestra | percorso nel campo e scansione avviata | 🔄 | |
| TC-F2-04 | Scansiona tutto | app avviata | premi Scansiona tutto | scansione di `/`, UI fluida, treemap che si aggiorna | ✅ | `/` scansionata, UI reattiva |
| TC-F2-05 | Ferma | scansione di `/` in corso | premi Ferma | stato "Interruzione…", poi "Scansione interrotta (risultato parziale)" entro 1 s; treemap parziale visibile | ✅ | interrotta a 6,6 s con risultato parziale |
| TC-F2-06 | Selezione blocco | scansione completata | clicca un blocco | bordo bianco e barra di stato con nome, dimensione, % della cartella; tooltip al passaggio | ✅ | bordo bianco, "homebrew — 1,7 GB — 100,0% della cartella" |
| TC-F2-07 | Massimo 50 blocchi + altri | cartella con più di 50 elementi | osserva la treemap | al più 50 blocchi più un blocco grigio "altri (N)" | ✅ | blocco "altri (19)" visibile in Cellar |
| TC-F2-08 | Doppio avvio | app avviata | premi Scansiona due volte in rapida successione | una sola scansione | 🔄 | |

---

## Area: F3 — Navigazione (it-03)

Verifica manuale con `cargo run --release`; la logica della cronologia ha anche unit test (`cargo test navigare`, `indietro`, `su_porta`).

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|--------------|-------|-----------------|-------|------|
| TC-F3-01 | Entrare con doppio click | scansione completata | doppio click su un blocco cartella | treemap della sottocartella; breadcrumb con una voce in più; Indietro attivo | ✅ | /opt › homebrew › Cellar |
| TC-F3-02 | Indietro e Avanti | entrati in due cartelle | Indietro, Indietro, Avanti | vista e breadcrumb seguono la cronologia | ✅ | Indietro/Avanti coerenti |
| TC-F3-03 | Su | dentro una sottocartella | premi Su | si torna alla cartella genitore; Su disabilitato alla radice | ✅ | Su disabilitato alla radice |
| TC-F3-04 | Breadcrumb | dentro due livelli | clicca la voce della radice nel breadcrumb | si torna alla radice; Indietro riporta alla cartella di prima | ✅ | click su "opt" nel breadcrumb; Indietro riporta a Cellar |
| TC-F3-05 | Avanti svuotato | dopo un Indietro | entra in un'altra cartella | Avanti disabilitato | ✅ | dopo Su, Avanti disabilitato (Su = nuovo ingresso) |
| TC-F3-06 | File e "altri" non navigabili | cartella con file | doppio click su un file e su "altri" | nessun cambio di cartella | 🔄 | |
| TC-F3-07 | Navigare durante la scansione | scansione di `/` in corso | doppio click su una cartella già comparsa | la treemap di quella cartella si aggiorna live | 🔄 | |
| TC-F3-08 | Nuova scansione | dentro una sottocartella | avvia una nuova scansione | cronologia azzerata, vista alla radice | 🔄 | |

---

## Area: F4 — Eliminazione sicura (it-04)

Verificata sull'app reale su una cartella temporanea; la logica ha anche test automatici (`cargo test protezione`, `tests/eliminazione.rs`).

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|--------------|-------|-----------------|-------|------|
| TC-F4-01 | Sposta nel Cestino | scansione di una cartella di prova | click destro su un file → Sposta nel Cestino → conferma | file fuori dalla cartella, in `~/.Trash`; blocco sparito, totale ridotto, nessuna riscansione | ✅ | verificato anche da test automatico |
| TC-F4-02 | Eliminazione definitiva | come sopra | click destro su una cartella → Elimina definitivamente → spunta la casella → conferma | cartella eliminata dal disco; pulsante disattivato prima della casella | ✅ | |
| TC-F4-03 | Annulla | dialog aperto | premi Annulla | nulla eliminato, dialog chiuso | ✅ | provato su `Library` della Home |
| TC-F4-04 | Percorso protetto | scansione di `/Users` | click destro sulla Home | Cestino ed Elimina disabilitati | ✅ | `/`, `/System`, `/usr/bin` coperti da unit test e `tests/eliminazione.rs` |
| TC-F4-05 | Protezione nel thread | — | `delete_path` su `/`, `/System`, Home | errore "Percorso protetto", nulla toccato | ✅ | test automatico |
| TC-F4-06 | Symlink non seguito | link a una cartella | elimina il link | sparisce il link, il bersaglio resta | ✅ | test automatico |
| TC-F4-07 | Elemento già sparito | file rimosso da fuori | elimina | nessun errore, vista aggiornata | ✅ | test automatico (`AlreadyGone`) |
| TC-F4-08 | Apri nel Finder | elemento selezionato | click destro → Apri nel Finder | Finder si apre con l'elemento | ✅ | Finder aperto su `Utenti` |
| TC-F4-09 | Click destro nel vuoto o su "altri" | blocco "altri" | click destro | menu non si apre | ✅ | provato in it-05 su cartella con 60 file |
| TC-F4-10 | Eliminare durante la scansione | scansione in corso | click destro | voci di eliminazione disabilitate | 🔄 | la scansione di `/Users` è finita prima del click; coperto solo dal codice (`can_delete_selected`) |
| TC-F4-11 | Cronologia dopo eliminazione | cartella eliminata presente in Avanti/Indietro | elimina e premi Avanti | l'id eliminato non è più in cronologia | ✅ | unit test `l_eliminazione_aggiorna_albero_cronologia_e_selezione` |

---

## Area: F5/F6 — Filtri, classifiche, Albero e Split (it-05)

Verifica manuale su una cartella di prova (file di date diverse, una cartella con 60 file); la logica ha anche unit test (`filter.rs`, `block.rs`, `filtri_tests`).

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|--------------|-------|-----------------|-------|------|
| TC-F5-01 | Ricerca in tempo reale | scansione completata | scrivi "foto" nel campo Cerca | treemap, albero e classifiche mostrano solo i file corrispondenti; totale invariato | ✅ | |
| TC-F5-02 | Soglia logaritmica | come sopra | trascina lo slider | etichetta in MB/GB, viste che nascondono i file sotto soglia; a 32,7 MB nessun file | ✅ | limiti 0 e massimo coperti da unit test |
| TC-F5-03 | Filtro età | file con mtime vecchio e recente | scegli "> 1 anno fa" | restano solo i file vecchi, i recenti spariscono | ✅ | |
| TC-F5-04 | Nessuna corrispondenza | come sopra | cerca "zzz" | "Nessun elemento corrisponde ai filtri", liste vuote, Resetta attivo | ✅ | |
| TC-F5-05 | Resetta | filtri attivi | premi Resetta | tutto ripristinato | ✅ | |
| TC-F5-06 | Top 10 / Top 20 / inutilizzati | scansione completata | leggi il pannello | liste ordinate per dimensione, inutilizzati = file > 1 anno | ✅ | |
| TC-F5-07 | Click su una classifica | pannello con liste | click su "Foto.png" | si apre la sua cartella, file selezionato nella treemap e nell'albero | ✅ | |
| TC-F5-08 | Filtri durante la scansione | scansione lunga in corso | scrivi nella ricerca | risultati parziali, aggiornati ogni secondo | 🔄 | scansione di prova finita prima del click; coperto dal codice |
| TC-F5-09 | Cartelle saltate | volume con cartelle illeggibili | apri "Cartelle saltate" e clicca una voce | elenco con motivo; click apre il Finder | 🔄 | la cartella di prova non ha cartelle saltate (mostra "0") |
| TC-F6-01 | Vista Albero | scansione completata | seleziona Albero, espandi una cartella | righe ordinate per dimensione con barre proporzionali | ✅ | |
| TC-F6-02 | Split | scansione completata | seleziona Split | treemap e albero affiancati sulla stessa cartella, selezione condivisa | ✅ | |
| TC-F6-03 | Menu contestuale nell'albero | albero visibile | click destro su una riga | Apri nel Finder, Cestino, Elimina definitivamente | ✅ | |
| TC-F6-04 | Doppio click nell'albero | albero visibile | doppio click su una cartella | si entra nella cartella | 🔄 | non provato |

---

## Area: F7 — Barra disco, volumi e privilegi (it-06)

Barra e menu provati sull'app reale (T7 montato); la logica ha unit test (`disk.rs`, `process.rs`, `protection.rs`, `actions.rs`).

| ID | Caso | Precondizione | Azione | Esito atteso | Esito | Note |
|----|------|---------------|--------|--------------|-------|------|
| TC-F7-01 | Barra all'avvio | app appena avviata | guarda la seconda riga | "Macintosh HD: usati · liberi su totale" con barra proporzionale | ✅ | 91,7 GB usati, 136,6 liberi su 228,3 |
| TC-F7-02 | Menu Volumi | app avviata | apri Volumi | elenco con Macintosh HD e i volumi montati | ✅ | Macintosh HD, Recovery, Samsung T7 |
| TC-F7-03 | Scelta volume | menu aperto | scegli Samsung T7 | campo percorso `/Volumes/Samsung T7`, scansione parte, barra mostra T7 | ✅ | 117,1 usati su 931,3, coerente con `df` |
| TC-F7-04 | Menu durante scansione | scansione in corso | guarda Volumi | menu disabilitato | ✅ | |
| TC-F7-05 | Guida Accesso completo al disco | macOS | clicca il bottone, poi "Apri Impostazioni di Sistema" | finestra con 4 passi; si aprono le Impostazioni di Sistema; Chiudi la chiude | ✅ | processo System Settings avviato 12 s prima del controllo |
| TC-F7-06 | Badge Admin | app avviata come root | guarda la seconda riga | badge "Admin" | 🔄 | serve `sudo` (password): coperto solo da test su `is_root` |
| TC-F7-07 | Capienza non leggibile | percorso su volume sparito | scansiona/rimuovi volume | barra nascosta con messaggio | 🔄 | coperto da test (`un_errore_disco_nasconde_la_barra_e_lo_comunica`), non provato nella UI |
| TC-F7-08 | Barra a fine scansione/eliminazione | scansione terminata | elimina un elemento | barra ricalcolata | 🔄 | ricalcolo a fine scansione visto solo indirettamente; eliminazione non riprovata |

---

## Casi limite (cross-feature)

<!-- Scenari che coinvolgono più funzionalità o che testano i confini del sistema.
     Questi test vanno eseguiti dopo ogni iterazione, non solo quella di riferimento. -->

| ID | Descrizione | Area coinvolta | Passi | Risultato atteso | Esito | Note |
|----|-------------|---------------|-------|-----------------|-------|------|
| TC-CL-01 | Percorso vuoto, solo spazi, inesistente o file | F1, F2 | scrivi il percorso e premi Scansiona | messaggio rosso in italiano sotto il campo, nessuna scansione | ✅ | solo percorso inesistente provato nella UI; vuoto/file coperti da unit test |
| TC-CL-07 | Cartella vuota | F2 | scansiona una cartella senza file | "La cartella è vuota" al centro | 🔄 | |
| TC-CL-02 | Nessuna connessione di rete | [F1, F3] | [disabilitare rete, eseguire azione] | [errore visibile, nessun crash] | 🔄 | |
| TC-CL-03 | Risposta API con errore (5xx) | [F1] | [simulare errore, eseguire azione] | [messaggio errore, pulsante riprova] | 🔄 | |
| TC-CL-04 | Risposta API con lista vuota | [F1, F2] | [ricerca senza risultati] | [stato empty visibile] | 🔄 | |
| TC-CL-05 | Stessa azione eseguita più volte rapidamente | [F1] | [tap ripetuto su azione] | [nessun comportamento duplicato] | 🔄 | |
| TC-CL-06 | Ritorno in foreground dopo lunga inattività | [tutti] | [mettere in background, attendere, riaprire] | [stato coerente, nessun crash] | 🔄 | |

---

## Area: F8 — Sincronizzazione live (it-07)

Provata sull'app reale scansionando una cartella temporanea e modificandola da terminale; la logica ha test in `tests/sync_live.rs` e unit test in `tree.rs`/`actions.rs`.

| ID | Caso | Precondizione | Azione | Esito atteso | Esito | Note |
|----|------|---------------|--------|--------------|-------|------|
| TC-F8-01 | Creazione file e cartella | scansione finita, "● Live" in barra | da terminale crea un file da 5 MB e una cartella con un file | entro ~1 s blocchi e totale si aggiornano | ✅ | totale 3,8 → 10,5 MB in <1,2 s |
| TC-F8-02 | Eliminazione file | come sopra | da terminale elimina un file | il blocco scompare, totale ridotto | ✅ | |
| TC-F8-03 | Tempesta di eventi | come sopra | crea 40 cartelle da 30 file in un ciclo | totale finale uguale a `du` e a una riscansione | ✅ | 12,3 MB = `du`; la riscansione dà 12,3 MB, 1203 file |
| TC-F8-04 | Watcher spento in scansione | scansione in corso | avvia una nuova scansione | il watcher si ferma prima; a fine scansione riparte ("● Live") | ✅ | riscansione provata; l'indicatore ricompare |
| TC-F8-05 | Cartella in vista eliminata | si è entrati in una cartella | da terminale elimina quella cartella | ritorno alla radice, selezione e cronologia ripulite | 🔄 | coperto da test (`la_sincronizzazione_ripulisce_stato…`), non provato nella UI |
| TC-F8-06 | Fallback a polling | osservazione nativa non disponibile | — | "● Live (controllo ogni 2 s)" e messaggio | 🔄 | non riproducibile su macOS; solo codice |
| TC-F8-07 | Eliminazione fatta dall'app | scansione finita | elimina un elemento dal menu | nessun doppio aggiornamento né errori | 🔄 | richiede click destro (controllo schermo intero); coperto da idempotenza (`un_nodo_staccato…`, `…seconda_sincronizzazione_non_cambia_nulla`) |

---

## Area: F9 — Junk Cleaner (it-08)

Provato sull'app reale avviata con `HOME` puntato a una Home di prova (scratchpad) con `node_modules`, `target`, cache, log, una cartella vuota e una cartella di documenti; la logica ha test in `scanner/junk.rs`, `app/junk.rs` e `tests/junk.rs`.

| ID | Caso | Precondizione | Azione | Esito atteso | Esito | Note |
|----|------|---------------|--------|--------------|-------|------|
| TC-F9-01 | Ricerca | nessuna scansione in corso | "Junk Cleaner…" | elenco con categoria, percorso e dimensione, più grandi prima; documenti e cartella vuota esclusi | ✅ | 4 voci (Rust 4,8 MB, Node 2,9 MB, Cache 1,4 MB, Log 784 KB) |
| TC-F9-02 | Selezione e totale | elenco | spunta due voci | "Selezionate: 2 — recuperabili 6,2 MB"; nessuna voce preselezionata | ✅ | |
| TC-F9-03 | Annulla conferma | voci spuntate | "Pulisci selezionati" poi "Annulla" | torna all'elenco con la selezione intatta | ✅ | |
| TC-F9-04 | Pulizia nel Cestino | come sopra | "Pulisci" poi "Sposta nel Cestino" | voci nel Cestino (non eliminate), totale recuperato mostrato, barra di stato aggiornata | ✅ | `target` e `com.demo.app` in `~/.Trash`; 6,2 MB |
| TC-F9-05 | Riapertura | dopo la pulizia | riapri il dialog | restano solo le voci non pulite | ✅ | |
| TC-F9-06 | Nessun residuo | tutte le voci pulite | riapri il dialog | "Nessun residuo trovato." | ✅ | |
| TC-F9-07 | Disabilitato in scansione | scansione in corso | guarda il pulsante | "Junk Cleaner…" non cliccabile | ✅ | |
| TC-F9-08 | Marcatori richiesti | `node_modules` senza `package.json`, `target` senza `Cargo.toml` | ricerca | non proposti | ✅ | solo test automatici |
| TC-F9-09 | Ferma ricerca | ricerca lunga | "Ferma" | elenco parziale con avviso | 🔄 | ricerca su Home di prova troppo rapida; coperto da test di annullamento |
| TC-F9-10 | Voce non spostabile | permesso negato | pulizia | voce elencata in "Non spostati" con il motivo | 🔄 | non riproducibile senza privilegi; codice e protezioni in test |

---

## Area: F10 — Duplicate Finder (it-09)

Provato sull'app reale scansionando un volume di prova (immagine disco temporanea `DupTest`, poi smontata) con 3 copie da 2,9 MB, 3 copie da 1,9 MB, due file di pari dimensione e contenuto diverso; la logica ha test in `scanner/duplicates.rs`, `app/duplicates.rs` e `tests/duplicati.rs`.

| ID | Caso | Precondizione | Azione | Esito atteso | Esito | Note |
|----|------|---------------|--------|--------------|-------|------|
| TC-F10-01 | Pulsante disabilitato senza scansione | app appena avviata | guarda "Duplicati…" | non cliccabile | ✅ | |
| TC-F10-02 | Ricerca | scansione completata | "Duplicati…" poi "Cerca duplicati" | 2 gruppi, recuperabili 9,5 MB; `z1`/`z2` (stessa size, contenuto diverso) non raggruppati | ✅ | |
| TC-F10-03 | Tieni il più recente | gruppi mostrati | "Tieni il più recente" | in ogni gruppo una sola copia non spuntata (la più recente) | ✅ | |
| TC-F10-04 | Almeno una copia resta | 2 copie spuntate su 3 | prova a spuntare l'ultima | checkbox disabilitata, click ignorato | ✅ | |
| TC-F10-05 | Annulla conferma | copie spuntate | "Sposta nel Cestino…" poi "Annulla" | torna ai gruppi con la selezione intatta | ✅ | |
| TC-F10-06 | Eliminazione nel Cestino | come sopra | conferma | 4 copie spostate (9,5 MB), copie tenute ancora al loro posto, albero aggiornato dalla sincronizzazione live | ✅ | cestino del volume (`.Trashes`) |
| TC-F10-07 | Nessun duplicato | dopo la pulizia | "Cerca di nuovo" | "Nessun duplicato trovato." | ✅ | |
| TC-F10-08 | Esc chiude | dialog aperto | Esc | dialog chiuso | ✅ | |
| TC-F10-09 | Hard link esclusi | due nomi dello stesso inode | ricerca | non formano un gruppo | ✅ | solo test automatici (la copia sul volume di prova non conserva gli hard link) |
| TC-F10-10 | Differenza oltre il blocco parziale | stessa size e stessi primi 64 KiB | ricerca | non raggruppati | ✅ | solo test automatici |
| TC-F10-11 | Ferma ricerca | ricerca lunga | "Ferma" | nessun risultato con avviso | 🔄 | ricerca di prova troppo rapida; coperto da test di annullamento |
| TC-F10-12 | File non leggibile | permesso negato | ricerca | file escluso e contato in avviso | 🔄 | non riproducibile senza privilegi |

---

## Area: F11 — Supporto Windows (it-10)

Nessuna macchina Windows disponibile: tutti i casi sono 🔄 fino a CI/VM (it-12). Verificati solo
compilazione e clippy sul target `x86_64-pc-windows-msvc` e le regressioni su macOS.

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|---------------|-------|------------------|-------|------|
| TC-F11-01 | Compilazione Windows | target msvc installato | `cargo check` e `clippy --all-targets --target x86_64-pc-windows-msvc` | nessun errore né warning | ✅ | con `CARGO_FEATURE_PURE=1` (manca `ml64.exe` per l'asm di blake3 da macOS) |
| TC-F11-02 | Capienza disco | Windows | avvio app | barra usato/libero di `C:` | 🔄 | non eseguibile su macOS |
| TC-F11-03 | Elenco unità | Windows con più unità | menu Volumi | `C:`, `D:`… con etichetta | 🔄 | idem |
| TC-F11-04 | Cartelle di sistema escluse | Windows | scansione di `C:\` | `$Recycle.Bin` e `System Volume Information` saltate | 🔄 | test `cfg(windows)` scritti, non eseguiti |
| TC-F11-05 | Protezioni | Windows | elimina `C:\Windows\...`, Home | rifiutato | 🔄 | test `cfg(windows)` scritti, non eseguiti |
| TC-F11-06 | Junction non attraversate | Windows | scansione di una Home | nessun ciclo `Application Data` | 🔄 | si affida a `FileType::is_dir` di std (junction = link) |
| TC-F11-07 | Hard link nei duplicati | Windows | due nomi dello stesso file | non formano un gruppo | 🔄 | `GetFileInformationByHandle` |
| TC-F11-08 | Junk Cleaner | Windows | "Junk Cleaner…" | Temp, cache npm/pip/cargo/gradle, artefatti | 🔄 | |
| TC-F11-09 | Badge Admin e riavvio UAC | Windows | "Riavvia come amministratore" | prompt UAC, app riaperta con badge Admin; annullando l'app resta aperta | 🔄 | |
| TC-F11-10 | Data locale | Windows | dialog Duplicati | ora locale | 🔄 | |

## Area: F12 — Export, cache e confronto (it-11)

Provati sull'app reale (build release in un `.app` temporaneo) con una cartella di prova di 3 sottocartelle (una con virgola e virgolette nel nome). Il pannello di salvataggio nativo non accetta digitazione in background: si salva nella cartella proposta (Documenti) e i file di prova sono stati poi rimossi.

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|---------------|-------|------------------|-------|------|
| TC-F12-01 | Esporta disabilitato senza scansione | app appena avviata, archivio vuoto | guarda "Esporta…" e "Confronta…" | non cliccabili | ✅ | |
| TC-F12-02 | Export CSV | scansione completata | "Esporta…" → "CSV…" → Salva | 7 righe + intestazione; virgole e virgolette nel nome in escape; date ISO UTC; stato "Esportati 7 elementi" | ✅ | |
| TC-F12-03 | Export JSON | come sopra | "Esporta…" → "JSON…" | JSON valido (`json.load`), 7 elementi, `creata` presente | ✅ | |
| TC-F12-04 | Export annullato | pannello di salvataggio aperto | Annulla | nessun file, nessun errore | ✅ | |
| TC-F12-05 | Salvataggio in cache | scansione completata | guarda `~/Library/Caches/MacDirViews/scans` | file `.scan` con intestazione e 7 nodi | ✅ | |
| TC-F12-06 | Riapertura da cache | cache salvata | chiudi e riapri l'app | scansione già caricata, stato "Da cache: scansione del … 7 elementi"; Duplicati disabilitato | ✅ | |
| TC-F12-07 | Eliminazione bloccata su dati da cache | dati da cache | `can_delete_selected` | falso | ✅ | solo test automatici |
| TC-F12-08 | Cache corrotta | riga danneggiata nel file più recente | riapri l'app | "Cache ignorata: file danneggiato (riga 2 non valida)", app vuota, nessun crash | ✅ | |
| TC-F12-09 | Cache di versione diversa | `MDVSCAN 9` | riapri l'app | "Cache ignorata: formato versione 9 non supportato" | ✅ | solo test automatici |
| TC-F12-10 | Confronto con una sola scansione | un solo file in archivio | "Confronta…" | messaggio "Servono almeno due scansioni…", pulsante Confronta disabilitato | ✅ | |
| TC-F12-11 | Confronto di due scansioni | dopo aver tolto una cartella, ingrandita una, aggiunta una, ridotta una | "Confronta…" (Prima: archivio, Dopo: corrente) → Confronta | totale 4,3 → 5,5 MB (+1,2 MB); cresciuta +1,9 MB, rimossa −980 KB, nuova +684 KB, diminuita −392 KB | ✅ | |
| TC-F12-12 | Filtro per tipo | risultato mostrato | clic su "Rimosse (1)" | solo la riga rimossa | ✅ | |
| TC-F12-13 | Esporta differenze | risultato mostrato | "Esporta differenze (CSV)…" | 4 righe con prima, dopo e delta in byte | ✅ | |
| TC-F12-14 | Disco pieno nel salvataggio cache | archivio su volume pieno (symlink) | scansione | "Scansione non salvata in cache: … No space left on device", app viva, dati intatti | ✅ | |
| TC-F12-15 | Disco pieno nell'export | percorso di destinazione su volume pieno | export | errore comunicato, nessun file a metà | 🔄 | pannello di salvataggio non pilotabile; percorso d'errore coperto da test (destinazione inesistente) e dal TC-F12-14 |
| TC-F12-16 | Potatura a 5 scansioni | più di 5 salvataggi della stessa radice | salva 7 volte | restano le 5 più recenti | ✅ | solo test automatici |
| TC-F12-17 | Elenco oltre 500 righe | confronto con più di 500 differenze | apri il risultato | prime 500 per |delta| con avviso e totale | 🔄 | logica semplice, non provata su dati reali |

## Area: F13 — Supporto Linux (it-12)

Nessuna macchina né display Linux: compilazione, clippy e test girano in un container (`rust:1`, Linux aarch64, utente root). La GUI su Linux non è provata. Le regressioni macOS sono state provate sull'app reale.

| ID | Descrizione | Precondizioni | Passi | Risultato atteso | Esito | Note |
|----|-------------|---------------|-------|------------------|-------|------|
| TC-F13-01 | Compilazione e clippy Linux | target `x86_64-unknown-linux-gnu` | `cargo check`/`clippy --all-targets` | nessun errore né warning | ✅ | anche in container nativo Linux |
| TC-F13-02 | Test unitari e di integrazione su Linux | container Linux | `cargo test` | tutti ok (109 unitari + integrazione) | ✅ | un test dipendente da `USER` corretto |
| TC-F13-03 | Alberi di sistema protetti | Linux | `/etc`, `/var/lib`, `/boot`, `/lib64`, `/opt`, `/root`, `/home`, `/home/altro` | eliminazione vietata | ✅ | solo test automatici |
| TC-F13-04 | Percorsi dell'utente eliminabili | Linux | `/home/<utente>/x`, `/usr/local/x`, `/var/tmp/x`, `/mnt/dati/x` | consentita | ✅ | solo test automatici |
| TC-F13-05 | Cartelle saltate nella scansione di `/` | Linux | `/proc`, `/sys`, `/dev`, `/run`, `/media`, `/mnt`, `/snap` | non attraversate, la radice scelta sì | ✅ | solo test automatici |
| TC-F13-06 | Cartelle di montaggio | Linux | utente `mario` | `/media/mario`, `/run/media/mario`, `/mnt` | ✅ | solo test automatici |
| TC-F13-07 | Junk Cleaner con `~/.cache` | Home di prova | scansione junk | `.cache/*` cache utente, `pip`/`yarn` pacchetti, nessun doppio conteggio, `snap` ignorato | ✅ | solo test automatici (container Linux) |
| TC-F13-08 | Elenco dischi montati reali | desktop Linux con chiavetta | menu Volumi | Sistema + chiavetta | 🔄 | nessun desktop Linux |
| TC-F13-09 | Apri nel file manager | desktop Linux | menu contestuale | cartella aperta con `xdg-open`; errore in italiano se manca | 🔄 | nessun desktop Linux |
| TC-F13-10 | Cestino freedesktop | desktop Linux | Sposta nel Cestino | elemento in `~/.local/share/Trash` | 🔄 | nessun desktop Linux |
| TC-F13-11 | Avvio e scansione della GUI (X11/Wayland) | desktop Linux | avvia, scansiona | treemap come su macOS | 🔄 | nessun desktop Linux |
| TC-F13-12 | macOS: "Apri nel Finder" invariato, nessun processo zombie | app macOS reale | clic destro → Apri nel Finder | finestra Finder sulla cartella, nessun errore, nessuno zombie | ✅ | |
| TC-F13-13 | macOS: Volumi e Junk Cleaner invariati | app macOS reale | menu Volumi, Junk Cleaner | Macintosh HD, Recovery, Samsung T7; elenco con cache (incluso `~/.cache`) | ✅ | nulla eliminato |

---

## Area: F14 — CI, bundle e README (it-13)

| ID | Caso | Precondizioni | Passi | Atteso | Esito | Note |
|----|------|---------------|-------|--------|-------|------|
| TC-F14-01 | CI su tre sistemi | branch pushato su GitHub | build, clippy `-D warnings`, test su macOS, Windows, Ubuntu | tre job verdi | ✅ | esito riferito dall'utente (repo privato); due correzioni a test dipendenti dal sistema prima del verde |
| TC-F14-02 | Bundle macOS | `cargo-bundle` | `cargo bundle --release` | `MacDirViews.app` con icona e `.dmg` valido | ✅ | `hdiutil verify` ok; Info.plist con `dev.confa.macdirviews` |
| TC-F14-03 | Avvio e scansione dal bundle | `.app` del bundle | percorso vuoto, poi cartella di prova | errore in italiano, poi treemap (65 file, 44,3 MB) | ✅ | |
| TC-F14-04 | Icona arrotondata | bundle | resa dell'icona del Finder; Dock con l'app in esecuzione | bordi arrotondati | 🔄 | resa Finder ✅; Dock dal vivo non visto (screenshot a schermo intero lo nasconde); causa trovata: icona runtime quadrata, rimossa su macOS |
| TC-F14-05 | Release su tag | tag `v*` | push di un tag | `.dmg`, `.zip`, `.tar.gz` nella Release | 🔄 | non eseguito: un tag pubblica una release |
| TC-F14-06 | README veritiero | README | confronto di ogni affermazione con spec e codice | nessuna funzione promessa e non implementata | ✅ | due affermazioni non verificate rimosse |

---

## Area: F15 — Stop della scansione (it-14)

| ID | Caso | Componente | Passi | Risultato atteso | Esito | Note |
|----|------|-----------|-------|------------------|-------|------|
| TC-F15-01 | Stop dentro cartella enorme | Scanner | 30 mila file in una cartella, stop dopo 100 file | scansione interrotta, `cancelled`, meno di 30 mila file | ✅ | test automatico; fallisce senza la correzione |
| TC-F15-02 | Ferma durante la scansione di / | Top bar | Scansiona tutto, Ferma dopo ~2 s | stato pronto subito: «Scansione interrotta (risultato parziale)» | ✅ | app reale, 173 mila file in 2,6 s |
| TC-F15-03 | Ferma su volume esterno T7 | Top bar | scansione del T7, Ferma | stop immediato | 🔄 | la scansione del T7 finisce in 5 s (cache calda): impossibile premere Ferma a metà; blocco originale non riproducibile |

## Test di regressione

<!-- Questo elenco cresce ad ogni iterazione.
     Dopo ogni iterazione, eseguire tutti i test di regressione per verificare
     che le funzionalità precedenti non siano state rotte.
     Aggiungere una riga per ogni funzionalità completata nelle iterazioni passate. -->

| ID | Funzionalità verificata | Introdotta in | Esito ultimo controllo | Data | Note |
|----|------------------------|--------------|----------------------|------|------|
| TC-REG-01 | `cargo test` passa per intero e il totale di una cartella reale coincide con `du -sk` | it-01 | ✅ | 08/11/2026 | |

---

## Storico degli esiti per iterazione

<!-- Tracciare quale iterazione ha eseguito quali test, con l'esito complessivo.
     Questo permette di vedere a colpo d'occhio quando un test ha iniziato a fallire. -->

| Iterazione | Test eseguiti | Superati | Falliti | Saltati | Note |
|-----------|--------------|---------|---------|---------|------|
| it-01 | 6 (F1) + REG-01 | 7 | 0 | 0 | verificati anche percorso inesistente, file al posto di cartella e /System |
| it-05 | 11 (F5/F6) + REG | 11 | 0 | 3 | 🔄: filtri durante scansione, cartelle saltate, doppio click nell'albero; TC-F4-09 ora ✅ |
| it-06 | 8 (F7) | 5 | 0 | 3 | 🔄: badge Admin (serve root), errore capienza nella UI, ricalcolo dopo eliminazione |
| it-07 | 7 (F8) + REG | 4 | 0 | 3 | 🔄: cartella in vista eliminata, fallback a polling, eliminazione dell'app con watcher attivo |
| it-08 | 10 (F9) + REG | 8 | 0 | 2 | 🔄: ferma ricerca, voce non spostabile; regressione su Recovery ✅ |
| it-09 | 12 (F10) + REG | 10 | 0 | 2 | 🔄: ferma ricerca, file non leggibile; regressione: scansione, treemap e sync live ✅ |
| it-10 | 10 (F11) + REG | 1 | 0 | 9 | 🔄: tutto il comportamento Windows (nessuna macchina); regressione macOS: avvio, capienza disco, Volumi, scansione, duplicati (nascosti esclusi) ✅ |
| it-11 | 17 (F12) + REG | 15 | 0 | 2 | 🔄: export su volume pieno, elenco oltre 500 righe; regressione: avvio, scansione, treemap, filtri e barra disco ✅; non rieseguiti Junk Cleaner, eliminazione, duplicati e sync live (codice non toccato) |
| it-12 | 13 (F13) + REG | 9 | 0 | 4 | 🔄: dischi montati reali, `xdg-open`, Cestino freedesktop, GUI su Linux (nessun desktop); test Linux in container; regressione macOS: avvio, scansione, treemap, Volumi, Junk Cleaner, Apri nel Finder ✅ |
| it-13 | 6 (F14) + REG | 4 | 0 | 2 | 🔄: icona nel Dock dal vivo, release su tag; CI verde su macOS/Windows/Ubuntu; regressione: avvio, scansione, treemap, filtri dal bundle ✅ |
| it-14 | 3 (F15) + REG | 2 | 0 | 1 | 🔄: Ferma sul T7 (scansione troppo rapida); regressione: avvio, Volumi, scansione T7 e di /, treemap ✅ |
