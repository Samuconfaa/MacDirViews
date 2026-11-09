pub const APP_NAME: &str = "MacDirViews";
/// Numero massimo di blocchi disegnati nella treemap di una cartella.
pub const MAX_BLOCKS: usize = 50;
/// Numero di file più grandi mantenuti durante la scansione.
pub const MAX_TOP_FILES: usize = 20;
/// Cartelle mostrate nella classifica del pannello laterale.
pub const TOP_DIRS: usize = 10;
/// File mostrati nelle classifiche (più grandi, inutilizzati) del pannello laterale.
pub const TOP_FILES: usize = 20;
/// Righe massime della vista Albero, per non rallentare il disegno su cartelle enormi.
pub const MAX_TREE_ROWS: usize = 20_000;
