use std::collections::HashSet;

use super::metadata::{
    ATTRIBUTE_TYPE, CUSTOM_ATTRIBUTE, HAS_ATTRIBUTE, MEMBER_PARENT, MEMBER_REF, METHOD_DEF, METHOD_DEF_OR_REF,
    METHOD_SPEC, TYPE_DEF, TYPE_REF, Tables, compressed, metadata, stream, token,
};
use super::words::{body, text};
use crate::unity::{Reader, Result};

const MESSAGES_OF_UNITY: &[&str] = &[
    "Awake",
    "FixedUpdate",
    "LateUpdate",
    "Main",
    "OnAnimatorIK",
    "OnAnimatorMove",
    "OnApplicationFocus",
    "OnApplicationPause",
    "OnApplicationQuit",
    "OnAudioFilterRead",
    "OnBecameInvisible",
    "OnBecameVisible",
    "OnBeforeTransformParentChanged",
    "OnCanvasGroupChanged",
    "OnCanvasHierarchyChanged",
    "OnCollisionEnter",
    "OnCollisionEnter2D",
    "OnCollisionExit",
    "OnCollisionExit2D",
    "OnCollisionStay",
    "OnCollisionStay2D",
    "OnConnectedToServer",
    "OnControllerColliderHit",
    "OnDestroy",
    "OnDisable",
    "OnDisconnectedFromServer",
    "OnDrawGizmos",
    "OnDrawGizmosSelected",
    "OnEnable",
    "OnFailedToConnect",
    "OnFailedToConnectToMasterServer",
    "OnGUI",
    "OnJointBreak",
    "OnJointBreak2D",
    "OnLevelWasLoaded",
    "OnMasterServerEvent",
    "OnMouseDown",
    "OnMouseDrag",
    "OnMouseEnter",
    "OnMouseExit",
    "OnMouseOver",
    "OnMouseUp",
    "OnMouseUpAsButton",
    "OnNetworkInstantiate",
    "OnParticleCollision",
    "OnParticleTrigger",
    "OnPlayerConnected",
    "OnPlayerDisconnected",
    "OnPostRender",
    "OnPreCull",
    "OnPreRender",
    "OnRectTransformDimensionsChange",
    "OnRectTransformRemoved",
    "OnRenderImage",
    "OnRenderObject",
    "OnSerializeNetworkView",
    "OnServerInitialized",
    "OnTransformChildrenChanged",
    "OnTransformParentChanged",
    "OnTriggerEnter",
    "OnTriggerEnter2D",
    "OnTriggerExit",
    "OnTriggerExit2D",
    "OnTriggerStay",
    "OnTriggerStay2D",
    "OnValidate",
    "OnWillRenderObject",
    "Reset",
    "Start",
    "Update",
];
const ATTRIBUTES_THAT_CALL_NOTHING: [&str; 5] = [
    "CompilerGeneratedAttribute",
    "DebuggerHiddenAttribute",
    "DebuggerNonUserCodeAttribute",
    "ExtensionAttribute",
    "ObsoleteAttribute",
];
const TOKENS_IN_A_TABLE: u32 = 0x00ff_ffff;

pub(super) struct Calls {
    methods: HashSet<usize>,
    names: HashSet<String>,
}

fn operand_bytes(data: &mut Reader) -> Result<usize> {
    const SWITCH: u8 = 0x45;
    const TWO_BYTES: u8 = 0xfe;
    Ok(match data.u8()? {
        SWITCH => 4 * data.u32()? as usize,
        TWO_BYTES => match data.u8()? {
            0x06 | 0x07 | 0x15 | 0x16 | 0x1c => 4,
            0x09..=0x0e => 2,
            0x12 | 0x19 => 1,
            _ => 0,
        },
        0x0e..=0x13 | 0x1f | 0x2b..=0x37 | 0xde => 1,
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
        0x21 | 0x23 => 8,
        _ => 0,
    })
}

fn tokens(code: &[u8]) -> Result<Vec<u32>> {
    let mut data = Reader::new(code);
    let mut found = Vec::new();
    while data.remaining() > 0 {
        let size = operand_bytes(&mut data)?;
        let operand = data.bytes(size)?;
        if let Ok(token) = <[u8; 4]>::try_from(operand) {
            found.push(u32::from_le_bytes(token));
        }
    }
    Ok(found)
}

fn name_of_member(tables: &Tables, row_from_one: usize) -> Result<String> {
    let [_, name, _] = tables.row(MEMBER_REF, row_from_one - 1)?;
    tables.heaps.text(name)
}

impl Calls {
    pub fn read(file: &[u8], names: HashSet<String>) -> Result<Self> {
        const VIRTUAL: usize = 0x40;
        let tables = Tables::open(metadata(file)?)?;
        let mut found = Self { methods: HashSet::new(), names };
        for caller in 1..=tables.rows[METHOD_DEF] {
            let [address, _, flags, _] = tables.row(METHOD_DEF, caller - 1)?;
            if flags & VIRTUAL != 0 {
                found.methods.insert(caller);
            }
            if address == 0 {
                continue;
            }
            for token in tokens(body(file, address)?)? {
                found.note(&tables, caller, token)?;
            }
        }
        found.note_what_attributes_ask_for(&tables)?;
        Ok(found)
    }

