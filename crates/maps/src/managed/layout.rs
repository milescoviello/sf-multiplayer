use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::metadata::{Assembly, Field, TYPE_DEF, TYPE_REF, Token, compressed, type_token};
use crate::unity::{Reader, Result, fail};

const DEEPEST: usize = 7;

#[derive(Clone, Debug)]
pub enum Kind {
    Flag,
    Integer { bytes: u8, signed: bool },
    Number,
    LongNumber,
    Text,
    Reference,
    Floats(usize),
    Integers(usize),
    Curve,
    Gradient,
    List(Box<Kind>),
    Record(Rc<Layout>),
}

#[derive(Debug, Default)]
pub struct Layout {
    pub fields: Vec<(Rc<str>, Kind)>,
}

#[derive(Clone)]
struct Class {
    assembly: Rc<Assembly>,
    index: usize,
}

pub struct Layouts {
    folder: PathBuf,
    assemblies: RefCell<HashMap<String, Rc<Assembly>>>,
    known: RefCell<HashMap<(String, String), Rc<Layout>>>,
}

enum Shape {
    Plain(Kind),
    Class(Class),
    List(Box<Shape>),
    NotSaved,
}

impl Class {
    fn full_name(&self) -> String {
        let class = &self.assembly.types[self.index];
        match class.outer {
            Some(outer) => {
                format!("{}/{}", Self { assembly: self.assembly.clone(), index: outer }.full_name(), class.name)
            }
            None if class.namespace.is_empty() => class.name.clone(),
            None => format!("{}.{}", class.namespace, class.name),
        }
    }

    fn is_serializable(&self) -> bool {
        const SERIALIZABLE: u32 = 0x2000;
        const ABSTRACT: u32 = 0x80;
        self.assembly.types[self.index].flags & (SERIALIZABLE | ABSTRACT) == SERIALIZABLE
    }
}

fn is_saved(field: &Field) -> bool {
    const ACCESS: u16 = 7;
    const PUBLIC: u16 = 6;
    const STATIC_READONLY_CONST_OR_NOT_SERIALIZED: u16 = 0x10 | 0x20 | 0x40 | 0x80;
    field.flags & STATIC_READONLY_CONST_OR_NOT_SERIALIZED == 0
        && (field.flags & ACCESS == PUBLIC || field.marked_for_saving)
}

fn engine_kind(name: &str) -> Option<Kind> {
    Some(match name {
        "UnityEngine.Vector2" => Kind::Floats(2),
        "UnityEngine.Vector3" => Kind::Floats(3),
        "UnityEngine.Vector4" | "UnityEngine.Quaternion" | "UnityEngine.Color" | "UnityEngine.Rect" => Kind::Floats(4),
        "UnityEngine.Bounds" => Kind::Floats(6),
        "UnityEngine.Matrix4x4" => Kind::Floats(16),
        "UnityEngine.RectOffset" => Kind::Integers(4),
        "UnityEngine.Color32" | "UnityEngine.LayerMask" => Kind::Integer { bytes: 4, signed: false },
        "UnityEngine.AnimationCurve" => Kind::Curve,
        "UnityEngine.Gradient" => Kind::Gradient,
        _ => return None,
    })
}

impl Layouts {
    pub fn new(folder: &Path) -> Self {
        Self { folder: folder.to_owned(), assemblies: RefCell::default(), known: RefCell::default() }
    }

    pub fn of_script(&self, assembly: &str, class: &str) -> Result<Rc<Layout>> {
        let key = (assembly.to_owned(), class.to_owned());
        if let Some(layout) = self.known.borrow().get(&key) {
            return Ok(layout.clone());
        }
        let Some(found) = self.class_named(assembly, class)? else {
            return fail(format!("no class {class} in {assembly}"));
        };
        let layout = Rc::new(self.layout(&found, 0)?);
        self.known.borrow_mut().insert(key, layout.clone());
        Ok(layout)
    }

    fn assembly(&self, name: &str) -> Result<Rc<Assembly>> {
        let name = name.trim_end_matches(".dll");
        if let Some(assembly) = self.assemblies.borrow().get(name) {
            return Ok(assembly.clone());
        }
        let assembly = Rc::new(Assembly::parse(&std::fs::read(self.folder.join(format!("{name}.dll")))?)?);
        self.assemblies.borrow_mut().insert(name.to_owned(), assembly.clone());
        Ok(assembly)
    }

    fn class_named(&self, assembly: &str, full_name: &str) -> Result<Option<Class>> {
        let assembly = self.assembly(assembly)?;
        let index = (0..assembly.types.len())
            .find(|index| Class { assembly: assembly.clone(), index: *index }.full_name() == full_name);
        Ok(index.map(|index| Class { assembly, index }))
    }

    fn resolve(&self, from: &Rc<Assembly>, token: Token) -> Result<Option<Class>> {
        match token.table {
            TYPE_DEF => Ok(Some(Class { assembly: from.clone(), index: token.row_from_one - 1 })),
            TYPE_REF => {
                let (assembly, name) = Self::referenced(from, token.row_from_one - 1)?;
                self.class_named(&assembly, &name)
            }
            _ => {
                let mut signature = Reader::new(&from.specs[token.row_from_one - 1]);
                signature.bytes(2)?;
                type_token(compressed(&mut signature)?).map_or(Ok(None), |generic| self.resolve(from, generic))
            }
        }
    }

