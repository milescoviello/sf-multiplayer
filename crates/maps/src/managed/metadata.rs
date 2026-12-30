use std::collections::HashSet;

use crate::unity::{Reader, Result, fail};

const TABLES: usize = 45;
const SERIALIZE_FIELD: &str = "SerializeField";

pub const TYPE_REF: usize = 1;
pub const TYPE_DEF: usize = 2;
pub const FIELD: usize = 4;
pub const METHOD_DEF: usize = 6;
pub const MEMBER_REF: usize = 10;
pub const CUSTOM_ATTRIBUTE: usize = 12;
pub const TYPE_SPEC: usize = 27;
const ASSEMBLY_REF: usize = 35;
const NESTED_CLASS: usize = 41;
pub const METHOD_SPEC: usize = 43;

#[derive(Clone, Copy)]
enum Column {
    U16,
    U32,
    Text,
    Guid,
    Blob,
    Row(usize),
    Coded(&'static [usize]),
}

use Column::{Blob, Coded, Guid, Row, Text, U16, U32};

const NONE: usize = usize::MAX;
const TYPE_DEF_OR_REF: &[usize] = &[TYPE_DEF, TYPE_REF, TYPE_SPEC];
const HAS_CONSTANT: &[usize] = &[FIELD, 8, 23];
pub const HAS_ATTRIBUTE: &[usize] =
    &[6, FIELD, TYPE_REF, TYPE_DEF, 8, 9, 10, 0, 14, 23, 20, 17, 26, TYPE_SPEC, 32, 35, 38, 39, 40, 42, 44, 43];
pub const MEMBER_PARENT: &[usize] = &[TYPE_DEF, TYPE_REF, 26, 6, TYPE_SPEC];
pub const METHOD_DEF_OR_REF: &[usize] = &[6, MEMBER_REF];
const IMPLEMENTATION: &[usize] = &[38, ASSEMBLY_REF, 39];
pub const ATTRIBUTE_TYPE: &[usize] = &[NONE, NONE, 6, MEMBER_REF, NONE];
const RESOLUTION_SCOPE: &[usize] = &[0, 26, ASSEMBLY_REF, TYPE_REF];

fn columns(table: usize) -> &'static [Column] {
    match table {
        0 => &[U16, Text, Guid, Guid, Guid],
        TYPE_REF => &[Coded(RESOLUTION_SCOPE), Text, Text],
        TYPE_DEF => &[U32, Text, Text, Coded(TYPE_DEF_OR_REF), Row(FIELD), Row(6)],
        3 => &[Row(FIELD)],
        FIELD => &[U16, Text, Blob],
        5 => &[Row(6)],
        METHOD_DEF => &[U32, U16, U16, Text, Blob, Row(8)],
        7 => &[Row(8)],
        8 => &[U16, U16, Text],
        9 => &[Row(TYPE_DEF), Coded(TYPE_DEF_OR_REF)],
        MEMBER_REF => &[Coded(MEMBER_PARENT), Text, Blob],
        11 => &[U16, Coded(HAS_CONSTANT), Blob],
        CUSTOM_ATTRIBUTE => &[Coded(HAS_ATTRIBUTE), Coded(ATTRIBUTE_TYPE), Blob],
        13 => &[Coded(&[FIELD, 8]), Blob],
        14 => &[U16, Coded(&[TYPE_DEF, 6, 32]), Blob],
        15 => &[U16, U32, Row(TYPE_DEF)],
        16 => &[U32, Row(FIELD)],
        17 | TYPE_SPEC => &[Blob],
        18 => &[Row(TYPE_DEF), Row(20)],
        19 => &[Row(20)],
        20 => &[U16, Text, Coded(TYPE_DEF_OR_REF)],
        21 => &[Row(TYPE_DEF), Row(23)],
        22 => &[Row(23)],
        23 => &[U16, Text, Blob],
        24 => &[U16, Row(6), Coded(&[20, 23])],
        25 => &[Row(TYPE_DEF), Coded(METHOD_DEF_OR_REF), Coded(METHOD_DEF_OR_REF)],
        26 => &[Text],
        28 => &[U16, Coded(&[FIELD, 6]), Text, Row(26)],
        29 => &[U32, Row(FIELD)],
        32 => &[U32, U16, U16, U16, U16, U32, Blob, Text, Text],
        33 => &[U32],
        34 => &[U32, U32, U32],
        ASSEMBLY_REF => &[U16, U16, U16, U16, U32, Blob, Text, Text, Blob],
        36 => &[U32, Row(ASSEMBLY_REF)],
        37 => &[U32, U32, U32, Row(ASSEMBLY_REF)],
        38 => &[U32, Text, Blob],
        39 => &[U32, U32, Text, Text, Coded(IMPLEMENTATION)],
        40 => &[U32, U32, Text, Coded(IMPLEMENTATION)],
        NESTED_CLASS => &[Row(TYPE_DEF), Row(TYPE_DEF)],
        42 => &[U16, U16, Coded(&[TYPE_DEF, 6]), Text],
        METHOD_SPEC => &[Coded(METHOD_DEF_OR_REF), Blob],
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Token {
    pub table: usize,
    pub row_from_one: usize,
}

pub struct Field {
    pub flags: u16,
    pub name: String,
    pub signature: Vec<u8>,
    pub marked_for_saving: bool,
}

pub struct TypeDef {
    pub flags: u32,
    pub name: String,
    pub namespace: String,
    pub base: Option<Token>,
    pub fields: Vec<Field>,
    pub outer: Option<usize>,
}

pub struct TypeRef {
    pub name: String,
    pub namespace: String,
    pub scope: Token,
}

pub struct Assembly {
    pub types: Vec<TypeDef>,
    pub references: Vec<TypeRef>,
    pub specs: Vec<Vec<u8>>,
    pub assemblies: Vec<String>,
}

pub struct Heaps<'a> {
    strings: &'a [u8],
    blobs: &'a [u8],
}

pub struct Tables<'a> {
    pub heaps: Heaps<'a>,
    pub rows: [usize; TABLES],
    starts: [usize; TABLES],
    data: &'a [u8],
    wide_heaps: [bool; 3],
}

