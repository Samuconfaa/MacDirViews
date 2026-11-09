# MacDirViews

Visualizzatore di spazio disco in stile WinDirStat / DaisyDisk, con Junk Cleaner e Duplicate Finder.
App desktop nativa scritta in Rust (eframe/egui), interamente in italiano. macOS è il sistema
primario; Windows e Linux sono supportati ma meno provati (vedi [Limitazioni](#limitazioni)).

Software per uso personale dell'autore, rilasciato con licenza CC BY-NC 4.0.

## Funzioni

- **Scansione** di una cartella o di un volume, parallela e annullabile; percorso da campo di testo,
  «Sfoglia», trascinamento o «Scansiona tutto». Mostra totale occupato, file al secondo, durata e
  l'elenco delle cartelle illeggibili. Gli hard link sono contati una sola volta.
- **Treemap** interattiva (fino a 50 blocchi più «altri»), vista **Albero** e vista **Split**;
  navigazione con doppio click, Indietro/Avanti/Su e breadcrumb.
- **Filtri e classifiche**: ricerca per testo, soglia minima, filtro per età, Top 10 cartelle,
  Top 20 file, file inutilizzati.
- **Eliminazione sicura** nel Cestino (o definitiva, dopo conferma); l'albero si aggiorna senza
  riscansionare. Le cartelle di sistema, la Home e i loro antenati non sono eliminabili.
- **Barra disco e volumi**: capienza usata/libera, scelta del volume, stato amministratore.
- **Sincronizzazione live**: le modifiche esterne al filesystem aggiornano l'albero in modo
  incrementale.
- **Junk Cleaner**: cache e log con dimensione e totale recuperabile, spostati nel Cestino.
- **Duplicate Finder**: gruppi di file identici verificati con hash del contenuto; almeno una copia
  per gruppo resta sempre non selezionata.
- **Esportazione** del contenuto della scansione in CSV o JSON.
- **Cache dell'ultima scansione**, ricaricata all'avvio, e **confronto** tra due scansioni
  (cartelle cresciute, diminuite, nuove, rimosse).

## Installazione

Gli installer sono nella pagina [Releases](https://github.com/Samuconfaa/MacDirViews/releases) del
repository, quando è stata pubblicata una versione.

### macOS

1. Scarica `MacDirViews-<versione>-macos.dmg`, aprilo e trascina `MacDirViews` in Applicazioni.
2. L'app non è firmata né notarizzata: al primo avvio Gatekeeper la blocca. Rimuovi l'attributo di
   quarantena e riaprila:

   ```bash
   xattr -cr /Applications/MacDirViews.app
   ```

3. **Accesso completo al disco** (consigliato): senza, macOS impedisce la lettura di cartelle
   protette (Library, Mail…), che compaiono come «saltate». Concedilo in *Impostazioni di Sistema →
   Privacy e sicurezza → Accesso completo al disco*; l'app ne mostra la guida.

### Windows

Scarica `MacDirViews-<versione>-windows.zip`, estrai `macdirviews.exe` ed eseguilo. Windows
SmartScreen può avvisare perché l'eseguibile non è firmato.

### Linux

Scarica `MacDirViews-<versione>-linux.tar.gz`, estrai `macdirviews` ed eseguilo da una sessione
desktop X11 o Wayland. Per spostare nel Cestino serve un desktop che implementi il Cestino
freedesktop; «Apri nel file manager» usa `xdg-open`.

## Build da sorgente

Serve la [toolchain Rust](https://rustup.rs) stabile.

```bash
git clone git@github.com:Samuconfaa/MacDirViews.git
cd MacDirViews
cargo run --release
```

Su Linux possono servire le librerie di sistema di X11/Wayland per l'esecuzione della GUI.

Per creare il bundle macOS (`.app` e `.dmg`, con icona) serve `cargo-bundle`:

```bash
cargo install cargo-bundle
cargo bundle --release
```

Il risultato è in `target/release/bundle/` (`osx/MacDirViews.app`, `dmg/MacDirViews.dmg`).

Controlli di qualità:

```bash
cargo clippy --all-targets -- -D warnings
cargo test
```

## Limitazioni

- I cloni APFS (copy-on-write) non sono rilevabili con `stat`: non vengono segnalati come duplicati
  né contati una sola volta.
- Il comportamento su Windows e Linux è verificato da test automatici e dalla CI, ma l'interfaccia
  grafica è stata provata a mano solo su macOS.
- Su Linux «Apri nel file manager» apre la cartella senza selezionare l'elemento.
- L'app non è firmata: vedi la nota Gatekeeper sopra.

## Documentazione

Specifica, architettura, piano delle iterazioni e matrice dei test sono in [`docs/`](docs/).

## Licenza

[CC BY-NC 4.0](LICENSE): uso non commerciale, con attribuzione.
