#[cfg(target_os = "macos")]
use std::process::Command;

/// Vero se il processo gira con privilegi di amministratore (root).
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: `geteuid` non ha precondizioni e non può fallire.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(windows)]
    {
        is_elevated()
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

/// Vero se il token del processo è elevato (UAC). Se non si può interrogare: falso.
#[cfg(windows)]
fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    // SAFETY: `token` e `elevation` vivono per tutta la chiamata, la dimensione passata è quella reale
    // della struttura e l'handle aperto è sempre chiuso prima di uscire.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Rilancia l'eseguibile con privilegi di amministratore (richiesta UAC). Ritorna `Ok` solo se il
/// sistema ha avviato il nuovo processo: l'istanza corrente va poi chiusa dal chiamante.
#[cfg(windows)]
pub fn restart_as_admin() -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let verb = crate::system::winutil::to_wide(std::ffi::OsStr::new("runas"));
    let file = crate::system::winutil::to_wide(exe.as_os_str());
    // SAFETY: tutte le stringhe sono terminate da NUL e vive per la chiamata; i puntatori nulli sono ammessi.
    let result = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    // Per documentazione, un valore > 32 indica successo; altrimenti è un codice d'errore.
    if (result as isize) > 32 {
        Ok(())
    } else {
        Err(crate::strings::err_restart_admin(result as isize))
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

// Solo unix: su Windows non c'è un oracolo indipendente (il runner CI è già amministratore).
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn is_root_concorda_con_l_utente_corrente() {
        // `USER` non è definita in tutti gli ambienti (es. container): si chiede l'uid a `id`.
        let output = std::process::Command::new("id").arg("-u").output().expect("comando id");
        let expected = String::from_utf8_lossy(&output.stdout).trim() == "0";
        assert_eq!(is_root(), expected);
    }
}
