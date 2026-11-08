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
}
