use std::collections::HashMap;
use std::path::Path;

use crate::unity::{FormatError, Result, fail};

mod binder;
mod write;
pub use binder::{StronglyTypedBinder, Type};
pub use write::write_custom_level;

const MAX_MEMBERS: i32 = 64;
const MAX_ITEMS: i32 = 4096;
const MAX_STRING: usize = 1 << 20;
const MAX_RECORDS: usize = 100_000;
const MAX_REFERENCES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct SaveableLevelObject {
    pub position: [f32; 2],
    pub rotation: [f32; 2],
    pub scale: [f32; 2],
    pub object_id: String,
    pub has_mirror_object: bool,
    pub props_seed: i32,
    pub network_id: i32,
}

impl SaveableLevelObject {
    pub const NO_SEED: i32 = i32::MIN;

    pub fn has_valid_seed(&self) -> bool {
        self.props_seed != Self::NO_SEED
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaveableWeaponObject {
    pub position: [f32; 2],
    pub weapon_index: i32,
    pub has_mirror_object: bool,
    pub network_id: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CustomLevel {
    pub spawn_points: Vec<[f32; 2]>,
    pub objects: Vec<SaveableLevelObject>,
    pub weapons: Vec<SaveableWeaponObject>,
    pub map_size: f32,
    pub theme: i32,
    pub version: Option<String>,
}

impl CustomLevel {
    pub fn map_size_unless_missing(&self) -> Option<f32> {
        Some(self.map_size).filter(|size| size.abs() > 0.0 || size.is_nan())
    }
}

#[derive(Clone, Debug)]
enum Value {
    Null,
    Ref(i32),
    String(String),
    F32(f32),
    I32(i32),
    Bool(bool),
    Class { name: String, values: Vec<(String, Value)> },
    Array(Vec<Value>),
}

#[derive(Clone)]
enum Info {
    None,
    Primitive(u8),
}

#[derive(Clone)]
struct MemberType {
    kind: u8,
    info: Info,
}

#[derive(Clone)]
struct ClassMeta {
    name: String,
    members: Vec<(String, MemberType)>,
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    records: usize,
    nulls: usize,
    metadata: HashMap<i32, ClassMeta>,
    objects: HashMap<i32, Value>,
    binder: StronglyTypedBinder,
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        let binder = StronglyTypedBinder::compute_allowed_types(&Type::custom_level());
        Self { bytes, pos: 0, records: 0, nulls: 0, metadata: HashMap::new(), objects: HashMap::new(), binder }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(count).ok_or_else(|| FormatError("level file is too large".into()))?;
        let Some(bytes) = self.bytes.get(self.pos..end) else {
            return fail("level file ends in the middle of a record");
        };
        self.pos = end;
        Ok(bytes)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }

    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn string(&mut self) -> Result<String> {
        let mut length = 0_usize;
        let mut shift = 0;
        loop {
            let byte = self.u8()?;
            length |= usize::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                return fail("level file has a string length that does not fit");
            }
        }
        if length > MAX_STRING {
            return fail(format!("level file string of {length} bytes is too large"));
        }
        let bytes = self.take(length)?;
        String::from_utf8(bytes.to_vec())
            .map_err(|error| FormatError(format!("level file string is not UTF-8: {error}")))
    }

    fn additional(&mut self, kind: u8) -> Result<Info> {
        Ok(match kind {
            0 | 7 => Info::Primitive(self.u8()?),
            3 => {
                let _class = self.string()?;
                Info::None
            }
            4 => {
                let _class = self.string()?;
                let _library = self.i32()?;
                Info::None
            }
            _ => Info::None,
        })
    }

    fn primitive(&mut self, code: u8) -> Result<Value> {
        Ok(match code {
            1 => Value::Bool(self.u8()? != 0),
            8 => Value::I32(self.i32()?),
            11 => Value::F32(self.f32()?),
            _ => return fail(format!("primitive type {code} is not used by custom levels")),
        })
    }

    fn value(&mut self, member: &MemberType) -> Result<Value> {
        if self.nulls > 0 {
            self.nulls -= 1;
            return Ok(Value::Null);
        }
        match member.kind {
            0 => {
                let Info::Primitive(code) = member.info else { return fail("primitive member without a type") };
                self.primitive(code)
            }
            _ => self.record(),
        }
    }

    fn class(&mut self, tag: u8) -> Result<Value> {
        let object_id = self.i32()?;
        let name = self.string()?;
        if self.binder.bind_to_type(&name) != name {
            return fail(format!("Type not found: {name}"));
        }
        let count = self.i32()?;
        if !(0..=MAX_MEMBERS).contains(&count) {
            return fail(format!("class {name} has {count} members, the limit is {MAX_MEMBERS}"));
        }
        let mut names = Vec::with_capacity(count as usize);
        for _ in 0..count {
            names.push(self.string()?);
        }
        if tag != 4 && tag != 5 {
            return fail(format!("class {name} is stored without member types, which this reader does not know"));
        }
        let mut kinds = Vec::with_capacity(count as usize);
        for _ in 0..count {
            kinds.push(self.u8()?);
        }
        let mut members = Vec::with_capacity(count as usize);
        for (name, kind) in names.into_iter().zip(kinds) {
            let info = self.additional(kind)?;
            members.push((name, MemberType { kind, info }));
        }
        if tag == 5 {
            let _library = self.i32()?;
        }
        let meta = ClassMeta { name: name.clone(), members: members.clone() };
        self.metadata.insert(object_id, meta);
        let mut values = Vec::with_capacity(members.len());
        for (member, member_type) in &members {
            values.push((member.clone(), self.value(member_type)?));
        }
        let value = Value::Class { name, values };
        self.objects.insert(object_id, value.clone());
        Ok(value)
    }

    fn class_with_id(&mut self) -> Result<Value> {
        let object_id = self.i32()?;
        let metadata_id = self.i32()?;
        let Some(meta) = self.metadata.get(&metadata_id).cloned() else {
            return fail(format!("class {object_id} refers to unknown metadata {metadata_id}"));
        };
        let mut values = Vec::with_capacity(meta.members.len());
        for (member, member_type) in &meta.members {
            values.push((member.clone(), self.value(member_type)?));
        }
        let value = Value::Class { name: meta.name, values };
        self.objects.insert(object_id, value.clone());
        Ok(value)
    }

    fn items(&mut self, count: i32, kind: u8, info: &Info) -> Result<Vec<Value>> {
        if !(0..=MAX_ITEMS).contains(&count) {
            return fail(format!("array has {count} items, the limit is {MAX_ITEMS}"));
        }
        let mut items = Vec::with_capacity(count as usize);
        while items.len() < count as usize {
            if self.nulls > 0 {
                self.nulls -= 1;
                items.push(Value::Null);
                continue;
            }
            match self.peek() {
                Some(13) => {
                    self.u8()?;
                    self.nulls += usize::from(self.u8()?);
                }
                Some(14) => {
                    self.u8()?;
                    let nulls = self.i32()?;
                    if nulls < 0 {
                        return fail("array has a negative null run");
                    }
                    self.nulls += nulls as usize;
                }
                _ => {
                    let value = match kind {
                        0 | 7 => {
                            let Info::Primitive(code) = info else { return fail("array without a primitive type") };
                            self.primitive(*code)?
                        }
                        _ => self.record()?,
                    };
                    items.push(value);
                }
            }
        }
        Ok(items)
    }

    fn binary_array(&mut self) -> Result<Value> {
        let object_id = self.i32()?;
        let array_type = self.u8()?;
        let rank = self.i32()?;
        if array_type != 0 || rank != 1 {
            return fail("custom levels use only simple one-dimensional arrays");
        }
        let count = self.i32()?;
        let kind = self.u8()?;
        let info = self.additional(kind)?;
        let items = self.items(count, kind, &info)?;
        let value = Value::Array(items);
        self.objects.insert(object_id, value.clone());
        Ok(value)
    }

    fn array_single_primitive(&mut self) -> Result<Value> {
        let object_id = self.i32()?;
        let count = self.i32()?;
        let code = self.u8()?;
        if !(0..=MAX_ITEMS).contains(&count) {
            return fail(format!("array has {count} items, the limit is {MAX_ITEMS}"));
        }
        let mut items = Vec::with_capacity(count as usize);
        for _ in 0..count {
            items.push(self.primitive(code)?);
        }
        let value = Value::Array(items);
        self.objects.insert(object_id, value.clone());
        Ok(value)
    }

    fn array_single_object(&mut self) -> Result<Value> {
        let object_id = self.i32()?;
        let count = self.i32()?;
        let items = self.items(count, 2, &Info::None)?;
        let value = Value::Array(items);
        self.objects.insert(object_id, value.clone());
        Ok(value)
    }

    fn array_single_string(&mut self) -> Result<Value> {
        let object_id = self.i32()?;
        let count = self.i32()?;
        if !(0..=MAX_ITEMS).contains(&count) {
            return fail(format!("array has {count} items, the limit is {MAX_ITEMS}"));
        }
        let mut items = Vec::with_capacity(count as usize);
        for _ in 0..count {
            items.push(Value::String(self.string()?));
        }
        let value = Value::Array(items);
        self.objects.insert(object_id, value.clone());
        Ok(value)
    }

    fn record(&mut self) -> Result<Value> {
        self.records += 1;
        if self.records > MAX_RECORDS {
            return fail("level file has too many records");
        }
        match self.u8()? {
            0 => {
                self.take(16)?;
                Ok(Value::Null)
            }
            1 => self.class_with_id(),
            tag @ 2..=5 => self.class(tag),
            6 => {
                let object_id = self.i32()?;
                let value = Value::String(self.string()?);
                self.objects.insert(object_id, value.clone());
                Ok(value)
            }
            7 => self.binary_array(),
            8 => {
                let code = self.u8()?;
                self.primitive(code)
            }
            9 => Ok(Value::Ref(self.i32()?)),
            10 | 11 => Ok(Value::Null),
            12 => {
                let _library = self.i32()?;
                let _name = self.string()?;
                Ok(Value::Null)
            }
            13 => {
                self.nulls += usize::from(self.u8()?);
                Ok(Value::Null)
            }
            14 => {
                let count = self.i32()?;
                if count < 0 {
                    return fail("level file has a negative null run");
                }
                self.nulls += count as usize;
                Ok(Value::Null)
            }
            15 => self.array_single_primitive(),
            16 => self.array_single_object(),
            17 => self.array_single_string(),
            tag => fail(format!("level file has unknown record type {tag} at byte {}", self.pos - 1)),
        }
    }

    fn parse(&mut self) -> Result<Value> {
        let mut root = None;
        loop {
            if self.pos >= self.bytes.len() {
                break;
            }
            if self.peek() == Some(11) {
                self.u8()?;
                break;
            }
            let value = self.record()?;
            if let Value::Class { name, .. } = &value
                && name == "LevelEditor.CustomLevel"
                && root.is_none()
            {
                root = Some(value);
            }
        }
        root.ok_or_else(|| FormatError("level file has no LevelEditor.CustomLevel".into()))
    }

    fn resolve(&self, value: &Value) -> Result<Value> {
        let mut current = value.clone();
        for _ in 0..MAX_REFERENCES {
            let Value::Ref(id) = current else { return Ok(current) };
            let Some(next) = self.objects.get(&id) else { return fail(format!("reference to missing object {id}")) };
            current = next.clone();
        }
        fail("reference chain is too long")
    }
}

fn field<'a>(values: &'a [(String, Value)], name: &str) -> Result<&'a Value> {
    values
        .iter()
        .find(|(member, _)| member == name)
        .map(|(_, value)| value)
        .ok_or_else(|| FormatError(format!("class has no member named {name}")))
}

