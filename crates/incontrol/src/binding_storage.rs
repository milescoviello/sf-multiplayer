use std::error::Error;
use std::fmt;

use crate::InputControlType;

const MARK: [u8; 4] = *b"BIND";
const CURRENT_DATA_FORMAT_VERSION: u16 = 2;
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BindingsUnreadable;

impl fmt::Display for BindingsUnreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the saved bindings cannot be read")
    }
}

impl Error for BindingsUnreadable {}

pub(crate) struct BindingWriter(Vec<u8>);

impl BindingWriter {
    pub fn new(action_count: usize) -> Self {
        let mut writer = Self(MARK.to_vec());
        writer.0.extend(CURRENT_DATA_FORMAT_VERSION.to_le_bytes());
        writer.write_number(action_count as i32);
        writer
    }

    pub fn write_number(&mut self, number: i32) {
        self.0.extend(number.to_le_bytes());
    }

    pub fn write_long(&mut self, number: u64) {
        self.0.extend(number.to_le_bytes());
    }

    pub fn write_text(&mut self, text: &str) {
        let mut length = text.len();
        while length >= 0x80 {
            self.0.push(length as u8 | 0x80);
            length >>= 7;
        }
        self.0.push(length as u8);
        self.0.extend(text.as_bytes());
    }

    pub fn into_base64(self) -> String {
        let group = |bytes: &[u8]| {
            let whole = bytes.iter().fold(0, |whole, byte| whole << 8 | usize::from(*byte)) << (8 * (3 - bytes.len()));
            let digit = move |place: usize| {
                let digit = char::from(DIGITS[whole >> (18 - 6 * place) & 63]);
                if place <= bytes.len() { digit } else { '=' }
            };
            (0..4).map(digit).collect::<String>()
        };
        self.0.chunks(3).map(group).collect()
    }
}

pub(crate) struct BindingReader {
    bytes: std::vec::IntoIter<u8>,
    pub data_format_version: u16,
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.bytes().filter(|byte| !byte.is_ascii_whitespace()).collect();
    if !digits.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes = Vec::with_capacity(digits.len() / 4 * 3);
    for group in digits.chunks(4) {
        let filled = group.iter().position(|digit| *digit == b'=').unwrap_or(4);
        let mut whole = 0;
        for digit in &group[..filled] {
            whole = whole << 6 | DIGITS.iter().position(|own| own == digit)?;
        }
        whole <<= 6 * (4 - filled);
        bytes.extend(&whole.to_be_bytes()[size_of::<usize>() - 3..][..filled.checked_sub(1)?]);
    }
    Some(bytes)
}

impl BindingReader {
    pub fn new(data: &str) -> Result<Self, BindingsUnreadable> {
        let bytes = from_base64(data).ok_or(BindingsUnreadable)?.into_iter();
        let mut reader = Self { bytes, data_format_version: 0 };
        let mark: [u8; 4] = reader.read()?;
        reader.data_format_version = u16::from_le_bytes(reader.read()?);
        if mark == MARK && (1..=CURRENT_DATA_FORMAT_VERSION).contains(&reader.data_format_version) {
            Ok(reader)
        } else {
            Err(BindingsUnreadable)
        }
    }

    fn read<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], BindingsUnreadable> {
        let bytes: Vec<u8> = self.bytes.by_ref().take(COUNT).collect();
        bytes.try_into().map_err(|_| BindingsUnreadable)
    }

    pub fn read_number(&mut self) -> Result<i32, BindingsUnreadable> {
        self.read().map(i32::from_le_bytes)
    }

    pub fn read_long(&mut self) -> Result<u64, BindingsUnreadable> {
        self.read().map(u64::from_le_bytes)
    }

    pub fn read_one_of<T: Copy>(&mut self, all: &[T]) -> Result<T, BindingsUnreadable> {
        let index = usize::try_from(self.read_number()?).map_err(|_| BindingsUnreadable)?;
        all.get(index).copied().ok_or(BindingsUnreadable)
    }

    pub fn read_control(&mut self) -> Result<InputControlType, BindingsUnreadable> {
        let number = self.read_number()?;
        InputControlType::ALL.iter().copied().find(|own| *own as i32 == number).ok_or(BindingsUnreadable)
    }

    pub fn read_text(&mut self) -> Result<String, BindingsUnreadable> {
        let mut length = 0;
        for shift in (0..35).step_by(7) {
            let [byte] = self.read()?;
            length |= usize::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                break;
            }
        }
        let bytes: Vec<u8> = self.bytes.by_ref().take(length).collect();
        String::from_utf8(bytes).ok().filter(|text| text.len() == length).ok_or(BindingsUnreadable)
    }
}
