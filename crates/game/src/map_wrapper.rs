use sf_maps::{GameMap, MapPack, Source};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum MapType {
    #[default]
    Landfall,
    CustomLocal,
    CustomOnline,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MapWrapper {
    pub map_type: u8,
    pub map_data: Vec<u8>,
}

impl MapWrapper {
    pub fn of_scene(scene: u32) -> Self {
        Self { map_type: MapType::Landfall as u8, map_data: scene.to_le_bytes().to_vec() }
    }

    pub fn of_workshop_item(item: u64) -> Self {
        Self { map_type: MapType::CustomOnline as u8, map_data: item.to_le_bytes().to_vec() }
    }

    pub fn scene(&self) -> Option<u32> {
        let scene = self.map_data.first_chunk::<4>().map(|bytes| u32::from_le_bytes(*bytes));
        scene.filter(|_| self.map_type == MapType::Landfall as u8)
    }

    pub fn path(&self) -> Option<String> {
        read_string(&self.map_data)
    }

    pub(crate) fn find<'a>(&self, pack: &'a MapPack) -> Option<&'a GameMap> {
        let statistics = pack.start.iter().map(|start| &start.statistics);
        let mut maps = statistics.chain(&pack.maps);
        match self.source() {
            Some(source) => maps.find(|map| map.source.as_ref() == Some(&source)),
            None => maps.find(|map| map.source.is_none() && Some(map.scene) == self.scene()),
        }
    }

    fn source(&self) -> Option<Source> {
        let data = &self.map_data;
        if self.map_type == MapType::CustomOnline as u8 {
            return data.first_chunk::<8>().map(|bytes| Source::Workshop(u64::from_le_bytes(*bytes)));
        }
        (self.map_type == MapType::CustomLocal as u8).then(|| Source::Folder(self.path().unwrap_or_default()))
    }
}

const LOW_BITS: usize = 0x7f;
const MORE_FOLLOWS: u8 = 0x80;

/// The game gives a path two bytes for each of its UTF-16 letters. One that needs more, with its length before it, stops
/// the change of the map.
pub(crate) fn write_string(text: &str) -> Option<Vec<u8>> {
    let room = text.encode_utf16().count() * 2;
    let mut data = Vec::with_capacity(room);
    let mut length = text.len();
    while length > LOW_BITS {
        data.push((length & LOW_BITS) as u8 | MORE_FOLLOWS);
        length >>= 7;
    }
    data.push(length as u8);
    data.extend(text.as_bytes());
    let fits = data.len() <= room;
    data.resize(room, 0);
    fits.then_some(data)
}

fn read_string(data: &[u8]) -> Option<String> {
    let bytes_of_the_length = data.iter().position(|byte| byte & MORE_FOLLOWS == 0)? + 1;
    let (length, text) = data.split_at(bytes_of_the_length);
    let length = length.iter().rev().fold(0, |length, byte| length << 7 | (usize::from(*byte) & LOW_BITS));
    String::from_utf8(text.get(..length)?.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::{read_string, write_string};

    #[test]
    fn a_path_comes_back_from_the_bytes_of_the_game() {
        for path in ["C:/Levels/Boat", &"long/".repeat(60)] {
            let data = write_string(path).expect("it fits");
            assert_eq!((data.len(), read_string(&data).as_deref()), (path.len() * 2, Some(path)));
        }
        assert_eq!((write_string(""), write_string("ab")), (None, Some(vec![2, b'a', b'b', 0])));
    }
}