fn as_f32(value: &Value) -> Result<f32> {
    if let Value::F32(number) = value { Ok(*number) } else { fail("expected a single-precision number") }
}

fn as_i32(value: &Value) -> Result<i32> {
    if let Value::I32(number) = value { Ok(*number) } else { fail("expected a 32-bit integer") }
}

fn as_bool(value: &Value) -> Result<bool> {
    if let Value::Bool(flag) = value { Ok(*flag) } else { fail("expected a boolean") }
}

fn as_string(value: &Value) -> Result<String> {
    if let Value::String(text) = value { Ok(text.clone()) } else { fail("expected a string") }
}

fn optional_string(value: &Value) -> Result<Option<String>> {
    if let Value::Null = value { Ok(None) } else { as_string(value).map(Some) }
}

fn as_class(value: &Value) -> Result<(&str, &[(String, Value)])> {
    if let Value::Class { name, values, .. } = value { Ok((name, values)) } else { fail("expected a class") }
}

fn as_array(value: &Value) -> Result<&[Value]> {
    if let Value::Array(items) = value { Ok(items) } else { fail("expected an array") }
}

fn list_items(parser: &Parser<'_>, value: &Value) -> Result<Vec<Value>> {
    let value = parser.resolve(value)?;
    let (_, values) = as_class(&value)?;
    let items = parser.resolve(field(values, "_items")?)?;
    let size = as_i32(field(values, "_size")?)?;
    let items = as_array(&items)?;
    if size < 0 || size as usize > items.len() {
        return fail(format!("list size {size} does not fit its {} items", items.len()));
    }
    Ok(items[..size as usize].to_vec())
}

