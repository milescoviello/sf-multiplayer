use std::fmt;

#[derive(Debug)]
pub struct FormatError(pub String);

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

impl From<std::io::Error> for FormatError {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, FormatError>;

pub fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(FormatError(message.into()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct LocalPointer {
    pub file: i32,
    pub path: i64,
}

impl LocalPointer {
    pub fn is_null(self) -> bool {
        self.path == 0
    }
}

#[derive(Clone)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    pub fn bytes(&mut self, count: usize) -> Result<&'a [u8]> {
        let Some(taken) = self.bytes.get(self.at..self.at.saturating_add(count)) else {
            return fail(format!("{count} bytes wanted at {}, {} left", self.at, self.remaining()));
        };
        self.at += count;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.bytes(N)?.try_into().expect("bytes() returned N bytes"))
    }

    pub fn align(&mut self) {
        self.at = self.at.next_multiple_of(4).min(self.bytes.len());
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn i16(&mut self) -> Result<i16> {
        self.array().map(i16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn i32(&mut self) -> Result<i32> {
        self.array().map(i32::from_le_bytes)
    }

    pub fn i64(&mut self) -> Result<i64> {
        self.array().map(i64::from_le_bytes)
    }

    pub fn f32(&mut self) -> Result<f32> {
        self.array().map(f32::from_le_bytes)
    }

    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut values = [0.0; N];
        for value in &mut values {
            *value = self.f32()?;
        }
        Ok(values)
    }

    pub fn flag(&mut self) -> Result<bool> {
        Ok(self.u8()? != 0)
    }

    pub fn script_bool(&mut self) -> Result<bool> {
        let value = self.flag()?;
        self.align();
        Ok(value)
    }

    pub fn script_u16(&mut self) -> Result<u16> {
        let value = self.u16()?;
        self.align();
        Ok(value)
    }

    pub fn length(&mut self) -> Result<usize> {
        let length = self.i32()?;
        usize::try_from(length)
            .ok()
            .filter(|count| *count <= self.remaining())
            .map_or_else(|| fail(format!("impossible length {length} at {}", self.at)), Ok)
    }

    pub fn string(&mut self) -> Result<String> {
        let length = self.length()?;
        let text = String::from_utf8_lossy(self.bytes(length)?).into_owned();
        self.align();
        Ok(text)
    }

    pub fn c_string(&mut self) -> Result<String> {
        let rest = &self.bytes[self.at..];
        let Some(end) = rest.iter().position(|byte| *byte == 0) else { return fail("unterminated string") };
        self.at += end + 1;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }

    pub fn pointer(&mut self) -> Result<LocalPointer> {
        Ok(LocalPointer { file: self.i32()?, path: self.i64()? })
    }

    pub fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let count = self.length()?;
        let items = (0..count).map(|_| read(self)).collect::<Result<_>>()?;
        self.align();
        Ok(items)
    }

    pub fn finish(self) -> Result<()> {
        if self.remaining() == 0 { Ok(()) } else { fail(format!("{} bytes left over", self.remaining())) }
    }
}
