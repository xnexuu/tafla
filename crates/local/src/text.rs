#[cfg(windows)]
use windows::Win32::Globalization::{GetACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};

const BOM: &[u8] = b"\xEF\xBB\xBF";
#[cfg(windows)]
const UTF_8: u32 = 65001;

pub fn unicode(bytes: &[u8]) -> Option<String> {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => Some(utf16(rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => Some(utf16(rest, u16::from_be_bytes)),
        _ => std::str::from_utf8(bytes.strip_prefix(BOM).unwrap_or(bytes))
            .ok()
            .map(str::to_owned),
    }
}

#[cfg(windows)]
pub fn system(bytes: &[u8]) -> Option<String> {
    match unsafe { GetACP() } {
        UTF_8 => None,
        page => paged(bytes, page),
    }
}

#[cfg(not(windows))]
pub fn system(_bytes: &[u8]) -> Option<String> {
    None
}

pub fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| unit([pair[0], pair[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(windows)]
fn paged(bytes: &[u8], page: u32) -> Option<String> {
    let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS::default();
    let length = unsafe { MultiByteToWideChar(page, flags, bytes, None) };
    let mut wide = vec![0_u16; usize::try_from(length).ok()?];
    let written = unsafe { MultiByteToWideChar(page, flags, bytes, Some(wide.as_mut_slice())) };
    (written > 0).then(|| String::from_utf16_lossy(&wide))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_tells_how_the_text_is_written() {
        assert_eq!(unicode(b"\xEF\xBB\xBF\xC5\xBB").as_deref(), Some("\u{17b}"));
        assert_eq!(unicode(b"\xFF\xFE\x7B\x01").as_deref(), Some("\u{17b}"));
        assert_eq!(unicode(b"\xFE\xFF\x01\x7B").as_deref(), Some("\u{17b}"));
        assert_eq!(unicode(b"\xAF\xF3\xB3w"), None);
    }

    #[cfg(windows)]
    #[test]
    fn polish_letters_read_in_their_own_code_page() {
        assert_eq!(
            paged(b"\xAF\xF3\xB3w i \x9Climak.mp3", 1250).as_deref(),
            Some("\u{17b}\u{f3}\u{142}w i \u{15b}limak.mp3")
        );
    }
}