fn pair(parser: &Parser<'_>, value: &Value) -> Result<[f32; 2]> {
    let value = parser.resolve(value)?;
    let (name, values) = as_class(&value)?;
    if name != "LevelEditor.SerializableVector2" {
        return fail(format!("expected SerializableVector2, found {name}"));
    }
    Ok([as_f32(field(values, "X")?)?, as_f32(field(values, "Y")?)?])
}

fn level_object(parser: &Parser<'_>, value: &Value) -> Result<SaveableLevelObject> {
    let value = parser.resolve(value)?;
    let (name, values) = as_class(&value)?;
    if name != "LevelEditor.SaveableLevelObject" {
        return fail(format!("expected SaveableLevelObject, found {name}"));
    }
    Ok(SaveableLevelObject {
        position: [as_f32(field(values, "PositionX")?)?, as_f32(field(values, "PositionY")?)?],
        rotation: [as_f32(field(values, "RotationX")?)?, as_f32(field(values, "RotationY")?)?],
        scale: [as_f32(field(values, "ScaleX")?)?, as_f32(field(values, "ScaleY")?)?],
        object_id: as_string(field(values, "ObjectID")?)?,
        has_mirror_object: as_bool(field(values, "HasMirrorObject")?)?,
        props_seed: as_i32(field(values, "PropsSeed")?)?,
        network_id: as_i32(field(values, "NetworkID")?)?,
    })
}

