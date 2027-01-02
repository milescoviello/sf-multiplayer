use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use glam::{Affine3A, Quat, Vec3};
use sf_characters::{Burst, Event, Source};
use sf_maps::draw::{Art, Voice};
use sf_physics::math::vec3;
use sf_stage::{Frame, ShrinkOverTime};

use crate::announcer::Announcer;
use crate::board::Board;
use crate::bombs::Bombs;
use crate::boss_bars::BossBars;
use crate::count_downs::CountDowns;
use crate::devices::{Devices, Lit, things};
use crate::fade_sprite::FadeSprite;
use crate::fight::{Fight, Lying, SawHit, drawn};
use crate::figure::in_hand;
use crate::flame_audio_handler::FlameAudioHandler;
use crate::gestures::{Gesture, Gestures};
use crate::ghost_platform_sound::GhostPlatformSound;
use crate::lines_of_weapons::LinesOfWeapons;
use crate::map_sounds::{hum_of, source_of, taken_from};
use crate::mixer::Origin;
use crate::noises::{Hum, Noise, SoundOfAThing, Sounding};
use crate::painter::Loose;
use crate::particles::Obstacles;
use crate::place::turned_along;
use crate::render::Player;
use crate::shields::Shields;
use crate::shots::Shots;
use crate::talk::Talk;
use crate::weapons::Model;

pub struct Props {
    pub colors: Vec<[f32; 4]>,
    pub materials: Vec<usize>,
    pub shots: Shots,
    pub devices: Devices,
    pub lines_of_weapons: LinesOfWeapons,
    pub gestures: Gestures,
    pub announcer: Option<Announcer>,
    pub talk: Option<Talk>,
    pub bombs: Option<Bombs>,
    pub count_downs: Option<CountDowns>,
    pub boss_bars: Option<BossBars>,
    pub shields: Option<Shields>,
    pub crown: Affine3A,
    pub fire: Option<Fire>,
    pub ghost: Option<Ghost>,
}

const BURNS_FOR_SECONDS: f32 = 3.0;
const OF_THE_FIRE: u64 = 1 << 60;
const OF_THE_GHOST_PLATFORM: u64 = 1 << 59;

pub struct Fire {
    voice: Voice,
    handler: FlameAudioHandler,
}

pub struct Ghost {
    voice: Voice,
    handler: GhostPlatformSound,
}

impl Fire {
    fn new(voice: Voice) -> Self {
        Self { handler: FlameAudioHandler::start(source_of(&voice)), voice }
    }
}

impl Ghost {
    fn new(voice: Voice) -> Self {
        Self { handler: GhostPlatformSound::awake(source_of(&voice)), voice }
    }
}

impl Props {
    pub fn boards(&self) -> Vec<&Board> {
        let mut boards: Vec<&Board> = self.talk.iter().flat_map(Talk::boards).collect();
        boards.extend(self.bombs.iter().flat_map(Bombs::boards));
        boards.extend(self.count_downs.iter().flat_map(CountDowns::boards));
        boards.extend(self.boss_bars.iter().flat_map(BossBars::boards));
        boards.extend(self.shields.iter().flat_map(Shields::boards));
        boards.extend(self.announcer.iter().map(|announcer| &announcer.board));
        boards
    }

    pub fn of(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let gravity = art.gravity()?;
        let shots = art.shots()?;
        let (_, pictures) = art.makes()?;
        let drawn = Shots::new(&shots, &pictures, gravity);
        let character = art.character()?;
        let (held, wings) = (in_hand(&character), art.wings()?);
        let dropped = art.dropped_weapons()?;
        let devices = Devices::new(things(&shots, &pictures, &held, &wings, &dropped), drawn.sparks, gravity)
            .with_the_places(Source::Shot, &pictures.places_in_shots)
            .with_the_places(Source::Effect, &pictures.places_in_effects)
            .with_the_places(Source::Spawned, &pictures.places_in_spawnables);
        Ok(Self {
            colors: art.player_colors()?,
            materials: art.player_materials()?,
            gestures: Gestures::new(&character, devices.sparks, gravity),
            devices,
            lines_of_weapons: LinesOfWeapons::new(&held, &dropped),
            shots: drawn,
            announcer: Some(Announcer::new(art)?),
            talk: Some(Talk::new(art)?),
            bombs: Some(Bombs::new(art)?),
            count_downs: Some(CountDowns::new(art)?),
            boss_bars: Some(BossBars::new(art)?),
            shields: Some(Shields::new(art)?),
            fire: Some(Fire::new(art.fire()?)),
            ghost: Some(Ghost::new(art.ghost_platform()?)),
            crown: Affine3A::from_quat(Quat::from_array(art.crown()?.nodes[0].rotation)),
        })
    }
}