fn u16_at(bytes: &[u8], at: usize) -> Result<usize> {
    Reader::new(bytes.get(at..).unwrap_or_default()).u16().map(usize::from)
}

fn u32_at(bytes: &[u8], at: usize) -> Result<usize> {
    Reader::new(bytes.get(at..).unwrap_or_default()).u32().map(|value| value as usize)
}

fn part(bytes: &[u8], start: usize, size: usize) -> Result<&[u8]> {
    bytes.get(start..start + size).map_or_else(|| fail("the assembly is cut off"), Ok)
}

fn header(file: &[u8]) -> Result<usize> {
    let header = u32_at(file, 0x3c)?;
    if file.get(header..header + 4) != Some(b"PE\0\0") {
        return fail("not a Windows library");
    }
    Ok(header)
}

pub fn address_to_offset(file: &[u8], address: usize) -> Result<usize> {
    let header = header(file)?;
    let table = header + 24 + u16_at(file, header + 20)?;
    for section in 0..u16_at(file, header + 6)? {
        let at = table + section * 40;
        let (size, start, raw) = (u32_at(file, at + 16)?, u32_at(file, at + 12)?, u32_at(file, at + 20)?);
        if (start..start + size).contains(&address) {
            return Ok(raw + address - start);
        }
    }
    fail("an address outside every section")
}

pub fn metadata(file: &[u8]) -> Result<&[u8]> {
    const CLI_DIRECTORY: usize = 14;
    let optional = header(file)? + 24;
    let directories = optional + if u16_at(file, optional)? == 0x20b { 112 } else { 96 };
    let cli = address_to_offset(file, u32_at(file, directories + CLI_DIRECTORY * 8)?)?;
    let start = address_to_offset(file, u32_at(file, cli + 8)?)?;
    part(file, start, u32_at(file, cli + 12)?)
}

