use std::collections::HashMap;
use std::path::Path;

use glam::{Mat4, Quat, Vec3};

use crate::extract::{Hierarchy, TreeReader, drop_by_index, prefabs};
use crate::model::{GameMap, Part, Source};
use crate::unity::{FormatError, GameFiles, Pointer, Result, fail};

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
    pub version: String,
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
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0, records: 0, nulls: 0, metadata: HashMap::new(), objects: HashMap::new() }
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
            1 => {
                if self.peek() == Some(6) {
                    self.record()
                } else {
                    Ok(Value::String(self.string()?))
                }
            }
            _ => self.record(),
        }
    }

    fn class(&mut self, tag: u8) -> Result<Value> {
        let object_id = self.i32()?;
        let name = self.string()?;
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
                        1 => Value::String(self.string()?),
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
                self.u8()?;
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
        version: as_string(field(values, "Version")?)?,
    })
}

pub(crate) fn euler(x: f32, y: f32, z: f32) -> [f32; 4] {
    const DEGREES: f32 = f32::from_bits(0x3c8e_fa35);
    let (x, y, z) = (x * DEGREES * 0.5, y * DEGREES * 0.5, z * DEGREES * 0.5);
    let (s1, c1) = x.sin_cos();
    let (s2, c2) = y.sin_cos();
    let (s3, c3) = z.sin_cos();
    [
        s1 * c2 * c3 + c1 * s2 * s3,
        c1 * s2 * c3 - s1 * c2 * s3,
        -(c1 * c2 * s3 + s1 * s2 * c3),
        c1 * c2 * c3 - s1 * s2 * s3,
    ]
}

fn apply_transform(hierarchy: &mut Hierarchy, position: [f32; 3], rotation: [f32; 4], scale: [f32; 3]) {
    for node in hierarchy.nodes.iter_mut().filter(|node| node.parent.is_none()) {
        node.transform.position = position;
        node.transform.rotation = rotation;
        node.transform.scale = scale;
    }
}

fn apply_position(hierarchy: &mut Hierarchy, position: [f32; 3]) {
    for node in hierarchy.nodes.iter_mut().filter(|node| node.parent.is_none()) {
        node.transform.position = position;
    }
}

fn find_prefab<'a>(prefabs: &'a [(String, Pointer)], id: &str) -> Result<&'a Pointer> {
    prefabs
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(id))
        .map(|(_, prefab)| prefab)
        .ok_or_else(|| FormatError(format!("no placeable object named {id}")))
}

struct UnityRandom {
    x: u32,
    y: u32,
    z: u32,
    w: u32,
}

impl UnityRandom {
    fn new(seed: i32) -> Self {
        const MT19937: u32 = 1_812_433_253;
        let x = seed as u32;
        let y = MT19937.wrapping_mul(x).wrapping_add(1);
        let z = MT19937.wrapping_mul(y).wrapping_add(1);
        let w = MT19937.wrapping_mul(z).wrapping_add(1);
        Self { x, y, z, w }
    }

    fn next(&mut self) -> u32 {
        let t = self.x ^ (self.x << 11);
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        self.w = self.w ^ (self.w >> 19) ^ t ^ (t >> 8);
        self.w
    }

    fn range(&mut self, min: i32, max: i32) -> i32 {
        if max - min == 0 {
            return min;
        }
        let r = i64::from(self.next());
        let min = i64::from(min);
        let max = i64::from(max);
        if max < min { (min - r % (max - min)) as i32 } else { (min + r % (max - min)) as i32 }
    }
}

fn local_transform(
    parent_position: [f32; 3],
    parent_rotation: [f32; 4],
    parent_scale: [f32; 3],
    world_position: [f32; 3],
    world_rotation: [f32; 4],
    world_scale: [f32; 3],
) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let parent = Mat4::from_scale_rotation_translation(
        Vec3::from(parent_scale),
        Quat::from_xyzw(parent_rotation[0], parent_rotation[1], parent_rotation[2], parent_rotation[3]),
        Vec3::from(parent_position),
    );
    let world = Mat4::from_scale_rotation_translation(
        Vec3::from(world_scale),
        Quat::from_xyzw(world_rotation[0], world_rotation[1], world_rotation[2], world_rotation[3]),
        Vec3::from(world_position),
    );
    let (scale, rotation, position) = (parent.inverse() * world).to_scale_rotation_translation();
    (position.to_array(), rotation.to_array(), scale.to_array())
}

pub(crate) struct CustomHierarchy {
    pub(crate) hierarchy: Hierarchy,
    pub(crate) spawnables: HashMap<String, u16>,
    pub(crate) networked: Vec<(usize, usize, i32)>,
}

