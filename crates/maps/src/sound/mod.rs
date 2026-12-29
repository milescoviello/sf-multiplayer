mod buses;
mod fighter;
mod map;

use std::path::Path;
use std::sync::Arc;

use lewton::audio::{PreviousWindowRight, read_audio_packet_generic};
use lewton::header::{read_header_comment, read_header_ident, read_header_setup};
use lewton::samples::InterleavedSamples;

pub use buses::{Bus, Buses, Duck};
pub use fighter::{FighterSounds, WeaponSounds};
pub use map::MapSounds;

use crate::extract::MAIN_SCENE;
use crate::extract::hierarchy::Hierarchy;
use crate::managed::{Settings, Value};
use crate::unity::{GameFiles, Pointer, Reader, Result, fail};

const SETUPS: &[u8] = include_bytes!("vorbis-setups.bin");
const AUDIO_CLIP: i32 = 83;
const VORBIS: u32 = 15;
const HEADER: usize = 60;
const SETUP_NOTE: u32 = 11;
const RATES: [u32; 11] = [4000, 8000, 11_000, 11_025, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000];
const BLOCKS: [u8; 2] = [8, 11];

pub struct Sound {
    pub name: String,
    pub channels: usize,
    pub rate: u32,
    pub samples: Vec<i16>,
}

struct Stream<'a> {
    channels: usize,
    rate: u32,
    frames: usize,
    setup: &'static [u8],
    packets: &'a [u8],
}

fn setup(checksum: u32) -> Result<&'static [u8]> {
    let mut data = Reader::new(SETUPS);
    while data.remaining() > 0 {
        let (known, length) = (data.u32()?, data.u32()? as usize);
        let bytes = data.bytes(length)?;
        if known == checksum {
            return Ok(bytes);
        }
    }
    fail(format!("no Vorbis setup with the checksum {checksum:08x}"))
}

fn stream(bank: &[u8]) -> Result<Stream<'_>> {
    let mut data = Reader::new(bank);
    if data.bytes(4)? != b"FSB5" {
        return fail("not an FMOD sound bank");
    }
    let [_, count, headers, names, size, codec] =
        [data.u32()?, data.u32()?, data.u32()?, data.u32()?, data.u32()?, data.u32()?];
    if count != 1 || codec != VORBIS {
        return fail(format!("a sound bank of {count} sounds with codec {codec}"));
    }
    let start = HEADER + headers as usize + names as usize;
    let Some(packets) = bank.get(start..start + size as usize) else { return fail("the sound bank is cut off") };
    let mut data = Reader::new(&bank[HEADER..]);
    let head = data.i64()? as u64;
    let Some(&rate) = RATES.get((head >> 1 & 0xf) as usize) else { return fail("unknown sample rate") };
    let channels = [1, 2, 6, 8][(head >> 5 & 3) as usize];
    let frames = (head >> 34) as usize;
    let mut more = head & 1 == 1;
    let mut checksum = None;
    while more {
        let note = data.u32()?;
        let content = data.bytes((note >> 1 & 0x00ff_ffff) as usize)?;
        if note >> 25 == SETUP_NOTE {
            checksum = Some(Reader::new(content).u32()?);
        }
        more = note & 1 == 1;
    }
    let Some(checksum) = checksum else { return fail("a Vorbis sound without a setup checksum") };
    Ok(Stream { channels, rate, frames, setup: setup(checksum)?, packets })
}

fn identity(channels: usize, rate: u32) -> Vec<u8> {
    let mut head = b"\x01vorbis\0\0\0\0".to_vec();
    head.push(channels as u8);
    head.extend(rate.to_le_bytes());
    head.extend([0; 12]);
    head.push(BLOCKS[0] | BLOCKS[1] << 4);
    head.push(1);
    head
}

fn wrong(error: impl std::fmt::Debug) -> crate::FormatError {
    crate::FormatError(format!("the sound does not decode: {error:?}"))
}

pub fn decode(name: &str, bank: &[u8]) -> Result<Sound> {
    const NO_COMMENTS: &[u8] = b"\x03vorbis\0\0\0\0\0\0\0\0\x01";
    let Stream { channels, rate, frames, setup, packets } = stream(bank)?;
    let ident = read_header_ident(&identity(channels, rate)).map_err(wrong)?;
    read_header_comment(NO_COMMENTS).map_err(wrong)?;
    let setup = read_header_setup(setup, channels as u8, (ident.blocksize_0, ident.blocksize_1)).map_err(wrong)?;
    let mut window = PreviousWindowRight::new();
    let mut samples = Vec::with_capacity(frames * channels);
    let mut data = Reader::new(packets);
    while samples.len() < frames * channels && data.remaining() > 2 {
        let length = usize::from(data.u16()?);
        if length == 0 {
            break;
        }
        let packet = data.bytes(length)?;
        let decoded: InterleavedSamples<i16> =
            read_audio_packet_generic(&ident, &setup, packet, &mut window).map_err(wrong)?;
        samples.extend(decoded.samples);
    }
    if samples.len() < frames * channels {
        return fail(format!("{} of {frames} frames", samples.len() / channels));
    }
    samples.truncate(frames * channels);
    Ok(Sound { name: name.to_owned(), channels, rate, samples })
}

