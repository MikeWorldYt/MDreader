//! Messages between the program and its drawing processes: a tag, a length and UTF-8 text.

use std::io::{self, Read, Write};

/// For one drawing. Also keeps a process that went wrong from filling the memory of this one.
pub const MAX_LENGTH: usize = 2 * 1024 * 1024;

pub fn write(output: &mut impl Write, tag: u8, text: &str) -> io::Result<()> {
    let length = u32::try_from(text.len()).map_err(io::Error::other)?;
    output.write_all(&[tag])?;
    output.write_all(&length.to_le_bytes())?;
    output.write_all(text.as_bytes())?;
    output.flush()
}

pub fn read(input: &mut impl Read) -> io::Result<(u8, String)> {
    let mut tag = [0];
    input.read_exact(&mut tag)?;
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_LENGTH {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut text = vec![0; length];
    input.read_exact(&mut text)?;
    let text = String::from_utf8(text).map_err(io::Error::other)?;
    Ok((tag[0], text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_round_trip() {
        let mut bytes = Vec::new();
        for text in ["", "a\0ñ\n🚀"] {
            write(&mut bytes, 7, text).expect("memory never fails");
        }
        let mut input = bytes.as_slice();
        assert_eq!(read(&mut input).ok(), Some((7, String::new())));
        assert_eq!(read(&mut input).ok(), Some((7, "a\0ñ\n🚀".to_owned())));
        assert!(read(&mut input).is_err());
    }

    #[test]
    fn broken_messages_are_refused() {
        for bytes in [
            b"\x01\xff\xff\xff\xff".as_slice(),
            b"\x01\x05\x00\x00\x00abc",
            b"\x01\x01\x00\x00\x00\xff",
            b"\x01\x01",
        ] {
            assert!(read(&mut { bytes }).is_err());
        }
    }
}
