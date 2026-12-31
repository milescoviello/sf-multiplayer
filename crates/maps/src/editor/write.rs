use super::{CustomLevel, MAX_ITEMS, MAX_STRING};
use crate::unity::{Result, fail};

const ID_OF_THE_VERSION: i32 = 6;

#[derive(Clone)]
enum Info {
    Primitive(u8),
    Class(String, i32),
    None,
}

struct Member {
    name: String,
    kind: u8,
    info: Info,
}

fn primitive(name: &str, code: u8) -> Member {
    Member { name: name.into(), kind: 0, info: Info::Primitive(code) }
}

fn class_member(name: &str, kind: u8, class_name: String, library: i32) -> Member {
    Member { name: name.into(), kind, info: Info::Class(class_name, library) }
}

fn string_member(name: &str) -> Member {
    Member { name: name.into(), kind: 1, info: Info::None }
}

fn list_name(element: &str) -> String {
    format!(
        "System.Collections.Generic.List`1[[{element}, Assembly-CSharp, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null]]"
    )
}

fn capacity(count: usize) -> usize {
    if count == 0 { 0 } else { count.max(4).next_power_of_two() }
}

struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn i32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn string(&mut self, value: &str) -> Result<()> {
        if value.len() > MAX_STRING {
            return fail(format!("level file string of {} bytes is too large", value.len()));
        }
        let mut length = value.len();
        while length >= 0x80 {
            self.u8(((length & 0x7f) as u8) | 0x80);
            length >>= 7;
        }
        self.u8(length as u8);
        self.bytes.extend_from_slice(value.as_bytes());
        Ok(())
    }

    fn additional(&mut self, kind: u8, info: &Info) -> Result<()> {
        match info {
            Info::Primitive(code) => self.u8(*code),
            Info::Class(name, library) => {
                self.string(name)?;
                if kind == 4 {
                    self.i32(*library);
                }
            }
            Info::None => {}
        }
        Ok(())
    }

    fn class_header(&mut self, tag: u8, id: i32, name: &str, members: &[Member], library: i32) -> Result<()> {
        self.u8(tag);
        self.i32(id);
        self.string(name)?;
        self.i32(members.len() as i32);
        for member in members {
            self.string(&member.name)?;
        }
        for member in members {
            self.u8(member.kind);
        }
        for member in members {
            self.additional(member.kind, &member.info)?;
        }
        if tag == 5 {
            self.i32(library);
        }
        Ok(())
    }

    fn class_with_id(&mut self, id: i32, metadata_id: i32) {
        self.u8(1);
        self.i32(id);
        self.i32(metadata_id);
    }

    fn reference(&mut self, id: i32) {
        self.u8(9);
        self.i32(id);
    }

    fn string_record(&mut self, id: i32, value: &str) -> Result<()> {
        self.u8(6);
        self.i32(id);
        self.string(value)
    }

    fn binary_array_header(&mut self, id: i32, count: usize, class_name: &str, library: i32) -> Result<()> {
        self.u8(7);
        self.i32(id);
        self.u8(0);
        self.i32(1);
        self.i32(count as i32);
        self.u8(4);
        self.string(class_name)?;
        self.i32(library);
        Ok(())
    }

    fn nulls(&mut self, count: usize) {
        match (count, u8::try_from(count)) {
            (0..=2, _) => self.bytes.extend(vec![10; count]),
            (_, Ok(count)) => self.bytes.extend([13, count]),
            _ => {
                self.u8(14);
                self.i32(count as i32);
            }
        }
    }

    fn header(&mut self) {
        self.u8(0);
        self.i32(1);
        self.i32(-1);
        self.i32(1);
        self.i32(0);
    }

    fn library(&mut self) -> Result<()> {
        self.u8(12);
        self.i32(2);
        self.string("Assembly-CSharp")
    }
}

fn vector_members() -> Vec<Member> {
    vec![primitive("X", 11), primitive("Y", 11)]
}

fn list_members(element: &str) -> Vec<Member> {
    vec![
        class_member("_items", 4, format!("LevelEditor.{element}[]"), 2),
        primitive("_size", 8),
        primitive("_version", 8),
    ]
}

fn level_members() -> Vec<Member> {
    vec![
        primitive("PositionX", 11),
        primitive("PositionY", 11),
        primitive("RotationX", 11),
        primitive("RotationY", 11),
        primitive("ScaleX", 11),
        primitive("ScaleY", 11),
        string_member("ObjectID"),
        primitive("HasMirrorObject", 1),
        primitive("PropsSeed", 8),
        primitive("NetworkID", 8),
    ]
}

