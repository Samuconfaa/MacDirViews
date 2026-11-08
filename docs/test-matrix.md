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

## Casi limite (cross-feature)

<!-- Scenari che coinvolgono più funzionalità o che testano i confini del sistema.
     Questi test vanno eseguiti dopo ogni iterazione, non solo quella di riferimento. -->

| ID | Descrizione | Area coinvolta | Passi | Risultato atteso | Esito | Note |
|----|-------------|---------------|-------|-----------------|-------|------|
| TC-CL-01 | Input vuoto o con soli spazi | [F1, F2] | [passi] | [messaggio di errore / blocco] | 🔄 | |
| TC-CL-02 | Nessuna connessione di rete | [F1, F3] | [disabilitare rete, eseguire azione] | [errore visibile, nessun crash] | 🔄 | |
| TC-CL-03 | Risposta API con errore (5xx) | [F1] | [simulare errore, eseguire azione] | [messaggio errore, pulsante riprova] | 🔄 | |
| TC-CL-04 | Risposta API con lista vuota | [F1, F2] | [ricerca senza risultati] | [stato empty visibile] | 🔄 | |
| TC-CL-05 | Stessa azione eseguita più volte rapidamente | [F1] | [tap ripetuto su azione] | [nessun comportamento duplicato] | 🔄 | |
| TC-CL-06 | Ritorno in foreground dopo lunga inattività | [tutti] | [mettere in background, attendere, riaprire] | [stato coerente, nessun crash] | 🔄 | |

---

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
