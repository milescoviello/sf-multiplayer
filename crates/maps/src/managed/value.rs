use std::rc::Rc;

use super::layout::{Kind, Layout};
use crate::extract::scripts;
use crate::model::Curve;
use crate::unity::{LocalPointer, Reader, Result, fail};

#[derive(Clone, Debug)]
pub enum Value {
    Flag(bool),
    Integer(i64),
    Number(f32),
    LongNumber(f64),
    Text(String),
    Reference(LocalPointer),
    Floats(Vec<f32>),
    Integers(Vec<i32>),
    Curve(Curve),
    Gradient(Vec<u8>),
    List(Vec<Value>),
    Record(Record),
}

#[derive(Clone, Debug, Default)]
pub struct Record {
    pub fields: Vec<(Rc<str>, Value)>,
}

const GRADIENT_BYTES: usize = 8 * 4 + 8 * 2 + 8 * 2 + 4 + 2;

impl Record {
    pub fn read(data: &mut Reader, layout: &Layout) -> Result<Self> {
        let fields = layout
            .fields
            .iter()
            .map(|(name, kind)| Ok((name.clone(), Value::read(data, kind, true)?)))
            .collect::<Result<_>>()?;
        Ok(Self { fields })
    }

    pub fn get(&self, name: &str) -> Result<&Value> {
        let found = self.fields.iter().find(|(field, _)| &**field == name);
        found.map_or_else(|| fail(format!("no setting named {name}")), |(_, value)| Ok(value))
    }

    pub fn number(&self, name: &str) -> Result<f32> {
        match self.get(name)? {
            Value::Number(value) => Ok(*value),
            other => fail(format!("{name} is {other:?}, not a number")),
        }
    }

    pub fn flag(&self, name: &str) -> Result<bool> {
        match self.get(name)? {
            Value::Flag(value) => Ok(*value),
            other => fail(format!("{name} is {other:?}, not a flag")),
        }
    }

    pub fn integer(&self, name: &str) -> Result<i64> {
        match self.get(name)? {
            Value::Integer(value) => Ok(*value),
            other => fail(format!("{name} is {other:?}, not an integer")),
        }
    }
}

impl Value {
    fn read(data: &mut Reader, kind: &Kind, alone: bool) -> Result<Self> {
        let value = match kind {
            Kind::Flag => Self::Flag(data.flag()?),
            Kind::Integer { bytes: 1, signed } => {
                let byte = data.u8()?;
                Self::Integer(if *signed { i64::from(byte as i8) } else { i64::from(byte) })
            }
            Kind::Integer { bytes: 2, signed } => {
                Self::Integer(if *signed { i64::from(data.i16()?) } else { i64::from(data.u16()?) })
            }
            Kind::Integer { bytes: 4, signed } => {
                Self::Integer(if *signed { i64::from(data.i32()?) } else { i64::from(data.u32()?) })
            }
            Kind::Integer { .. } => Self::Integer(data.i64()?),
            Kind::Number => Self::Number(data.f32()?),
            Kind::LongNumber => Self::LongNumber(f64::from_bits(data.i64()? as u64)),
            Kind::Text => Self::Text(data.string()?),
            Kind::Reference => Self::Reference(data.pointer()?),
            Kind::Floats(count) => Self::Floats((0..*count).map(|_| data.f32()).collect::<Result<_>>()?),
            Kind::Integers(count) => Self::Integers((0..*count).map(|_| data.i32()).collect::<Result<_>>()?),
            Kind::Curve => Self::Curve(scripts::curve(data)?),
            Kind::Gradient => Self::Gradient(data.bytes(GRADIENT_BYTES)?.to_vec()),
            Kind::List(inner) => Self::List(data.list(|data| Self::read(data, inner, false))?),
            Kind::Record(layout) => Self::Record(Record::read(data, layout)?),
        };
        if alone {
            data.align();
        }
        Ok(value)
    }
}
