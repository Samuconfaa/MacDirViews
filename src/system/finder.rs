use std::path::Path;
use std::process::Command;

/// Sposta `path` nel Cestino di sistema (recuperabile dal Finder).
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // NSFileManager evita il permesso di automazione del Finder richiesto da osascript.
        let mut context = trash::TrashContext::default();
        context.set_delete_method(DeleteMethod::NsFileManager);
        context.delete(path).map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        trash::delete(path).map_err(|error| error.to_string())
    }
}

/// Mostra `path` nel file manager del sistema, con l'elemento selezionato dove possibile.
pub fn reveal_in_file_manager(path: &Path) -> Result<(), String> {
    let mut command;
    #[cfg(target_os = "macos")]
    {
        command = Command::new("open");
        command.arg("-R").arg(path);
    }
    #[cfg(windows)]
    {
        command = Command::new("explorer");
        command.arg(format!("/select,{}", path.display()));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        command = Command::new("xdg-open");
        command.arg(path.parent().unwrap_or(path));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    // Il figlio va atteso, altrimenti resta zombie finché l'app è aperta.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