pub fn stream<'a>(metadata: &'a [u8], wanted: &str) -> Result<&'a [u8]> {
    let version = u32_at(metadata, 12)?;
    let mut data = Reader::new(metadata);
    data.bytes(16 + version + 2)?;
    for _ in 0..data.u16()? {
        let (start, size) = (data.u32()? as usize, data.u32()? as usize);
        let name = data.c_string()?;
        data.align();
        if name == wanted {
            return part(metadata, start, size);
        }
    }
    fail(format!("the assembly has no {wanted}"))
}

pub fn compressed(data: &mut Reader) -> Result<usize> {
    let first = usize::from(data.u8()?);
    Ok(match first {
        0..0x80 => first,
        0x80..0xc0 => (first & 0x3f) << 8 | usize::from(data.u8()?),
        _ => {
            let [a, b, c] = [data.u8()?, data.u8()?, data.u8()?].map(usize::from);
            (first & 0x1f) << 24 | a << 16 | b << 8 | c
        }
    })
}

impl Heaps<'_> {
    pub fn text(&self, at: usize) -> Result<String> {
        Reader::new(self.strings.get(at..).unwrap_or_default()).c_string()
    }

    fn blob(&self, at: usize) -> Result<Vec<u8>> {
        let mut data = Reader::new(self.blobs.get(at..).unwrap_or_default());
        let length = compressed(&mut data)?;
        data.bytes(length).map(<[u8]>::to_vec)
    }
}

fn tag_bits(tables: &[usize]) -> u32 {
    usize::BITS - (tables.len() - 1).leading_zeros()
}

impl<'a> Tables<'a> {
    pub fn open(metadata: &'a [u8]) -> Result<Self> {
        let of = |name: &str| stream(metadata, name);
        let (tables, strings, blobs) = (of("#~")?, of("#Strings")?, of("#Blob")?);
        let mut data = Reader::new(tables);
        data.bytes(6)?;
        let heap_sizes = data.u8()?;
        data.u8()?;
        let present = data.i64()? as u64;
        data.i64()?;
        let mut rows = [0; TABLES];
        for (table, count) in rows.iter_mut().enumerate() {
            if present >> table & 1 == 1 {
                *count = data.u32()? as usize;
            }
        }
        let rest = tables.len() - data.remaining();
        let mut found = Self {
            heaps: Heaps { strings, blobs },
            rows,
            starts: [0; TABLES],
            data: &tables[rest..],
            wide_heaps: [1, 2, 4].map(|bit| heap_sizes & bit != 0),
        };
        let mut start = 0;
        for table in 0..TABLES {
            found.starts[table] = start;
            start += found.rows[table] * columns(table).iter().map(|column| found.width(*column)).sum::<usize>();
        }
        Ok(found)
    }

    fn width(&self, column: Column) -> usize {
        let wide = match column {
            U16 => false,
            U32 => true,
            Text => self.wide_heaps[0],
            Guid => self.wide_heaps[1],
            Blob => self.wide_heaps[2],
            Row(table) => self.rows[table] > 0xffff,
            Coded(tables) => {
                let rows = tables.iter().filter_map(|table| self.rows.get(*table)).max().copied().unwrap_or_default();
                rows > 0xffff >> tag_bits(tables)
            }
        };
        if wide { 4 } else { 2 }
    }

    pub fn row<const N: usize>(&self, table: usize, row: usize) -> Result<[usize; N]> {
        let columns = columns(table);
        let size: usize = columns.iter().map(|column| self.width(*column)).sum();
        let mut at = self.starts[table] + row * size;
        let mut values = [0; N];
        for (value, column) in values.iter_mut().zip(columns) {
            let width = self.width(*column);
            *value = if width == 4 { u32_at(self.data, at)? } else { u16_at(self.data, at)? };
            at += width;
        }
        Ok(values)
    }

    fn fields(&self) -> Result<Vec<Field>> {
        let marked = self.marked_fields()?;
        (0..self.rows[FIELD])
            .map(|index| {
                let [flags, name, signature] = self.row(FIELD, index)?;
                Ok(Field {
                    flags: flags as u16,
                    name: self.heaps.text(name)?,
                    signature: self.heaps.blob(signature)?,
                    marked_for_saving: marked.contains(&(index + 1)),
                })
            })
            .collect()
    }