struct FadingCopy {
    player: Player,
    hangs_from: Vec3,
    head: Vec3,
    shrinks: Option<ShrinkOverTime>,
}

impl FadingCopy {
    /// The lines of a copy stay where they are: they go from place to place in the world, whatever size the copy has.
    fn update(&mut self, seconds: f32) -> bool {
        if let Some(shrinks) = &mut self.shrinks {
            let size = shrinks.shrink(vec3(1.0, 1.0, 1.0), seconds).x;
            self.player.head = self.hangs_from + (self.head - self.hangs_from) * size;
            self.player.size_of_the_head = size;
            if shrinks.is_gone() {
                return false;
            }
        }
        self.player.fade_sprite.update(seconds)
    }
}

pub struct Show {
    pub props: Props,
    crown_at: Option<Vec3>,
    heads: HashMap<u8, Vec3>,
    noises: Vec<Sounding>,
    one_shots: Vec<SoundOfAThing>,
    saw_hits: Vec<SawHit>,
    drawn_last: HashMap<u8, Player>,
    hips: HashMap<u8, Vec3>,
    copies: Vec<FadingCopy>,
}

impl Show {
    pub fn new(props: Props) -> Self {
        Self {
            props,
            crown_at: None,
            heads: HashMap::new(),
            noises: vec![],
            one_shots: vec![],
            saw_hits: vec![],
            drawn_last: HashMap::new(),
            hips: HashMap::new(),
            copies: vec![],
        }
    }

    pub fn color(&self, slot: u8) -> [f32; 4] {
        self.props.colors[usize::from(slot) % self.props.colors.len()]
    }

    pub fn sound(&mut self, slot: u8, noise: Noise) {
        self.make(Sounding { by: Some(slot), noise });
    }

    pub fn make(&mut self, sounding: Sounding) {
        self.noises.push(sounding);
    }

    pub fn gesture(&mut self, slot: u8, gesture: Gesture) {
        let color = self.color(slot);
        self.props.gestures.show(slot, color, gesture);
    }

    pub fn block(&mut self, fight: &Fight, slot: u8) {
        let hip = self.hips.get(&slot).copied().or_else(|| fight.hip(slot));
        if let Some((hip, toward)) = hip.zip(fight.aim(slot)) {
            self.gesture(slot, Gesture::Blocks { hip, toward });
        }
    }

    /// A copy of a fighter has the lines that were drawn last, as the script that sets them runs later in the frame.
    pub fn leave_a_trail(&mut self, fight: &Fight, slot: u8) {
        let player = self.drawn_last.get(&slot).cloned().zip(fight.fighter(slot));
        self.copies.extend(player.map(|(player, fighter)| {
            let (hangs_from, head) = (drawn(fighter.holder.place().position), player.head);
            FadingCopy { player, hangs_from, head, shrinks: None }
        }));
    }

    pub fn shrink_the_copies(&mut self) {
        for copy in &mut self.copies {
            copy.shrinks.get_or_insert_default();
        }
    }

    pub fn remember_who_is_drawn(&mut self, fight: &Fight) {
        let slots = fight.seats.iter().map(|seat| seat.slot);
        self.drawn_last = slots.filter_map(|slot| Some((slot, self.player(fight, slot)?))).collect();
    }

    fn fade_the_copies(&mut self, seconds: f32) {
        self.copies.retain_mut(|copy| copy.update(seconds));
    }

    pub fn tell(&mut self, fight: &Fight, slot: u8, event: &Event) {
        self.props.boss_bars.iter_mut().for_each(|bars| bars.tell(slot, event));
        match event {
            Event::Blocked { target, .. } | Event::Deflected { target } => {
                fight.slot_of(*target).into_iter().for_each(|slot| self.block(fight, slot));
            }
            Event::PlayedOneShot(played) => self.sound(slot, Noise::OneShot(*played)),
            Event::LeftATrail => self.leave_a_trail(fight, slot),
            Event::SawHit { at, normal } => {
                self.saw_hits.push(SawHit { slot, at: drawn(*at), turn: turned_along(*normal) });
            }
            _ => {
                if let Some((slot, gesture)) = fight.gesture(slot, event) {
                    self.gesture(slot, gesture);
                }
            }
        }
    }

