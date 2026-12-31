use crate::binding_storage::{BindingReader, BindingWriter, BindingsUnreadable};
use crate::{Input, KEY_LIST, Key, KeyInfo};

const MOST_KEYS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
struct Keys {
    size: usize,
    data: u64,
}

impl Keys {
    fn add(&mut self, key: Key) {
        if self.size != MOST_KEYS {
            self.data |= (key as u64) << (self.size * 8);
            self.size += 1;
        }
    }

    fn infos(self) -> impl Iterator<Item = &'static KeyInfo> {
        self.data.to_le_bytes().into_iter().take(self.size).map(|key| &KEY_LIST[usize::from(key)])
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct KeyCombo {
    include: Keys,
    exclude: Keys,
}

impl PartialEq for KeyCombo {
    fn eq(&self, other: &Self) -> bool {
        self.include.data == other.include.data && self.exclude.data == other.exclude.data
    }
}

impl Eq for KeyCombo {}

impl KeyCombo {
    pub fn with(keys: &[Key]) -> Self {
        let mut combo = Self::default();
        for key in keys {
            combo.include.add(*key);
        }
        combo
    }

    #[must_use]
    pub fn and_not(mut self, keys: &[Key]) -> Self {
        for key in keys {
            self.exclude.add(*key);
        }
        self
    }

    pub fn include_count(&self) -> usize {
        self.include.size
    }

    pub fn exclude_count(&self) -> usize {
        self.exclude.size
    }

    pub fn get_include(&self, index: usize) -> Option<Key> {
        self.include.infos().nth(index).map(|info| info.key)
    }

    pub fn get_exclude(&self, index: usize) -> Option<Key> {
        self.exclude.infos().nth(index).map(|info| info.key)
    }

    pub fn is_pressed(&self, input: &impl Input) -> bool {
        self.include.size != 0
            && self.include.infos().all(|info| info.is_pressed(input))
            && !self.exclude.infos().any(|info| info.is_pressed(input))
    }

    pub fn detect(modifiers_as_keys: bool, input: &impl Input) -> Self {
        let pressed = |first: Key, last: Key| {
            KEY_LIST[first as usize..=last as usize].iter().filter(|info| info.is_pressed(input)).map(|info| info.key)
        };
        let mut combo = Self::default();
        if modifiers_as_keys {
            if let Some(modifier) = pressed(Key::LeftShift, Key::RightControl).next() {
                combo.include.add(modifier);
                return combo;
            }
        } else {
            pressed(Key::Shift, Key::Control).for_each(|modifier| combo.include.add(modifier));
        }
        match pressed(Key::Escape, Key::CapsLock).next() {
            Some(key) => {
                combo.include.add(key);
                combo
            }
            None => Self::default(),
        }
    }

    pub fn name(&self) -> String {
        self.include.infos().map(|info| info.name).collect::<Vec<_>>().join(" ")
    }

    pub fn hash_code(&self) -> i32 {
        let hash_of = |data: u64| (data ^ data >> 32) as i32;
        let hash = 17_i32.wrapping_mul(31).wrapping_add(hash_of(self.include.data));
        hash.wrapping_mul(31).wrapping_add(hash_of(self.exclude.data))
    }

    pub(crate) fn save(&self, writer: &mut BindingWriter) {
        for keys in [self.include, self.exclude] {
            writer.write_number(keys.size as i32);
            writer.write_long(keys.data);
        }
    }

    pub(crate) fn load(reader: &mut BindingReader) -> Result<Self, BindingsUnreadable> {
        let include = Keys::load(reader)?;
        let exclude = if reader.data_format_version == 1 { Keys::default() } else { Keys::load(reader)? };
        Ok(Self { include, exclude })
    }
}

impl Keys {
    fn load(reader: &mut BindingReader) -> Result<Self, BindingsUnreadable> {
        let size = usize::try_from(reader.read_number()?).map_err(|_| BindingsUnreadable)?;
        let data = reader.read_long()?;
        let is_known = |key: u8| usize::from(key) < KEY_LIST.len();
        if size > MOST_KEYS || !data.to_le_bytes().into_iter().take(size).all(is_known) {
            return Err(BindingsUnreadable);
        }
        Ok(Self { size, data })
    }
}
