const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// Formatta una dimensione in byte con unità binarie e virgola decimale (es. "1,5 GB").
pub fn fmt_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1}").replace('.', ",") + " " + UNITS[unit]
}

/// Data e ora locali ("2026-11-09 14:05") di un istante in secondi dall'epoca Unix; "—" se 0.
pub fn fmt_date(secs: u64) -> String {
    if secs == 0 {
        return "—".to_string();
    }
    let (year, month, day, hour, minute) = broken_down(secs);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

/// Data e ora UTC in ISO 8601 ("2026-11-09T16:05:00Z"), adatta ai file esportati.
pub fn fmt_iso_utc(secs: u64) -> String {
    let (year, month, day, hour, minute) = utc_broken_down(secs);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{:02}Z", secs % 60)
}

#[cfg(unix)]
fn broken_down(secs: u64) -> (i64, u32, u32, u32, u32) {
    let time = secs as libc::time_t;
    // SAFETY: `tm` è un'area di memoria valida e `localtime_r` è rientrante; `time` è letto per valore.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return utc_broken_down(secs);
        }
        tm
    };
    (i64::from(tm.tm_year) + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32)
}

#[cfg(windows)]
fn broken_down(secs: u64) -> (i64, u32, u32, u32, u32) {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

    // Da secondi Unix a intervalli di 100 ns dal 1601.
    let ticks = (secs + 11_644_473_600) * 10_000_000;
    let file_time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    // SAFETY: strutture locali valide per la chiamata; un fuso nullo indica quello corrente.
    unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut local: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToSystemTime(&file_time, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
        {
            return utc_broken_down(secs);
        }
        (i64::from(local.wYear), u32::from(local.wMonth), u32::from(local.wDay), u32::from(local.wHour), u32::from(local.wMinute))
    }
}

#[cfg(not(any(unix, windows)))]
fn broken_down(secs: u64) -> (i64, u32, u32, u32, u32) {
    utc_broken_down(secs)
}

/// Data UTC da giorni dall'epoca (algoritmo di Howard Hinnant, "civil from days").
fn utc_broken_down(secs: u64) -> (i64, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let rem = secs % 86_400;
    (year, month, day, (rem / 3600) as u32, (rem % 3600 / 60) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatta_le_unita() {
        assert_eq!(fmt_size(0), "0 B");
        assert_eq!(fmt_size(1023), "1023 B");
        assert_eq!(fmt_size(1024), "1,0 KB");
        assert_eq!(fmt_size(1536 * 1024 * 1024), "1,5 GB");
    }

    #[test]
    fn non_supera_il_terabyte_come_unita() {
        assert_eq!(fmt_size(2048 * 1024 * 1024 * 1024), "2,0 TB");
        assert_eq!(fmt_size(u64::MAX).split(' ').next_back(), Some("TB"));
    }

    #[test]
    fn data_utc_dall_epoca() {
        assert_eq!(utc_broken_down(0), (1970, 1, 1, 0, 0));
        assert_eq!(utc_broken_down(1_794_240_300), (2026, 11, 9, 16, 5));
        assert_eq!(fmt_date(0), "—");
        assert_eq!(fmt_iso_utc(1_794_240_345), "2026-11-09T16:05:45Z");
    }
}
