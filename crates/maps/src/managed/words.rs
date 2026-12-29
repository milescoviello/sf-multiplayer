use super::metadata::{METHOD_DEF, TYPE_DEF, Tables, address_to_offset, compressed, metadata, stream};
use crate::unity::{Reader, Result, fail};

const CONSTRUCTOR: &str = ".ctor";

pub(super) fn body(file: &[u8], address: usize) -> Result<&[u8]> {
    const IS_LARGE: u8 = 3;
    const LARGE_HEADER: usize = 12;
    let start = address_to_offset(file, address)?;
    let mut data = Reader::new(file.get(start..).unwrap_or_default());
    let first = data.u8()?;
    if first & 3 != IS_LARGE {
        return data.bytes(usize::from(first >> 2));
    }
    data.bytes(3)?;
    let size = data.u32()? as usize;
    data.bytes(LARGE_HEADER - 8)?;
    data.bytes(size)
}

pub(super) fn text(strings: &[u8], token: u32) -> Result<String> {
    let mut data = Reader::new(strings.get((token & 0x00ff_ffff) as usize..).unwrap_or_default());
    let length = compressed(&mut data)?;
    let (pairs, _) = data.bytes(length)?.as_chunks();
    let letters: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Ok(String::from_utf16_lossy(&letters))
}

fn lists(code: &[u8], strings: &[u8]) -> Result<Vec<Vec<String>>> {
    const TEXT: u8 = 0x72;
    const NEW_LIST: u8 = 0x8d;
    let mut data = Reader::new(code);
    let mut lists: Vec<Vec<String>> = Vec::new();
    while data.remaining() > 0 {
        match data.u8()? {
            TEXT => {
                let word = text(strings, data.u32()?)?;
                let Some(list) = lists.last_mut() else { return fail("a text outside every list") };
                list.push(word);
            }
            NEW_LIST => {
                data.u32()?;
                lists.push(Vec::new());
            }
            0x1f => {
                data.u8()?;
            }
            0x20 | 0x28 | 0x7b | 0x7d => {
                data.u32()?;
            }
            0x00..=0x0d | 0x14..=0x1e | 0x25 | 0x26 | 0x2a | 0xa2 => {}
            other => return fail(format!("an instruction that makes no list: {other:#x}")),
        }
    }
    lists.retain(|list| !list.is_empty());
    Ok(lists)
}

pub(crate) fn lists_of_a_new(file: &[u8], class: &str) -> Result<Vec<Vec<String>>> {
    let metadata = metadata(file)?;
    let tables = Tables::open(metadata)?;
    let types = tables.rows[TYPE_DEF];
    for index in 0..types {
        let [_, name, _, _, _, first] = tables.row(TYPE_DEF, index)?;
        if tables.heaps.text(name)? != class {
            continue;
        }
        let end =
            if index + 1 < types { tables.row::<6>(TYPE_DEF, index + 1)?[5] } else { tables.rows[METHOD_DEF] + 1 };
        for method in first..end {
            let [address, _, _, name] = tables.row(METHOD_DEF, method - 1)?;
            if tables.heaps.text(name)? == CONSTRUCTOR {
                return lists(body(file, address)?, stream(metadata, "#US")?);
            }
        }
    }
    fail(format!("no class {class}"))
}