    pub fn follow(&mut self, fight: &Fight, bursts: &[Burst], lit: &[Lit], [seconds, now]: [f32; 2]) {
        self.fade_the_copies(seconds);
        let obstacles = Obstacles::of(&fight.stage.scene);
        self.props.shots.follow(&fight.brawl.volleys, bursts, [seconds, now], &obstacles);
        let hits = std::mem::take(&mut self.saw_hits);
        let in_hands = fight.in_hands(&hits).chain(fight.wings());
        let things: Vec<_> = fight.made().chain(fight.spawned()).chain(in_hands).chain(fight.with_rotors()).collect();
        self.props.devices.follow(&things, lit, seconds, &obstacles);
        let is_new = self.props.devices.take_new_fire();
        if let Some(Fire { handler, .. }) = &mut self.props.fire {
            if is_new {
                handler.add_fire(BURNS_FOR_SECONDS);
            }
            handler.update(seconds);
        }
        if let Some(Ghost { handler, .. }) = &mut self.props.ghost {
            handler.update(seconds);
        }
        for seat in &fight.seats {
            let color = self.color(seat.slot);
            let root = drawn(fight.brawl.fighters[seat.fighter].holder.place().position);
            self.props.gestures.melt(seat.slot, color, root, fight.beam_end(seat.slot));
        }
        self.props.gestures.step(seconds, &obstacles);
        self.hips = fight.seats.iter().filter_map(|seat| Some((seat.slot, fight.hip(seat.slot)?))).collect();
        self.noises.extend(self.props.shots.take_noises());
    }

    pub fn hold_the_shields(&mut self, fight: &Fight, frame: Frame) {
        let colors = &self.props.colors;
        if let Some(shields) = &mut self.props.shields {
            shields.follow(fight, frame, |slot| colors[usize::from(slot) % colors.len()]);
        }
    }

    pub fn count_the_bombs_down(&mut self, fight: &Fight, frame: Frame) {
        self.props.bombs.iter_mut().for_each(|own| own.step(frame, &fight.brawl.levels));
    }

    pub fn count_down_in_the_maps(&mut self, fight: &Fight, scenes: impl Iterator<Item = (u64, u32)>) {
        let maps = scenes.filter_map(|(level, scene)| Some((scene, fight.brawl.levels.get(&level)?)));
        self.props.count_downs.iter_mut().zip([maps]).for_each(|(own, maps)| own.step(maps));
    }

    pub fn play_the_ghost_platform(&mut self) {
        if let Some(Ghost { voice, handler }) = &mut self.props.ghost {
            handler.play_sound();
            self.one_shots.extend(taken_from(&mut handler.au, voice.bus, Origin::Thing(OF_THE_GHOST_PLATFORM, 0)));
        }
    }

    pub fn take_one_shots(&mut self) -> Vec<SoundOfAThing> {
        std::mem::take(&mut self.one_shots)
    }

    pub fn end_of_frame(&mut self) {
        self.props.announcer.iter_mut().for_each(Announcer::end_of_frame);
        self.props.talk.iter_mut().for_each(Talk::end_of_frame);
        self.props.bombs.iter_mut().for_each(Bombs::end_of_frame);
        self.props.boss_bars.iter_mut().for_each(BossBars::end_of_frame);
        self.props.shields.iter_mut().for_each(Shields::end_of_frame);
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        let Props { shots, devices, fire, ghost, .. } = &self.props;
        let fire = fire.iter().map(|Fire { voice, handler }| hum_of(voice, &handler.au, Origin::Thing(OF_THE_FIRE, 0)));
        let ghost = ghost.iter().map(|Ghost { voice, handler }| Hum {
            sound: None,
            ..hum_of(voice, &handler.au, Origin::Thing(OF_THE_GHOST_PLATFORM, 0))
        });
        shots.hums().chain(devices.hums()).chain(fire).chain(ghost)
    }

