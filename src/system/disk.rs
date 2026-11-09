use std::path::Path;

/// Capienza di un volume, in byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskUsage {
    pub total: u64,
    pub free: u64,
}

impl DiskUsage {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }

    /// Quota usata, tra 0 e 1 (0 se il totale è sconosciuto).
    pub fn used_fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.used() as f64 / self.total as f64) as f32
        }
    }
}

/// Capienza del volume che contiene `path` (`statvfs`). L'errore è già in italiano.
#[cfg(unix)]
pub fn disk_usage(path: &Path) -> Result<DiskUsage, String> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| crate::strings::err_disk_unreadable(&path.display().to_string()))?;
    // SAFETY: `statvfs` scrive solo nella struttura passata, che vive per tutta la chiamata.
    let stats = unsafe {
        let mut stats: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stats) != 0 {
            return Err(crate::strings::err_disk_unreadable(&path.display().to_string()));
        }
        stats
    };
    let block = stats.f_frsize as u64;
    Ok(DiskUsage { total: stats.f_blocks as u64 * block, free: stats.f_bavail as u64 * block })
}

#[cfg(windows)]
pub fn disk_usage(path: &Path) -> Result<DiskUsage, String> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide = crate::system::winutil::to_wide(path.as_os_str());
    let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
    // SAFETY: `wide` è terminata da NUL e i tre puntatori riferiscono variabili vive per tutta la chiamata.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free) };
    if ok == 0 {
        return Err(crate::strings::err_disk_unreadable(&path.display().to_string()));
    }
    Ok(DiskUsage { total, free })
}

#[cfg(not(any(unix, windows)))]
pub fn disk_usage(path: &Path) -> Result<DiskUsage, String> {
    Err(crate::strings::err_disk_unreadable(&path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usato_e_frazione_derivano_da_totale_e_libero() {
        let usage = DiskUsage { total: 1000, free: 250 };
        assert_eq!(usage.used(), 750);
        assert!((usage.used_fraction() - 0.75).abs() < 1e-6);
    }

    #[test]
    fn totale_zero_non_divide() {
        assert_eq!(DiskUsage { total: 0, free: 0 }.used_fraction(), 0.0);
        assert_eq!(DiskUsage { total: 10, free: 20 }.used(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn la_cartella_temporanea_ha_una_capienza_coerente() {
        let usage = disk_usage(&std::env::temp_dir()).expect("statvfs sulla cartella temporanea");
        assert!(usage.total > 0);
        assert!(usage.free <= usage.total);
    }

    #[cfg(windows)]
    #[test]
    fn la_cartella_temporanea_ha_una_capienza_coerente_windows() {
        let usage = disk_usage(&std::env::temp_dir()).expect("capienza della cartella temporanea");
        assert!(usage.total > 0 && usage.free <= usage.total);
    }

    #[cfg(unix)]
    #[test]
    fn un_percorso_inesistente_da_errore() {
        let error = disk_usage(Path::new("/percorso/che/non/esiste/mai")).unwrap_err();
        assert!(error.contains("/percorso/che/non/esiste/mai"));
    }
}
