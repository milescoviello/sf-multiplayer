const LONGEST: usize = 6;
const SMALLEST_OF_LENGTH: [u32; LONGEST + 1] = [0, 0, 0x80, 0x800, 0x1_0000, 0x1_0000, 0x1_0000];

/// The runtime of the game writes one replacement for each byte of a broken letter, Rust one for all of them.
pub fn get_string(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((first, after)) = rest.split_first() {
        let (length, own_bits) = match first {
            0x00..=0x7f => (1, 0x7f),
            0xc0..=0xdf => (2, 0x1f),
            0xe0..=0xef => (3, 0x0f),
            0xf0..=0xf7 => (4, 0x07),
            0xf8..=0xfb => (5, 0x03),
            0xfc..=0xfd => (LONGEST, 0x03),
            _ => (0, 0),
        };
        let more = after.iter().take(length.max(1) - 1).take_while(|byte| *byte & 0xc0 == 0x80);
        let count = 1 + more.clone().count();
        let value = more.fold(u32::from(first & own_bits), |value, byte| value << 6 | u32::from(byte & 0x3f));
        let letter = char::from_u32(value).filter(|_| count == length && value >= SMALLEST_OF_LENGTH[length]);
        match letter {
            Some(letter) => text.push(letter),
            None => text.extend(std::iter::repeat_n(char::REPLACEMENT_CHARACTER, count)),
        }
        rest = &rest[count..];
    }
    text
}