fn add_vegetation(
    files: &GameFiles,
    combined: &mut Hierarchy,
    object_root: usize,
    parent: ([f32; 3], [f32; 4], [f32; 3]),
    vegetation: &[Pointer],
    object_position: [f32; 2],
    seed: i32,
) -> Result<()> {
    if vegetation.is_empty() {
        return Ok(());
    }
    let mut random = UnityRandom::new(seed);
    let count = random.range(1, 4);
    for _ in 0..count {
        let index = random.range(0, vegetation.len() as i32) as usize;
        let mut hierarchy = Hierarchy::prefab(files, &vegetation[index])?;
        let Some(root) = hierarchy.nodes.iter_mut().find(|node| node.parent.is_none()) else { continue };
        let (position, rotation, scale) = local_transform(
            parent.0,
            parent.1,
            parent.2,
            [1.0, object_position[0], object_position[1]],
            root.transform.rotation,
            root.transform.scale,
        );
        root.transform.position = position;
        root.transform.rotation = rotation;
        root.transform.scale = scale;
        root.object.active = true;
        let start = combined.nodes.len();
        combined.extend(hierarchy);
        for index in start..combined.nodes.len() {
            if combined.nodes[index].parent.is_none() {
                combined.nodes[index].parent = Some(object_root);
                combined.nodes[object_root].children.push(index);
            }
        }
    }
    Ok(())
}

pub(crate) fn custom_hierarchy(files: &GameFiles, level: &CustomLevel) -> Result<CustomHierarchy> {
    let main = Hierarchy::scene(files, "level0")?;
    let found = prefabs(files, &main)?;
    let spawnables: HashMap<String, u16> =
        found.spawnable.iter().enumerate().map(|(index, (name, _))| (name.clone(), index as u16)).collect();
    let mut combined = Hierarchy::default();
    let mut networked = Vec::new();
    for object in &level.objects {
        let prefab = find_prefab(&found.placeable, &object.object_id)?;
        let mut hierarchy = Hierarchy::prefab(files, prefab)?;
        apply_transform(
            &mut hierarchy,
            [0.0, object.position[0], object.position[1]],
            euler(object.rotation[0], object.rotation[1], 0.0),
            [1.0, object.scale[1], object.scale[0]],
        );
        let parent = hierarchy
            .nodes
            .iter()
            .find(|node| node.parent.is_none())
            .map(|node| (node.transform.position, node.transform.rotation, node.transform.scale));
        let start = combined.nodes.len();
        combined.extend(hierarchy);
        if object.network_id >= 0 {
            networked.push((start, combined.nodes.len(), object.network_id));
        }
        if object.props_seed != i32::MIN {
            let theme = usize::try_from(level.theme)
                .ok()
                .and_then(|index| found.themes.get(index))
                .ok_or_else(|| FormatError(format!("theme {} does not exist", level.theme)))?;
            if let Some(parent) = parent {
                add_vegetation(files, &mut combined, start, parent, &theme.1, object.position, object.props_seed)?;
            }
        }
    }
    for weapon in &level.weapons {
        let prefab = drop_by_index(files, &found.character, weapon.weapon_index)?
            .ok_or_else(|| FormatError(format!("weapon index {} has no drop", weapon.weapon_index)))?;
        let mut hierarchy = Hierarchy::prefab(files, &prefab)?;
        apply_position(&mut hierarchy, [0.0, weapon.position[0], weapon.position[1]]);
        let start = combined.nodes.len();
        combined.extend(hierarchy);
        if weapon.network_id >= 0 {
            networked.push((start, combined.nodes.len(), weapon.network_id));
        }
    }
    Ok(CustomHierarchy { hierarchy: combined, spawnables, networked })
}

pub fn custom_map_with_source(files: &GameFiles, level: &CustomLevel, name: &str, source: Source) -> Result<GameMap> {
    let custom = custom_hierarchy(files, level)?;
    let mut reader = TreeReader::new(files, &custom.spawnables);
    reader.keep_all = true;
    let mut tree = reader.tree(name, &custom.hierarchy)?;
    for (start, end, network_id) in custom.networked {
        let index = u16::try_from(network_id)
            .map_err(|_| FormatError(format!("network id {network_id} does not fit in a synced index")))?;
        for node in &mut tree.nodes[start..end] {
            for part in &mut node.parts {
                if let Part::Synced(synced) = part {
                    synced.index = index;
                }
            }
        }
    }
    let spawn_points = level.spawn_points.iter().map(|[x, y]| [-1.0, *y, *x]).collect();
    Ok(GameMap {
        scene: 0,
        name: name.to_owned(),
        world: "Custom".to_owned(),
        spawn_points,
        no_weapon_drops: false,
        extra_weapon_delay: 0.0,
        tree,
        source: Some(source),
    })
}

