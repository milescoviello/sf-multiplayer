use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use glam::{Affine3A, Quat, Vec3, Vec3A};
use sf_characters::{Burst, Event, Piece};
use sf_maps::draw::Art;

use crate::announcer::Announcer;
use crate::boss_bars::BossBars;
use crate::devices::{Devices, Lit, things};
use crate::fight::{Fight, SawHit, drawn};
use crate::figure::in_hand;
use crate::gestures::{Gesture, Gestures};
use crate::hums::Fire;
use crate::noises::{Hum, Noise, Sounding};
use crate::painter::Loose;
use crate::render::Player;
use crate::shots::Shots;
use crate::talk::Talk;
use crate::weapons::Model;

pub struct Props {
    pub colors: Vec<[f32; 4]>,
    pub shots: Shots,
    pub devices: Devices,
    pub gestures: Gestures,
    pub announcer: Option<Announcer>,
    pub talk: Option<Talk>,
    pub boss_bars: Option<BossBars>,
    pub crown: Affine3A,
    pub fire: Option<Fire>,
}

impl Props {
    pub fn of(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let gravity = art.gravity()?;
        let shots = art.shots()?;
        let (_, pictures) = art.makes()?;
        let drawn = Shots::new(&shots, &pictures, gravity);
        let character = art.character()?;
        let (held, wings) = (in_hand(&character), art.wings()?);
        let devices = Devices::new(things(&shots, &pictures, &held, &wings), drawn.sparks, gravity);
        Ok(Self {
            colors: art.player_colors()?,
            gestures: Gestures::new(&character, devices.sparks, gravity),
            devices,
            shots: drawn,
            announcer: Some(Announcer::new(art)?),
            talk: Some(Talk::new(art)?),
            boss_bars: Some(BossBars::new(art)?),
            fire: Some(Fire::new(art.fire()?)),
            crown: Affine3A::from_quat(Quat::from_array(art.crown()?.nodes[0].rotation)),
        })
    }
}

struct FadingCopy {
    player: Player,
    whole_for_frames: u8,
}

pub struct Show {
    pub props: Props,
    crown_at: Option<Vec3>,
    heads: HashMap<u8, Vec3>,
    noises: Vec<Sounding>,
    saw_hits: Vec<SawHit>,
    copies: Vec<FadingCopy>,
}

impl Show {
    pub fn new(props: Props) -> Self {
        Self { props, crown_at: None, heads: HashMap::new(), noises: vec![], saw_hits: vec![], copies: vec![] }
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
        self.sound(slot, Noise::Blocked);
        if let Some((hip, toward)) = fight.hip(slot).zip(fight.aim(slot)) {
            self.gesture(slot, Gesture::Blocks { hip, toward });
        }
    }

    pub fn leave_a_trail(&mut self, fight: &Fight, slot: u8, moved_by: Vec3, whole_for_frames: u8) {
        if let Some(mut player) = self.player(fight, slot) {
            player.limbs.iter_mut().for_each(|limb| limb.translation -= Vec3A::from(moved_by));
            player.head -= moved_by;
            self.copies.push(FadingCopy { player, whole_for_frames });
        }
    }

    fn fade_the_copies(&mut self, seconds: f32) {
        const FADES_PER_SECOND: f32 = 2.0;
        for FadingCopy { player, whole_for_frames } in &mut self.copies {
            match whole_for_frames.checked_sub(1) {
                Some(left) => *whole_for_frames = left,
                None => player.opacity -= seconds * FADES_PER_SECOND,
            }
        }
        self.copies.retain(|copy| copy.player.opacity >= 0.0);
    }

    pub fn tell(&mut self, fight: &Fight, slot: u8, event: &Event) {
        if let Some(noise) = noise_of(fight, slot, event) {
            self.sound(slot, noise);
        }
        self.props.boss_bars.iter_mut().for_each(|bars| bars.tell(slot, event));
        match event {
            Event::Blocked { target, .. } | Event::Deflected { target } => {
                fight.slot_of(*target).into_iter().for_each(|slot| self.block(fight, slot));
            }
            Event::LeftATrail => self.leave_a_trail(fight, slot, Vec3::ZERO, 1),
            Event::SawHit { at, normal } => {
                self.saw_hits.push(SawHit { slot, at: drawn(*at), normal: drawn(*normal) });
            }
            _ => {
                if let Some((slot, gesture)) = fight.gesture(slot, event) {
                    self.gesture(slot, gesture);
                }
            }
        }
    }