fn weapon_members() -> Vec<Member> {
    vec![
        primitive("PositionX", 11),
        primitive("PositionY", 11),
        primitive("WeaponIndex", 8),
        primitive("HasMirrorObject", 1),
        primitive("NetworkID", 8),
    ]
}

fn root_members() -> Vec<Member> {
    vec![
        class_member("SpawnPoints", 4, "LevelEditor.SerializableVector2[]".into(), 2),
        class_member("PlacedObjects", 3, list_name("LevelEditor.SaveableLevelObject"), 2),
        class_member("PlacedWeapons", 3, list_name("LevelEditor.SaveableWeaponObject"), 2),
        primitive("MapSize", 11),
        primitive("Theme", 8),
        string_member("Version"),
    ]
}

fn write_vector(
    writer: &mut Writer,
    id: i32,
    metadata_id: i32,
    first: bool,
    point: [f32; 2],
    members: &[Member],
) -> Result<()> {
    if first {
        writer.class_header(5, id, "LevelEditor.SerializableVector2", members, 2)?;
    } else {
        writer.class_with_id(id, metadata_id);
    }
    writer.f32(point[0]);
    writer.f32(point[1]);
    Ok(())
}

fn write_list(
    writer: &mut Writer,
    id: i32,
    element: &str,
    array_id: i32,
    count: usize,
    members: &[Member],
) -> Result<()> {
    writer.class_header(4, id, &list_name(element), members, 2)?;
    writer.reference(array_id);
    writer.i32(count as i32);
    writer.i32(count as i32);
    Ok(())
}

struct ObjectIds {
    vector_metadata: Option<i32>,
    placed_array: i32,
    weapon_array: i32,
    level_metadata: Option<i32>,
    weapon_metadata: Option<i32>,
    level_ids: Vec<i32>,
    weapon_ids: Vec<i32>,
    level_strings: Vec<i32>,
}

fn make_ids(level: &CustomLevel) -> ObjectIds {
    let (spawn_count, object_count, weapon_count) =
        (level.spawn_points.len(), level.objects.len(), level.weapons.len());
    let mut next_id = ID_OF_THE_VERSION + i32::from(level.version.is_some());
    let vector_metadata = if spawn_count > 0 {
        let id = next_id;
        next_id += spawn_count as i32;
        Some(id)
    } else {
        None
    };
    let placed_array = next_id;
    next_id += 1;
    let weapon_array = next_id;
    next_id += 1;
    let level_metadata = if object_count > 0 {
        let id = next_id;
        next_id += object_count as i32;
        Some(id)
    } else {
        None
    };
    let weapon_metadata = if weapon_count > 0 {
        let id = next_id;
        next_id += weapon_count as i32;
        Some(id)
    } else {
        None
    };
    let level_ids: Vec<i32> = level_metadata.map(|id| (id..id + object_count as i32).collect()).unwrap_or_default();
    let weapon_ids: Vec<i32> = weapon_metadata.map(|id| (id..id + weapon_count as i32).collect()).unwrap_or_default();
    let level_strings: Vec<i32> = (0..object_count).map(|index| next_id + index as i32).collect();
    ObjectIds {
        vector_metadata,
        placed_array,
        weapon_array,
        level_metadata,
        weapon_metadata,
        level_ids,
        weapon_ids,
        level_strings,
    }
}

fn write_spawn_points(writer: &mut Writer, level: &CustomLevel, ids: &ObjectIds) -> Result<()> {
    writer.binary_array_header(3, level.spawn_points.len(), "LevelEditor.SerializableVector2", 2)?;
    if let Some(metadata) = ids.vector_metadata {
        for (index, point) in level.spawn_points.iter().enumerate() {
            write_vector(writer, metadata + index as i32, metadata, index == 0, *point, &vector_members())?;
        }
    }
    Ok(())
}

fn write_arrays(writer: &mut Writer, level: &CustomLevel, ids: &ObjectIds) -> Result<()> {
    let (object_count, weapon_count) = (level.objects.len(), level.weapons.len());
    writer.binary_array_header(ids.placed_array, capacity(object_count), "LevelEditor.SaveableLevelObject", 2)?;
    for id in &ids.level_ids {
        writer.reference(*id);
    }
    writer.nulls(capacity(object_count) - object_count);
    writer.binary_array_header(ids.weapon_array, capacity(weapon_count), "LevelEditor.SaveableWeaponObject", 2)?;
    for id in &ids.weapon_ids {
        writer.reference(*id);
    }
    writer.nulls(capacity(weapon_count) - weapon_count);
    Ok(())
}

