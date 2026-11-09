//! Utilità comuni alle chiamate Win32 (solo Windows).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Stringa UTF-16 terminata da NUL, come richiedono le API `...W`.
pub fn to_wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_stringa_larga_termina_con_nul() {
        assert_eq!(to_wide(OsStr::new("C:")), vec![b'C' as u16, b':' as u16, 0]);
    }
}
