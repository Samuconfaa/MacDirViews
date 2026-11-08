use std::fs;
use std::io;
use std::path::Path;

use crate::strings;
use crate::system::{finder, protection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteMode {
    Trash,
    Permanent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    Deleted,
    /// L'elemento non esisteva più: l'obiettivo (che non ci sia) è comunque raggiunto.
    AlreadyGone,
}

/// Elimina `path`. Rivaluta la protezione qui, nel thread che esegue, oltre che nella UI.
/// Non segue i symlink: un link si elimina come link, mai il suo bersaglio.
pub fn delete_path(path: &Path, mode: DeleteMode) -> Result<DeleteOutcome, String> {
    if protection::is_deletion_forbidden(path) {
        return Err(strings::ERR_PROTECTED.to_string());
    }
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(DeleteOutcome::AlreadyGone),
        Err(error) => return Err(strings::err_delete_failed(&path.display().to_string(), &error.to_string())),
    };
    let result = match mode {
        DeleteMode::Trash => finder::move_to_trash(path).map_err(|e| strings::err_trash_failed(&e)),
        DeleteMode::Permanent => {
            let removal = if metadata.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
            removal.map_err(|e| strings::err_delete_failed(&path.display().to_string(), &e.to_string()))
        }
    };
    result.map(|()| DeleteOutcome::Deleted)
}
