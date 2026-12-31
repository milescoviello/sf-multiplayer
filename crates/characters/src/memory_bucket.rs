use std::borrow::Cow;

use sf_runtime::single_to_string;

pub type Key = Cow<'static, str>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockData {
    pub blocker: Option<usize>,
    pub block_time_stamp: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Memory {
    Int(i32),
    Float(f32),
    Block(BlockData),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    Float,
    Block,
}

pub trait Remembered: Copy {
    const KIND: Kind;

    fn into_memory(self) -> Memory;

    fn from_memory(memory: Memory) -> Option<Self>;
}

macro_rules! is_remembered {
    ($($kind:ident $value:ty),*) => {$(
        impl Remembered for $value {
            const KIND: Kind = Kind::$kind;

            fn into_memory(self) -> Memory {
                Memory::$kind(self)
            }

            fn from_memory(memory: Memory) -> Option<Self> {
                if let Memory::$kind(value) = memory { Some(value) } else { None }
            }
        }
    )*};
}

is_remembered!(Int i32, Float f32, Block BlockData);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCast;

#[derive(Clone, Debug)]
struct Binding<B> {
    kind: Kind,
    key: Key,
    calls: B,
}

#[derive(Clone, Debug)]
pub struct MemoryBucket<B = ()> {
    memory: Vec<Option<(Key, Memory)>>,
    free_places: Vec<usize>,
    on_value_changed: Vec<Binding<B>>,
    on_value_removed: Vec<Binding<B>>,
}

impl<B> Default for MemoryBucket<B> {
    fn default() -> Self {
        Self { memory: vec![], free_places: vec![], on_value_changed: vec![], on_value_removed: vec![] }
    }
}

fn called<T: Remembered, B: Clone>(bindings: &[Binding<B>], key: &str) -> Vec<B> {
    let bound = bindings.iter().filter(|binding| binding.kind == T::KIND && binding.key == key);
    bound.map(|binding| binding.calls.clone()).collect()
}

impl<B: Clone> MemoryBucket<B> {
    pub fn log(&self) -> Vec<String> {
        let text = |memory: &Memory| match memory {
            Memory::Int(value) => value.to_string(),
            Memory::Float(value) => single_to_string(*value),
            Memory::Block(_) => "BlockHandler+BlockData".into(),
        };
        self.memory.iter().flatten().map(|(key, memory)| format!("[{key}, {}]", text(memory))).collect()
    }

    pub fn clear_memory(&mut self) {
        self.memory.clear();
        self.free_places.clear();
    }

    pub fn clear_event_bindings(&mut self) {
        self.on_value_changed.clear();
        self.on_value_removed.clear();
    }

    pub fn on_value_changed<T: Remembered>(&mut self, key: impl Into<Key>, binding: B) {
        self.on_value_changed.push(Binding { kind: T::KIND, key: key.into(), calls: binding });
    }

    pub fn on_value_removed<T: Remembered>(&mut self, key: impl Into<Key>, binding: B) {
        self.on_value_removed.push(Binding { kind: T::KIND, key: key.into(), calls: binding });
    }

    fn found(&self, key: &str) -> Option<(usize, Memory)> {
        self.memory.iter().enumerate().find_map(|(place, own)| {
            let (own, memory) = own.as_ref()?;
            (own == key).then_some((place, *memory))
        })
    }

    pub fn copy<T: Remembered>(&self, key: &str) -> Result<Option<T>, InvalidCast> {
        let Some((_, memory)) = self.found(key) else { return Ok(None) };
        T::from_memory(memory).map(Some).ok_or(InvalidCast)
    }

    pub fn take<T: Remembered>(&mut self, key: &str) -> Result<(Option<T>, Vec<B>), InvalidCast> {
        let Some((place, memory)) = self.found(key) else { return Ok((None, vec![])) };
        let value = T::from_memory(memory).ok_or(InvalidCast)?;
        self.memory[place] = None;
        self.free_places.push(place);
        Ok((Some(value), called::<T, B>(&self.on_value_removed, key)))
    }

    /// The dictionary of the runtime puts a new value where one was taken out last, which `log` shows.
    pub fn put<T: Remembered>(&mut self, key: impl Into<Key>, value: T) -> Vec<B> {
        let key = key.into();
        let calls = called::<T, B>(&self.on_value_changed, &key);
        let place = self.found(&key).map(|(place, _)| place).or_else(|| self.free_places.pop());
        let own = Some((key, value.into_memory()));
        match place {
            Some(place) => self.memory[place] = own,
            None => self.memory.push(own),
        }
        calls
    }
}
