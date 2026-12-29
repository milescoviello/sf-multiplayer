use std::rc::Rc;

use super::layout::{Kind, Layout};
use crate::extract::scripts;
use crate::model::Curve;
use crate::unity::{FormatError, LocalPointer, Reader, Result, fail};

#[derive(Clone, Debug)]
pub enum Value {
    Flag(bool),
    Integer(i64),
    Number(f32),
    LongNumber(f64),
    Text(String),
    Reference(LocalPointer),
    Part(Option<usize>),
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
            Value::Number(value) => Ok(value.clamp(f32::MIN, f32::MAX)),
            other => fail(format!("{name} is {other:?}, not a number")),
        }
    }

    pub fn text(&self, name: &str) -> Result<&str> {
        match self.get(name)? {
            Value::Text(value) => Ok(value),
            other => fail(format!("{name} is {other:?}, not a text")),
        }
    }

    pub fn flag(&self, name: &str) -> Result<bool> {
        match self.get(name)? {
            Value::Flag(value) => Ok(*value),
            other => fail(format!("{name} is {other:?}, not a flag")),
        }
    }

    pub fn vector<const N: usize>(&self, name: &str) -> Result<[f32; N]> {
        let Value::Floats(values) = self.get(name)? else { return fail(format!("{name} is not a vector")) };
        values.as_slice().try_into().map_err(|_| FormatError(format!("{name} has {} parts, not {N}", values.len())))
    }

    pub fn integer(&self, name: &str) -> Result<i64> {
        match self.get(name)? {
            Value::Integer(value) => Ok(*value),
            other => fail(format!("{name} is {other:?}, not an integer")),
        }
    }

    pub fn part(&self, name: &str) -> Result<Option<usize>> {
        match self.get(name)? {
            Value::Part(value) => Ok(*value),
            other => fail(format!("{name} is {other:?}, not a part")),
        }
    }

    pub fn parts(&self, name: &str) -> Result<Vec<Option<usize>>> {
        match self.get(name)? {
            Value::List(values) => values
                .iter()
                .map(|value| match value {
                    Value::Part(value) => Ok(*value),
                    other => fail(format!("{name} holds {other:?}, not a part")),
                })
                .collect(),
            other => fail(format!("{name} is {other:?}, not a list")),
        }
    }

    pub(crate) fn resolved(mut self, resolve: &impl Fn(LocalPointer) -> Option<usize>) -> Self {
        for (_, value) in &mut self.fields {
            *value = std::mem::replace(value, Value::Flag(false)).resolved(resolve);
        }
        self
    }

    pub fn curve(&self, name: &str) -> Result<&Curve> {
        match self.get(name)? {
            Value::Curve(value) => Ok(value),
            other => fail(format!("{name} is {other:?}, not a curve")),
        }
    }
}

impl Value {
    fn resolved(self, resolve: &impl Fn(LocalPointer) -> Option<usize>) -> Self {
        match self {
            Self::Reference(target) => Self::Part(resolve(target)),
            Self::List(values) => Self::List(values.into_iter().map(|value| value.resolved(resolve)).collect()),
            Self::Record(record) => Self::Record(record.resolved(resolve)),
            other => other,
        }
    }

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