    pub fn sparks(&self) -> usize {
        self.props.gestures.sparks
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        std::mem::take(&mut self.noises)
    }

    /// The crown goes to the head in `Update`, and the head to its body only after that, in `LateUpdate`.
    pub fn head_before_the_late_update(&self, slot: u8) -> Option<Vec3> {
        self.heads.get(&slot).copied()
    }

    pub fn crown(&mut self, fight: &Fight, position: Option<Vec3>) {
        self.crown_at = position;
        self.heads = fight.seats.iter().filter_map(|seat| Some((seat.slot, fight.head(seat.slot)?))).collect();
    }

    pub fn loose(&self, lying: impl Iterator<Item = Lying>) -> Loose<'_> {
        let Props { shots, devices, gestures, announcer, talk, bombs, count_downs, boss_bars, shields, .. } =
            &self.props;
        let texts = announcer.iter().map(Announcer::sheets).chain(talk.iter().flat_map(Talk::sheets));
        let texts = bombs.iter().flat_map(Bombs::sheets).chain(texts);
        let texts = count_downs.iter().flat_map(CountDowns::sheets).chain(texts);
        let texts = boss_bars.iter().flat_map(BossBars::sheets).chain(texts);
        let sheets = shields.iter().flat_map(Shields::sheets).chain(texts);
        let crown = self.crown_at.map(|at| (Model::Crown, Affine3A { translation: at.into(), ..self.props.crown }));
        let lying: Vec<_> = lying.collect();
        let strings = lying.iter().flat_map(|own| self.props.lines_of_weapons.strokes(own.model, own.place_of_lines));
        let strings = strings.collect::<Vec<_>>();
        Loose {
            models: lying
                .iter()
                .map(|own| (own.model, own.place))
                .chain(shots.models())
                .chain(devices.models())
                .chain(crown)
                .collect(),
            emitters: shots.emitters().chain(devices.emitters()).chain(gestures.emitters()).collect(),
            ribbons: shots.ribbons().chain(devices.ribbons()).chain(strings).collect(),
            sheets: sheets.collect(),
            menu: Arc::default(),
            noise: None,
        }
    }

    pub fn players(&self, fight: &Fight) -> Vec<Player> {
        let copies = self.copies.iter().map(|copy| copy.player.clone());
        fight.seats.iter().filter_map(|seat| self.player(fight, seat.slot)).chain(copies).collect()
    }

    fn player(&self, fight: &Fight, slot: u8) -> Option<Player> {
        Some(Player {
            limbs: fight.limbs_when_the_lines_are_laid(slot)?,
            head: fight.head(slot)?,
            color: self.color(slot),
            color_of_the_head: self.color(slot),
            material: self.props.materials[usize::from(slot) % self.props.materials.len()],
            is_hurt: fight.is_hurt(slot),
            size_of_the_head: 1.0,
            fade_sprite: FadeSprite { alpha: 1.0 },
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use sf_characters::Limb;
    use sf_physics::unity::Object;
    use sf_stage::ShrinkOverTime;

    use super::FadingCopy;
    use crate::fade_sprite::FadeSprite;
    use crate::render::Player;

    #[test]
    fn the_head_of_a_copy_shrinks_toward_its_root_when_the_round_is_over() {
        let head = Vec3::new(0.0, 4.0, 2.0);
        let player = Player {
            limbs: std::array::from_fn::<_, { Limb::ALL.len() }, _>(|_| Object::world()),
            head,
            size_of_the_head: 1.0,
            color: [1.0; 4],
            color_of_the_head: [1.0; 4],
            material: 0,
            is_hurt: false,
            fade_sprite: FadeSprite { alpha: 1.0 },
        };
        let mut copy = FadingCopy { player, hangs_from: Vec3::new(0.0, 8.0, 0.0), head, shrinks: None };
        assert!(copy.update(0.125));
        assert_eq!((copy.player.head, copy.player.size_of_the_head), (head, 1.0));
        copy.shrinks = Some(ShrinkOverTime::default());
        assert!(copy.update(0.25));
        assert_eq!((copy.player.head, copy.player.size_of_the_head), (Vec3::new(0.0, 5.0, 1.5), 0.75));
        assert_eq!(copy.player.fade_sprite.alpha, 0.25);
        assert!(!copy.update(0.125 + 0.015_625));
    }
}