fn write_level_objects(writer: &mut Writer, level: &CustomLevel, ids: &ObjectIds) -> Result<()> {
    for (index, object) in level.objects.iter().enumerate() {
        let id = ids.level_ids[index];
        if index == 0 {
            writer.class_header(5, id, "LevelEditor.SaveableLevelObject", &level_members(), 2)?;
        } else {
            writer.class_with_id(id, ids.level_metadata.expect("objects have metadata"));
        }
        for value in [
            object.position[0],
            object.position[1],
            object.rotation[0],
            object.rotation[1],
            object.scale[0],
            object.scale[1],
        ] {
            writer.f32(value);
        }
        writer.string_record(ids.level_strings[index], &object.object_id)?;
        writer.u8(u8::from(object.has_mirror_object));
        writer.i32(object.props_seed);
        writer.i32(object.network_id);
    }
    Ok(())
}

fn write_weapons(writer: &mut Writer, level: &CustomLevel, ids: &ObjectIds) -> Result<()> {
    for (index, weapon) in level.weapons.iter().enumerate() {
        let id = ids.weapon_ids[index];
        if index == 0 {
            writer.class_header(5, id, "LevelEditor.SaveableWeaponObject", &weapon_members(), 2)?;
        } else {
            writer.class_with_id(id, ids.weapon_metadata.expect("weapons have metadata"));
        }
        writer.f32(weapon.position[0]);
        writer.f32(weapon.position[1]);
        writer.i32(weapon.weapon_index);
        writer.u8(u8::from(weapon.has_mirror_object));
        writer.i32(weapon.network_id);
    }
    Ok(())
}

pub fn write_custom_level(level: &CustomLevel) -> Result<Vec<u8>> {
    let (spawn_count, object_count, weapon_count) =
        (level.spawn_points.len(), level.objects.len(), level.weapons.len());
    if spawn_count > MAX_ITEMS as usize || object_count > MAX_ITEMS as usize || weapon_count > MAX_ITEMS as usize {
        return fail("custom level has too many items");
    }
    let ids = make_ids(level);
    let mut writer = Writer::new();
    writer.header();
    writer.library()?;
    writer.class_header(5, 1, "LevelEditor.CustomLevel", &root_members(), 2)?;
    writer.reference(3);
    writer.reference(4);
    writer.reference(5);
    writer.f32(level.map_size);
    writer.i32(level.theme);
    match &level.version {
        Some(version) => writer.string_record(ID_OF_THE_VERSION, version)?,
        None => writer.nulls(1),
    }
    write_spawn_points(&mut writer, level, &ids)?;
    write_list(
        &mut writer,
        4,
        "LevelEditor.SaveableLevelObject",
        ids.placed_array,
        object_count,
        &list_members("SaveableLevelObject"),
    )?;
    write_list(
        &mut writer,
        5,
        "LevelEditor.SaveableWeaponObject",
        ids.weapon_array,
        weapon_count,
        &list_members("SaveableWeaponObject"),
    )?;
    write_arrays(&mut writer, level, &ids)?;
    write_level_objects(&mut writer, level, &ids)?;
    write_weapons(&mut writer, level, &ids)?;
    writer.u8(11);
    Ok(writer.bytes)
}

#[cfg(test)]
mod tests {
    use super::super::read_custom_level;
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../tests/fixtures/custom-level.bin");

    #[test]
    fn the_editor_sample_is_reproduced_byte_for_byte() {
        let level = read_custom_level(SAMPLE).expect("the sample reads");
        let written = write_custom_level(&level).expect("the sample writes");
        assert_eq!(written, SAMPLE);
    }

    #[test]
    fn empty_levels_round_trip() {
        let level = CustomLevel {
            spawn_points: vec![],
            objects: vec![],
            weapons: vec![],
            map_size: 20.0,
            theme: 0,
            version: Some("empty".into()),
        };
        let bytes = write_custom_level(&level).expect("the empty level writes");
        assert_eq!(read_custom_level(&bytes).expect("the empty level reads"), level);
    }
}