    fn marked_fields(&self) -> Result<HashSet<usize>> {
        let mut marked = HashSet::new();
        for index in 0..self.rows[CUSTOM_ATTRIBUTE] {
            let [owner, constructor, _] = self.row(CUSTOM_ATTRIBUTE, index)?;
            let Some(owner) = token(owner, HAS_ATTRIBUTE).filter(|owner| owner.table == FIELD) else { continue };
            let Some(member) = token(constructor, ATTRIBUTE_TYPE) else { continue };
            let class = if member.table == MEMBER_REF {
                let [class, _, _] = self.row(MEMBER_REF, member.row_from_one - 1)?;
                token(class, MEMBER_PARENT)
            } else {
                self.type_with_method(member.row_from_one)?
            };
            let Some(class) = class else { continue };
            let name = match class.table {
                TYPE_REF => self.row::<3>(TYPE_REF, class.row_from_one - 1)?[1],
                TYPE_DEF => self.row::<3>(TYPE_DEF, class.row_from_one - 1)?[1],
                _ => continue,
            };
            if self.heaps.text(name)? == SERIALIZE_FIELD {
                marked.insert(owner.row_from_one);
            }
        }
        Ok(marked)
    }

    fn type_with_method(&self, method: usize) -> Result<Option<Token>> {
        for index in (0..self.rows[TYPE_DEF]).rev() {
            let [.., first] = self.row::<6>(TYPE_DEF, index)?;
            if first <= method {
                return Ok(Some(Token { table: TYPE_DEF, row_from_one: index + 1 }));
            }
        }
        Ok(None)
    }
}

pub fn token(coded: usize, tables: &[usize]) -> Option<Token> {
    let bits = tag_bits(tables);
    let table = *tables.get(coded & ((1 << bits) - 1))?;
    let row = coded >> bits;
    (table != NONE && row > 0).then_some(Token { table, row_from_one: row })
}

pub fn type_token(coded: usize) -> Option<Token> {
    token(coded, TYPE_DEF_OR_REF)
}

impl Assembly {
    pub fn parse(file: &[u8]) -> Result<Self> {
        let tables = Tables::open(metadata(file)?)?;
        let mut fields = tables.fields()?.into_iter();
        let count = tables.rows[TYPE_DEF];
        let mut types = Vec::with_capacity(count);
        for index in 0..count {
            let [flags, name, namespace, base, first, _] = tables.row(TYPE_DEF, index)?;
            let end = if index + 1 < count { tables.row::<5>(TYPE_DEF, index + 1)?[4] } else { tables.rows[FIELD] + 1 };
            types.push(TypeDef {
                flags: flags as u32,
                name: tables.heaps.text(name)?,
                namespace: tables.heaps.text(namespace)?,
                base: type_token(base),
                fields: fields.by_ref().take(end - first).collect(),
                outer: None,
            });
        }
        for index in 0..tables.rows[NESTED_CLASS] {
            let [inner, outer] = tables.row(NESTED_CLASS, index)?;
            types[inner - 1].outer = Some(outer - 1);
        }
        let references = (0..tables.rows[TYPE_REF])
            .map(|index| {
                let [scope, name, namespace] = tables.row(TYPE_REF, index)?;
                let Some(scope) = token(scope, RESOLUTION_SCOPE) else { return fail("a type from nowhere") };
                Ok(TypeRef { name: tables.heaps.text(name)?, namespace: tables.heaps.text(namespace)?, scope })
            })
            .collect::<Result<_>>()?;
        let specs = (0..tables.rows[TYPE_SPEC])
            .map(|index| tables.heaps.blob(tables.row::<1>(TYPE_SPEC, index)?[0]))
            .collect::<Result<_>>()?;
        let assemblies = (0..tables.rows[ASSEMBLY_REF])
            .map(|index| tables.heaps.text(tables.row::<7>(ASSEMBLY_REF, index)?[6]))
            .collect::<Result<_>>()?;
        Ok(Self { types, references, specs, assemblies })
    }
}