pub fn clip(files: &GameFiles, mut data: Reader) -> Result<Sound> {
    let name = data.string()?;
    data.bytes(5 * 4)?;
    data.script_bool()?;
    data.i32()?;
    data.bytes(3)?;
    data.align();
    let file = data.string()?;
    let (start, size) = (data.i64()?, data.i64()?);
    data.i32()?;
    data.finish()?;
    let sound = decode(&name, &files.streamed(&file, start as usize, size as usize)?);
    sound.map_err(|error| crate::FormatError(format!("sound {name}: {error}")))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SoundId {
    file: Arc<str>,
    path: i64,
}

impl SoundId {
    pub(crate) fn of(at: &Pointer) -> Self {
        Self { file: Arc::from(&*at.file_name), path: at.path }
    }
}

pub struct Song {
    pub sound: SoundId,
    pub volume: f32,
}

pub struct Sounds {
    files: GameFiles,
    settings: Settings,
}

impl Sounds {
    pub fn open(game_data: &Path) -> Result<Self> {
        let files = GameFiles::open(game_data)?;
        Ok(Self { settings: Settings::new(&files), files })
    }

    fn sound_of(&self, from: &Pointer, value: &Value) -> Result<Option<SoundId>> {
        let Value::Reference(target) = value else { return fail("a sound that is not a reference") };
        Ok(self.files.follow(from, *target)?.map(|at| SoundId::of(&at)))
    }

    pub fn songs(&self) -> Result<Vec<Song>> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (_, handler) = main.find_script("MusicHandler")?;
        let settings = self.settings.read(&self.files, &handler.at)?.values;
        let Value::List(songs) = settings.get("myMusic")? else { return fail("no list of songs") };
        let mut found = Vec::new();
        for song in songs {
            let Value::Record(song) = song else { return fail("a song without settings") };
            let Some(sound) = self.sound_of(&handler.at, song.get("clip")?)? else {
                return fail("a song without a clip");
            };
            found.push(Song { sound, volume: song.number("volume")? });
        }
        Ok(found)
    }

    pub fn song_of_level(&self, number: u32) -> Result<Option<SoundId>> {
        let level = format!("level{number}");
        let scene = Hierarchy::scene(&self.files, &level)?;
        let Some(info) = (0..scene.nodes.len()).find_map(|node| scene.script(node, "MapInfo")) else {
            return Ok(None);
        };
        let settings = self.settings.read(&self.files, &info.at)?.values;
        let song = self.sound_of(&info.at, settings.get("mapMusic")?);
        self.files.close(&level);
        song
    }

    pub fn song_and_sound_of_the_boss_weapon(&self, number: u32) -> Result<[Option<SoundId>; 2]> {
        let level = format!("level{number}");
        let scene = Hierarchy::scene(&self.files, &level)?;
        let mut found = [None, None];
        for pick_up in (0..scene.nodes.len()).filter_map(|node| scene.script(node, "WeaponPickUp")) {
            let settings = self.settings.read(&self.files, &pick_up.at)?.values;
            if settings.integer("sendTheMovementAbility")? >= 0 {
                let [song, sound] =
                    ["specialMusic", "soundEffect"].map(|name| self.sound_of(&pick_up.at, settings.get(name)?));
                found = [song?, sound?];
            }
        }
        self.files.close(&level);
        Ok(found)
    }

    pub fn load(&self, sound: &SoundId) -> Result<Sound> {
        clip(&self.files, self.files.file(&sound.file)?.object(sound.path)?)
    }
}

pub fn every_sound(game_data: &Path) -> Result<Vec<Sound>> {
    const LEVELS: u32 = 125;
    let files = GameFiles::open(game_data)?;
    let mut sounds = Vec::new();
    let names = (0..LEVELS).map(|number| format!("sharedassets{number}.assets"));
    for name in names.chain(["resources.assets".to_owned()]) {
        let file = files.file(&name)?;
        for &path in file.order.iter().filter(|path| file.class(**path) == Some(AUDIO_CLIP)) {
            sounds.push(clip(&files, file.object(path)?)?);
        }
        files.close(&name);
    }
    Ok(sounds)
}
