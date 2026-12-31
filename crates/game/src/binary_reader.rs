use sf_physics::math::{Vec3, vec3};
use sf_protocol::wire::Reader;

use crate::callback::Thrown;

pub struct BinaryReader<'a>(Reader<'a>);

impl<'a> BinaryReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self(Reader::new(data))
    }

    pub fn u8(&mut self) -> Result<u8, Thrown> {
        self.0.u8().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn i8(&mut self) -> Result<i8, Thrown> {
        self.0.i8().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn u16(&mut self) -> Result<u16, Thrown> {
        self.0.u16().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn i16(&mut self) -> Result<i16, Thrown> {
        self.0.i16().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn u32(&mut self) -> Result<u32, Thrown> {
        self.0.u32().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn i32(&mut self) -> Result<i32, Thrown> {
        self.0.array().map(i32::from_le_bytes).ok_or(Thrown::EndOfTheMessage)
    }

    pub fn u64(&mut self) -> Result<u64, Thrown> {
        self.0.u64().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn f32(&mut self) -> Result<f32, Thrown> {
        self.0.f32().ok_or(Thrown::EndOfTheMessage)
    }

    pub fn vector(&mut self) -> Result<Vec3, Thrown> {
        Ok(vec3(self.f32()?, self.f32()?, self.f32()?))
    }

    pub fn up_to(&mut self, count: usize) -> &'a [u8] {
        let count = count.min(self.0.rest().len());
        self.0.bytes(count).unwrap_or_default()
    }

    pub fn maps(&mut self) -> Result<Vec<u64>, Thrown> {
        (0..self.u16()?).map(|_| self.u64()).collect()
    }

    pub fn rest(&self) -> &'a [u8] {
        self.0.rest()
    }
}
