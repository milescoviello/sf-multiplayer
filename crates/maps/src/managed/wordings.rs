use std::collections::BTreeMap;

use super::metadata::{METHOD_DEF, TYPE_DEF, Tables, metadata, stream};
use super::words::{body, text};
use crate::model::{StatPiece, StatWords};
use crate::unity::{Reader, Result, fail};

const CLASS: &str = "StatLevel";
const PLAYER_ID_TO_COLOR: &str = "PlayerIDToColor";
const CHECKS_START_WITH: &str = "CheckFor";
const CALL: u8 = 0x28;
const SWITCH: u8 = 0x45;
const TEXT: u8 = 0x72;
const CALL_OF_ANY_OBJECT: u8 = 0x6f;
const NEW_LIST: u8 = 0x8d;

struct Instruction {
    code: u8,
    operand: u32,
    end: usize,
}

fn operand_size(code: u8) -> usize {
    match code {
        0x0e..=0x13 | 0x1f | 0x2b..=0x37 | 0xde => 1,
        0x21 | 0x23 => 8,
        0x20
        | 0x22
        | 0x27..=0x29
        | 0x38..=0x44
        | 0x6f..=0x75
        | 0x79
        | 0x7b..=0x81
        | 0x8c
        | 0x8d
        | 0x8f
        | 0xa3..=0xa5
        | 0xc2
        | 0xc6
        | 0xd0
        | 0xdd => 4,
        _ => 0,
    }
}

fn operand_size_after_a_prefix(code: u8) -> usize {
    match code {
        0x06 | 0x07 | 0x15 | 0x16 | 0x1c => 4,
        0x09..=0x0e => 2,
        0x12 => 1,
        _ => 0,
    }
}

fn instruction(code: &[u8], at: usize) -> Result<Instruction> {
    const TWO_BYTES: u8 = 0xfe;
    let mut data = Reader::new(code.get(at..).unwrap_or_default());
    let own = data.u8()?;
    if own == SWITCH {
        let cases = data.u32()?;
        data.bytes(cases as usize * 4)?;
        return Ok(Instruction { code: own, operand: cases, end: code.len() - data.remaining() });
    }
    let size = if own == TWO_BYTES { operand_size_after_a_prefix(data.u8()?) } else { operand_size(own) };
    let operand = if size == 4 {
        data.u32()?
    } else {
        data.bytes(size)?;
        0
    };
    Ok(Instruction { code: own, operand, end: code.len() - data.remaining() })
}

/// The compiler builds the wordings in the order in which the game numbers them, each as a new list that it joins.
fn wordings(code: &[u8], strings: &[u8], player_id_to_color: u32) -> Result<Vec<Vec<StatPiece>>> {
    let (mut at, mut wordings, mut pieces) = (0, Vec::new(), None::<Vec<StatPiece>>);
    while at < code.len() {
        let Instruction { code: own, operand, end } = instruction(code, at)?;
        let piece = match own {
            NEW_LIST => {
                pieces = Some(Vec::new());
                None
            }
            TEXT => Some(StatPiece::Text(text(strings, operand)?)),
            CALL_OF_ANY_OBJECT => Some(StatPiece::Number),
            CALL if operand == player_id_to_color => Some(StatPiece::Player),
            CALL => {
                wordings.extend(pieces.take());
                None
            }
            _ => None,
        };
        if let Some(pieces) = &mut pieces {
            pieces.extend(piece);
        }
        at = end;
    }
    if wordings.is_empty() { fail("a line of the statistics without wordings") } else { Ok(wordings) }
}

fn texts(code: &[u8], strings: &[u8]) -> Result<Vec<String>> {
    let (mut at, mut found) = (0, Vec::new());
    while at < code.len() {
        let Instruction { code: own, operand, end } = instruction(code, at)?;
        if own == TEXT {
            found.push(text(strings, operand)?);
        }
        at = end;
    }
    Ok(found)
}

pub(super) fn words_for_statistics(file: &[u8]) -> Result<StatWords> {
    let metadata = metadata(file)?;
    let (tables, strings) = (Tables::open(metadata)?, stream(metadata, "#US")?);
    let types = tables.rows[TYPE_DEF];
    for index in 0..types {
        let [_, name, _, _, _, first] = tables.row(TYPE_DEF, index)?;
        if tables.heaps.text(name)? != CLASS {
            continue;
        }
        let end =
            if index + 1 < types { tables.row::<6>(TYPE_DEF, index + 1)?[5] } else { tables.rows[METHOD_DEF] + 1 };
        let mut methods = BTreeMap::new();
        for method in first..end {
            let [address, _, _, name] = tables.row(METHOD_DEF, method - 1)?;
            methods.insert(tables.heaps.text(name)?, (body(file, address)?, (METHOD_DEF << 24 | method) as u32));
        }
        let Some((colors, player_id_to_color)) = methods.get(PLAYER_ID_TO_COLOR).copied() else {
            return fail("the statistics name no colors");
        };
        let checks = methods.iter().filter(|(name, _)| name.starts_with(CHECKS_START_WITH));
        let wordings = checks.map(|(name, (code, _))| Ok((name.clone(), wordings(code, strings, player_id_to_color)?)));
        return Ok(StatWords { colors: texts(colors, strings)?, wordings: wordings.collect::<Result<_>>()? });
    }
    fail(format!("no class {CLASS}"))
}

#[cfg(test)]
mod tests {
    use super::{StatPiece, wordings};

    #[test]
    fn every_list_that_is_joined_is_a_wording() {
        const COLOR: u32 = 0x0600_0007;
        const JOIN: u32 = 0x0a00_0001;
        let mut strings = vec![0];
        for word in ["A", "BC"] {
            strings.push(word.len() as u8 * 2 + 1);
            strings.extend(word.encode_utf16().flat_map(u16::to_le_bytes));
            strings.push(0);
        }
        let with = |code: u8, operand: u32| [vec![code], operand.to_le_bytes().to_vec()].concat();
        let list = || with(0x8d, 0x0100_0001);
        let choice = [with(0x45, 2), 0_u32.to_le_bytes().to_vec(), 0x7272_7272_u32.to_le_bytes().to_vec()].concat();
        let first = [list(), with(0x28, COLOR), with(0x72, 0x7000_0001), with(0x28, JOIN)].concat();
        let number = [vec![0x12, 0x01, 0xfe, 0x16], 0x0100_0002_u32.to_le_bytes().to_vec(), with(0x6f, JOIN)].concat();
        let second = [list(), with(0x72, 0x7000_0005), number, with(0x28, JOIN)].concat();
        let code = [with(0x28, JOIN), choice, first, second].concat();
        let text = |word: &str| StatPiece::Text(word.into());
        let expected = [vec![StatPiece::Player, text("A")], vec![text("BC"), StatPiece::Number]];
        assert_eq!(wordings(&code, &strings, COLOR).expect("two wordings"), expected);
        assert!(wordings(&with(0x28, JOIN), &strings, COLOR).is_err());
    }
}