    fn note(&mut self, tables: &Tables, caller: usize, token: u32) -> Result<()> {
        let (table, row) = ((token >> 24) as usize, (token & TOKENS_IN_A_TABLE) as usize);
        let fits = tables.rows.get(table).is_some_and(|rows| (1..=*rows).contains(&row));
        let found = match table {
            _ if !fits => None,
            METHOD_DEF => Some((METHOD_DEF, row)),
            MEMBER_REF => Some((MEMBER_REF, row)),
            METHOD_SPEC => {
                let [method, _] = tables.row(METHOD_SPEC, row - 1)?;
                self::token(method, METHOD_DEF_OR_REF).map(|method| (method.table, method.row_from_one))
            }
            _ => None,
        };
        match found {
            Some((METHOD_DEF, method)) if method != caller => _ = self.methods.insert(method),
            Some((MEMBER_REF, member)) => _ = self.names.insert(name_of_member(tables, member)?),
            _ => {}
        }
        Ok(())
    }

    fn note_what_attributes_ask_for(&mut self, tables: &Tables) -> Result<()> {
        for index in 0..tables.rows[CUSTOM_ATTRIBUTE] {
            let [owner, constructor, _] = tables.row(CUSTOM_ATTRIBUTE, index)?;
            let Some(owner) = token(owner, HAS_ATTRIBUTE).filter(|owner| owner.table == METHOD_DEF) else { continue };
            if !calls_nothing(tables, constructor)? {
                self.methods.insert(owner.row_from_one);
            }
        }
        Ok(())
    }

    pub fn knows(&self, method: usize, name: &str) -> bool {
        name.starts_with('.')
            || MESSAGES_OF_UNITY.contains(&name)
            || self.methods.contains(&method)
            || self.names.contains(name)
    }
}

fn calls_nothing(tables: &Tables, constructor: usize) -> Result<bool> {
    let Some(member) = token(constructor, ATTRIBUTE_TYPE).filter(|member| member.table == MEMBER_REF) else {
        return Ok(false);
    };
    let [class, _, _] = tables.row(MEMBER_REF, member.row_from_one - 1)?;
    let name = match token(class, MEMBER_PARENT) {
        Some(class) if [TYPE_REF, TYPE_DEF].contains(&class.table) => {
            tables.row::<3>(class.table, class.row_from_one - 1)?[1]
        }
        _ => return Ok(false),
    };
    Ok(ATTRIBUTES_THAT_CALL_NOTHING.contains(&tables.heaps.text(name)?.as_str()))
}

pub(super) fn texts(library: &[u8]) -> Result<Vec<String>> {
    let Ok(strings) = stream(metadata(library)?, "#US") else { return Ok(Vec::new()) };
    let mut data = Reader::new(strings);
    data.u8()?;
    let mut found = Vec::new();
    while data.remaining() > 0 {
        let at = (strings.len() - data.remaining()) as u32;
        let length = compressed(&mut data)?;
        data.bytes(length.min(data.remaining()))?;
        found.push(text(strings, at)?);
    }
    Ok(found)
}

/// A button, an animation or an event of a scene names what it calls. Whatever is written there like a name counts, so
/// an object that happens to be named like a method makes the method count as called.
pub(super) fn names_in_an_asset_file(file: &[u8]) -> impl Iterator<Item = String> {
    const LONGEST: usize = 64;
    let is_a_name = |text: &&[u8]| text.iter().all(|letter| letter.is_ascii_alphanumeric() || *letter == b'_');
    (0..file.len().saturating_sub(4)).step_by(4).filter_map(move |at| {
        let length = u32::from_le_bytes(file[at..at + 4].try_into().ok()?) as usize;
        let text = file.get(at + 4..at + 4 + length).filter(|_| (1..=LONGEST).contains(&length))?;
        is_a_name(&text).then(|| String::from_utf8_lossy(text).into_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::{names_in_an_asset_file, tokens};

    #[test]
    fn calls_are_found_between_other_instructions() {
        let load_and_call = [0x02, 0x1f, 0x28, 0x28, 1, 0, 0, 6, 0x26];
        let choose = [0x45, 2, 0, 0, 0, 0x28, 0, 0, 0, 0x6f, 0, 0, 0];
        let point_to = [0xfe, 0x06, 2, 0, 0, 6, 0xfe, 0x01, 0x2a];
        let code = [&load_and_call[..], &choose, &point_to].concat();
        assert_eq!(tokens(&code).expect("some instructions"), [0x0600_0001, 0x0600_0002]);
    }

    #[test]
    fn a_name_in_a_scene_has_its_length_before_it() {
        let scene = [&[7, 0, 0, 0, 6, 0, 0, 0][..], b"Resume\0\0", &[3, 0, 0, 0], b"a b\0", &[0; 4]].concat();
        assert_eq!(names_in_an_asset_file(&scene).collect::<Vec<_>>(), ["Resume"]);
    }
}