fn weapon_object(parser: &Parser<'_>, value: &Value) -> Result<SaveableWeaponObject> {
    let value = parser.resolve(value)?;
    let (name, values) = as_class(&value)?;
    if name != "LevelEditor.SaveableWeaponObject" {
        return fail(format!("expected SaveableWeaponObject, found {name}"));
    }
    Ok(SaveableWeaponObject {
        position: [as_f32(field(values, "PositionX")?)?, as_f32(field(values, "PositionY")?)?],
        weapon_index: as_i32(field(values, "WeaponIndex")?)?,
        has_mirror_object: as_bool(field(values, "HasMirrorObject")?)?,
        network_id: as_i32(field(values, "NetworkID")?)?,
    })
}

pub fn read_custom_level(bytes: &[u8]) -> Result<CustomLevel> {
    let mut parser = Parser::new(bytes);
    let root = parser.parse()?;
    let root = parser.resolve(&root)?;
    let (name, values) = as_class(&root)?;
    if name != "LevelEditor.CustomLevel" {
        return fail(format!("expected CustomLevel, found {name}"));
    }
    let spawn_points = parser.resolve(field(values, "SpawnPoints")?)?;
    let spawn_points = as_array(&spawn_points)?.iter().map(|point| pair(&parser, point)).collect::<Result<Vec<_>>>()?;
    let objects = list_items(&parser, field(values, "PlacedObjects")?)?
        .iter()
        .map(|object| level_object(&parser, object))
        .collect::<Result<Vec<_>>>()?;
    let weapons = list_items(&parser, field(values, "PlacedWeapons")?)?
        .iter()
        .map(|weapon| weapon_object(&parser, weapon))
        .collect::<Result<Vec<_>>>()?;
    Ok(CustomLevel {
        spawn_points,
        objects,
        weapons,
        map_size: as_f32(field(values, "MapSize")?)?,
        theme: as_i32(field(values, "Theme")?)?,
        version: optional_string(field(values, "Version")?)?,
    })
}

pub fn custom_levels_in(directory: &Path) -> Result<Vec<(String, CustomLevel)>> {
    let mut levels = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join("Level.bin");
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let level = read_custom_level(&std::fs::read(path)?)?;
        levels.push((name, level));
    }
    levels.sort_by(|(left, _), (right, _)| left.cmp(right));
    Ok(levels)
}

pub fn read_workshop_level(directory: &Path, item: u64) -> Result<CustomLevel> {
    let mut files: Vec<_> =
        std::fs::read_dir(directory.join(item.to_string()))?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(std::fs::DirEntry::file_name);
    let Some(file) = files.into_iter().next() else { return fail("workshop folder is empty") };
    read_custom_level(&std::fs::read(file.path())?)
}