    fn referenced(from: &Rc<Assembly>, index: usize) -> Result<(String, String)> {
        let reference = &from.references[index];
        if reference.scope.table == TYPE_REF {
            let (assembly, outer) = Self::referenced(from, reference.scope.row_from_one - 1)?;
            return Ok((assembly, format!("{outer}/{}", reference.name)));
        }
        let Some(assembly) = from.assemblies.get(reference.scope.row_from_one - 1) else {
            return fail(format!("{} comes from no known library", reference.name));
        };
        let dot = if reference.namespace.is_empty() { "" } else { "." };
        Ok((assembly.clone(), format!("{}{dot}{}", reference.namespace, reference.name)))
    }

    fn base(&self, class: &Class) -> Result<Option<Class>> {
        match class.assembly.types[class.index].base {
            Some(base) => self.resolve(&class.assembly, base),
            None => Ok(None),
        }
    }

    fn derives_from(&self, class: &Class, name: &str) -> Result<bool> {
        let mut next = Some(class.clone());
        while let Some(class) = next {
            if class.full_name() == name {
                return Ok(true);
            }
            next = self.base(&class)?;
        }
        Ok(false)
    }

    fn layout(&self, class: &Class, depth: usize) -> Result<Layout> {
        let mut layout = match self.base(class)? {
            Some(base) => self.layout(&base, depth)?,
            None => Layout::default(),
        };
        if class.full_name() == "UnityEngine.Object" {
            return Ok(layout);
        }
        for field in class.assembly.types[class.index].fields.iter().filter(|field| is_saved(field)) {
            let mut signature = Reader::new(&field.signature);
            signature.u8()?;
            let shape = self.shape(&class.assembly, &mut signature)?;
            if let Some(kind) = self.kind(shape, depth)? {
                layout.fields.push((field.name.as_str().into(), kind));
            }
        }
        Ok(layout)
    }

    fn shape(&self, from: &Rc<Assembly>, signature: &mut Reader) -> Result<Shape> {
        let integer = |bytes, signed| Ok(Shape::Plain(Kind::Integer { bytes, signed }));
        match signature.u8()? {
            0x02 => Ok(Shape::Plain(Kind::Flag)),
            0x03 | 0x07 => integer(2, false),
            0x04 => integer(1, true),
            0x05 => integer(1, false),
            0x06 => integer(2, true),
            0x08 => integer(4, true),
            0x09 => integer(4, false),
            0x0a => integer(8, true),
            0x0b => integer(8, false),
            0x0c => Ok(Shape::Plain(Kind::Number)),
            0x0d => Ok(Shape::Plain(Kind::LongNumber)),
            0x0e => Ok(Shape::Plain(Kind::Text)),
            0x11 | 0x12 => {
                let Some(token) = type_token(compressed(signature)?) else { return Ok(Shape::NotSaved) };
                Ok(self.resolve(from, token)?.map_or(Shape::NotSaved, Shape::Class))
            }
            0x15 => {
                signature.u8()?;
                let Some(token) = type_token(compressed(signature)?) else { return Ok(Shape::NotSaved) };
                compressed(signature)?;
                let is_list = token.table == TYPE_REF
                    && Self::referenced(from, token.row_from_one - 1)?.1 == "System.Collections.Generic.List`1";
                if is_list { Ok(Shape::List(Box::new(self.shape(from, signature)?))) } else { Ok(Shape::NotSaved) }
            }
            0x1d => Ok(Shape::List(Box::new(self.shape(from, signature)?))),
            _ => Ok(Shape::NotSaved),
        }
    }

    fn kind(&self, shape: Shape, depth: usize) -> Result<Option<Kind>> {
        match shape {
            Shape::Plain(kind) => Ok(Some(kind)),
            Shape::NotSaved => Ok(None),
            Shape::List(inner) if matches!(*inner, Shape::List(_)) => Ok(None),
            Shape::List(inner) => Ok(self.kind(*inner, depth)?.map(|kind| Kind::List(Box::new(kind)))),
            Shape::Class(class) => self.class_kind(&class, depth),
        }
    }

    fn class_kind(&self, class: &Class, depth: usize) -> Result<Option<Kind>> {
        let name = class.full_name();
        if let Some(kind) = engine_kind(&name) {
            return Ok(Some(kind));
        }
        if self.derives_from(class, "UnityEngine.Object")? {
            return Ok(Some(Kind::Reference));
        }
        if self.derives_from(class, "System.Enum")? {
            let value = class.assembly.types[class.index].fields.iter().find(|field| field.name == "value__");
            let Some(value) = value else { return fail(format!("{name} has no value")) };
            let mut signature = Reader::new(&value.signature);
            signature.u8()?;
            return self.kind(self.shape(&class.assembly, &mut signature)?, depth);
        }
        if !class.is_serializable() || name.starts_with("System.") || depth == DEEPEST {
            return Ok(None);
        }
        Ok(Some(Kind::Record(Rc::new(self.layout(class, depth + 1)?))))
    }
}