pub fn custom_map(files: &GameFiles, level: &CustomLevel, name: &str) -> Result<GameMap> {
    custom_map_with_source(files, level, name, Source::Folder(name.to_owned()))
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
    use std::path::Path;

    use super::{UnityRandom, custom_map, custom_map_with_source, euler, read_custom_level, workshop_levels_in};
    use crate::draw::Art;
    use crate::model::Node;
    use crate::model::Source;
    use crate::unity::GameFiles;

    const SAMPLE: &[u8] = include_bytes!("../tests/fixtures/custom-level.bin");

    fn at(nodes: &[Node], position: [f32; 3]) -> bool {
        nodes.iter().any(|node| node.position.iter().zip(position).all(|(left, right)| (left - right).abs() < 1e-6))
    }

    fn close<const N: usize>(actual: [f32; N], expected: [f32; N]) -> bool {
        actual.into_iter().zip(expected).all(|(left, right)| (left - right).abs() < 1e-6)
    }

    #[test]
    fn a_level_saved_by_the_editor_reads_back() {
        let level = read_custom_level(SAMPLE).expect("the sample reads");
        assert!((level.map_size - 20.0).abs() < 1e-6);
        assert_eq!(level.theme, 0);
        assert_eq!(level.version, "sample");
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
    fn a_custom_level_builds_from_the_installed_game() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let level = read_custom_level(SAMPLE).expect("the sample reads");
        let map = custom_map(&files, &level, "sample").expect("the custom map builds");
        let mut without_vegetation = level.clone();
        without_vegetation.objects[0].props_seed = i32::MIN;
        let plain = custom_map(&files, &without_vegetation, "sample").expect("the plain map builds");
        assert!(map.tree.nodes.len() > plain.tree.nodes.len(), "the seeded object adds vegetation");
        assert_eq!(map.spawn_points.len(), 4);
        for (actual, expected) in
            map.spawn_points.iter().zip([[-1.0, -3.0, 0.0], [-1.0, -3.0, 2.0], [-1.0, -3.0, 4.0], [-1.0, -3.0, 6.0]])
        {
            assert!(close(*actual, expected));
        }
        assert!(at(&map.tree.nodes, [0.0, -4.0, -2.0]));
        assert!(at(&map.tree.nodes, [0.0, -2.0, 1.0]));
        assert!(map.tree.nodes.len() > level.objects.len() + level.weapons.len());
    }

    #[test]
    fn a_custom_level_draws_from_the_installed_game() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let mut art = Art::open(Path::new(&data)).expect("game art");
        let level = read_custom_level(SAMPLE).expect("the sample reads");
        let scene = art.custom_scene(&level).expect("the custom scene draws");
        assert!(!scene.nodes.is_empty());
        assert_eq!(scene.spawn_points.len(), 4);
        for (actual, expected) in
            scene.spawn_points.iter().zip([[-1.0, -3.0, 0.0], [-1.0, -3.0, 2.0], [-1.0, -3.0, 4.0], [-1.0, -3.0, 6.0]])
        {
            assert!(close(*actual, expected));
        }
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
    fn euler_matches_unity() {
        let cases = [
            ((0.0, 0.0), [0.0, 0.0, 0.0, 1.0]),
            ((0.0, 15.0), [0.0, 0.130_526_2, 0.0, 0.991_444_9]),
            ((10.0, 20.0), [0.085_831_64, 0.172_987_4, -0.015_134_44, 0.981_060_3]),
            ((45.0, 30.0), [0.369_643_8, 0.239_117_6, -0.099_045_77, 0.892_399_1]),
            ((90.0, 90.0), [0.5, 0.5, -0.5, 0.5]),
        ];
        for ((x, y), expected) in cases {
            let actual = euler(x, y, 0.0);
            for (actual, expected) in actual.into_iter().zip(expected) {
                assert!((actual - expected).abs() < 1e-6, "euler({x}, {y}) gave {actual}, expected {expected}");
            }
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
    fn workshop_source_is_kept() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let level = read_custom_level(SAMPLE).expect("the sample reads");
        let map = custom_map_with_source(&files, &level, "42", Source::Workshop(42)).expect("the map builds");
        assert_eq!(map.source, Some(Source::Workshop(42)));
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