pub fn workshop_levels_in(directory: &Path) -> Result<Vec<(u64, CustomLevel)>> {
    let mut levels = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Ok(item) = entry.file_name().to_string_lossy().parse::<u64>() else { continue };
        levels.push((item, read_workshop_level(directory, item)?));
    }
    levels.sort_by_key(|(item, _)| *item);
    Ok(levels)
}

#[cfg(test)]
mod tests {
    use super::{read_custom_level, workshop_levels_in};
    use crate::UnityRandom;

    const SAMPLE: &[u8] = include_bytes!("../tests/fixtures/custom-level.bin");

    fn close<const N: usize>(actual: [f32; N], expected: [f32; N]) -> bool {
        actual.into_iter().zip(expected).all(|(left, right)| (left - right).abs() < 1e-6)
    }

    #[test]
    fn a_level_saved_by_the_editor_reads_back() {
        let level = read_custom_level(SAMPLE).expect("the sample reads");
        assert!((level.map_size - 20.0).abs() < 1e-6);
        assert_eq!(level.theme, 0);
        assert_eq!(level.version.as_deref(), Some("sample"));
        assert_eq!(level.spawn_points.len(), 4);
        for (actual, expected) in level.spawn_points.iter().zip([[0.0, -3.0], [2.0, -3.0], [4.0, -3.0], [6.0, -3.0]]) {
            assert!(close(*actual, expected));
        }
        assert_eq!(level.objects.len(), 6);
        assert_eq!(level.weapons.len(), 3);
        let first = &level.objects[0];
        assert_eq!(first.object_id, "GROUND");
        assert!(close(first.position, [-4.0, -2.0]));
        assert!(close(first.rotation, [0.0, 0.0]));
        assert!(close(first.scale, [1.0, 1.0]));
        assert!(!first.has_mirror_object);
        assert_eq!(first.props_seed, 12345);
        assert_eq!(first.network_id, -1);
        let second = &level.objects[1];
        assert_eq!(second.object_id, "CRATE");
        assert!(close(second.position, [-2.5, -1.5]));
        assert!(close(second.rotation, [0.0, 15.0]));
        assert!((second.scale[0] - 1.1).abs() < 1e-6);
        let last = &level.objects[5];
        assert_eq!(last.object_id, "Weapon");
        assert!(close(last.position, [3.5, 0.5]));
        assert!(close(last.rotation, [0.0, 75.0]));
        assert_eq!(level.weapons[0].weapon_index, 0);
        assert!(close(level.weapons[0].position, [-2.0, 1.0]));
        assert_eq!(level.weapons[2].weapon_index, 2);
        assert!(close(level.weapons[2].position, [2.0, 1.0]));
    }

    #[test]
    fn unity_random_matches_the_game() {
        let cases = [
            (0, [26, 46, 52, 22, 21, 3, 2, 2]),
            (1, [74, 18, 66, 62, 70, 3, 1, 3]),
            (12345, [16, 56, 99, 70, 89, 2, 3, 2]),
            (-1, [4, 72, 31, 28, 46, 2, 3, 2]),
        ];
        for (seed, expected) in cases {
            let mut random = UnityRandom::new(seed);
            let mut actual = Vec::new();
            for _ in 0..5 {
                actual.push(random.range(0, 100));
            }
            for _ in 0..3 {
                actual.push(random.range(1, 4));
            }
            assert_eq!(actual, expected, "seed {seed}");
        }
    }

    #[test]
    fn workshop_folders_read_the_first_file() {
        let directory = std::env::temp_dir().join(format!("sf-workshop-{}", std::process::id()));
        let item = directory.join("42");
        std::fs::create_dir_all(&item).expect("item directory");
        std::fs::write(item.join("Level.bin"), SAMPLE).expect("level file");
        let levels = workshop_levels_in(&directory).expect("workshop levels");
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].0, 42);
        assert_eq!(levels[0].1.objects.len(), 6);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_truncated_level_fails_clearly() {
        let error = read_custom_level(&SAMPLE[..100]).expect_err("truncated input fails");
        assert!(error.to_string().contains("level file"), "{error}");
    }

    #[test]
    fn an_unknown_record_fails_clearly() {
        let mut bytes = SAMPLE.to_vec();
        bytes[0x26] = 99;
        let error = read_custom_level(&bytes).expect_err("unknown record fails");
        assert!(error.to_string().contains("unknown record type 99"), "{error}");
    }
}
