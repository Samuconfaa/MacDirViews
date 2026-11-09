#[cfg(target_os = "macos")]
use std::process::Command;

/// Vero se il processo gira con privilegi di amministratore (root).
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: `geteuid` non ha precondizioni e non può fallire.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Apre il pannello "Accesso completo al disco" delle Impostazioni di Sistema (solo macOS).
pub fn open_full_disk_access_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("disponibile solo su macOS".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_root_concorda_con_l_utente_corrente() {
        let expected = std::env::var("USER").map(|user| user == "root").unwrap_or(false);
        assert_eq!(is_root(), expected);
    }
}