    pub fn follow(&mut self, fight: &Fight, bursts: &[Burst], lit: &[Lit], seconds: f32) {
        self.fade_the_copies(seconds);
        self.props.shots.follow(&fight.brawl.volleys, bursts, seconds);
        let hits = std::mem::take(&mut self.saw_hits);
        let things: Vec<_> = fight.made().chain(fight.in_hands(&hits)).chain(fight.wings()).collect();
        self.props.devices.follow(&things, lit, seconds);
        let is_new = self.props.devices.take_new_fire();
        if let Some(fire) = &mut self.props.fire {
            if is_new {
                fire.feed();
            }
            fire.step(seconds);
        }
        for seat in &fight.seats {
            let color = self.color(seat.slot);
            self.props.gestures.melt(seat.slot, color, fight.beam_end(seat.slot));
        }
        self.props.gestures.step(seconds);
        self.noises.extend(self.props.shots.take_noises());
    }

    pub fn end_of_frame(&mut self) {
        self.props.announcer.iter_mut().for_each(Announcer::end_of_frame);
        self.props.talk.iter_mut().for_each(Talk::end_of_frame);
        self.props.boss_bars.iter_mut().for_each(BossBars::end_of_frame);
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        let Props { shots, devices, fire, .. } = &self.props;
        shots.hums().chain(devices.hums()).chain(fire.iter().map(Fire::hum))
    }

    pub fn sparks(&self) -> usize {
        self.props.gestures.sparks
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        std::mem::take(&mut self.noises)
    }

    /// The crown goes to the head in `Update`, and the head to its body only after that, in `LateUpdate`.
    pub fn crown(&mut self, fight: &Fight, king: Option<u8>) {
        self.crown_at = king.and_then(|king| self.heads.get(&king).copied());
        self.heads = fight.seats.iter().filter_map(|seat| Some((seat.slot, fight.head(seat.slot)?))).collect();
    }

    pub fn loose(&self, lying: impl Iterator<Item = (Model, Affine3A)>) -> Loose<'_> {
        let Props { shots, devices, gestures, announcer, talk, boss_bars, .. } = &self.props;
        let texts = announcer.iter().map(Announcer::sheets).chain(talk.iter().flat_map(Talk::sheets));
        let texts = boss_bars.iter().flat_map(BossBars::sheets).chain(texts);
        let crown = self.crown_at.map(|at| (Model::Crown, Affine3A { translation: at.into(), ..self.props.crown }));
        Loose {
            models: lying.chain(shots.models()).chain(devices.models()).chain(crown).collect(),
            emitters: shots.emitters().chain(devices.emitters()).chain(gestures.emitters()).collect(),
            ribbons: shots.ribbons().chain(devices.ribbons()).collect(),
            sheets: texts.collect(),
            menu: Arc::default(),
        }
    }

    pub fn players(&self, fight: &Fight) -> Vec<Player> {
        let copies = self.copies.iter().map(|copy| copy.player.clone());
        fight.seats.iter().filter_map(|seat| self.player(fight, seat.slot)).chain(copies).collect()
    }

    fn player(&self, fight: &Fight, slot: u8) -> Option<Player> {
        Some(Player {
            limbs: fight.limbs(slot)?,
            head: fight.head(slot)?,
            color: self.color(slot),
            is_hurt: fight.is_hurt(slot),
            opacity: 1.0,
        })
    }
}

fn noise_of(fight: &Fight, slot: u8, event: &Event) -> Option<Noise> {
    Some(match event {
        Event::Jumped { .. } => Noise::Jumped,
        Event::Landed(_) => Noise::Landed,
        Event::Stepped => Noise::Stepped { strength: fight.fighter(slot)?.input.movement[0].abs() },
        Event::Swung(_) => Noise::Swung,
        Event::Struck { with: Piece::Limb(_) } => Noise::Struck { weapon: None },
        Event::Struck { with: Piece::Weapon } => Noise::Struck { weapon: Some(fight.held(slot)?.0) },
        Event::Clashed { with: Piece::Limb(_), .. } => Noise::Parried,
        Event::BlockStarted => Noise::BlockStarted,
        Event::FellOut { .. } => Noise::FellOut,
        Event::Died => Noise::Died,
        _ => return None,
    })
}
