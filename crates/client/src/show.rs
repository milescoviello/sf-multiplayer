use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_characters::{Burst, Event, Piece};
use sf_maps::draw::Art;

use crate::announcer::Announcer;
use crate::devices::{Devices, Lit};
use crate::fight::{Fight, SawHit, drawn};
use crate::figure::in_hand;
use crate::gestures::{Gesture, Gestures};
use crate::hums::Fire;
use crate::journey::Journey;
use crate::noises::{Hum, Noise, Sounding};
use crate::painter::{Loose, MapNow};
use crate::place::Placed;
use crate::render::Player;
use crate::shots::Shots;
use crate::talk::Talk;
use crate::walls::Walls;
use crate::weapons::{Model, Weapons};

pub struct Props {
    pub colors: Vec<[f32; 4]>,
    pub weapons: Weapons,
    pub shots: Shots,
    pub devices: Devices,
    pub gestures: Gestures,
    pub edges: Walls,
    pub announcer: Option<Announcer>,
    pub talk: Option<Talk>,
    pub journey: Option<Journey>,
    pub crown: Affine3A,
    pub fire: Option<Fire>,
}

impl Props {
    pub fn of(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let (gravity, edges) = (art.gravity()?, art.edges()?);
        let shots = art.shots()?;
        let (_, pictures) = art.makes()?;
        let drawn = Shots::new(&shots, &pictures, gravity);
        let character = art.character()?;
        let devices = Devices::new(&shots, &pictures, &in_hand(&character), drawn.sparks, gravity);
        Ok(Self {
            colors: art.player_colors()?,
            weapons: Weapons::new(&art.dropped_weapons()?),
            gestures: Gestures::new(&character, devices.sparks, gravity),
            devices,
            shots: drawn,
            edges: Walls::of(&edges, &Placed::of(&edges)),
            announcer: Some(Announcer::new(art)?),
            talk: Some(Talk::new(art)?),
            journey: Some(Journey::new(art.travel()?)),
            fire: Some(Fire::new(art.fire()?)),
            crown: Affine3A::from_quat(Quat::from_array(art.crown()?.nodes[0].rotation)),
        })
    }
}

pub trait Played {
    fn maps(&self) -> [Option<MapNow>; 2];
    fn map_slid_to(&self) -> Option<Vec3>;
    fn follow(&mut self, world: &[Affine3A]);
    fn take_noises(&mut self) -> Vec<Sounding>;
    fn hums(&self) -> Vec<Hum>;
    fn shaken_by(&self) -> Vec2;
    fn loose(&self) -> Loose<'_>;
    fn players_shown(&self) -> Vec<Player>;
}

pub struct Show {
    pub props: Props,
    pub king: Option<u8>,
    crown_at: Option<Vec3>,
    heads: HashMap<u8, Vec3>,
    noises: Vec<Sounding>,
    saw_hits: Vec<SawHit>,
}

impl Show {
    pub fn new(props: Props) -> Self {
        Self { props, king: None, crown_at: None, heads: HashMap::new(), noises: vec![], saw_hits: vec![] }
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

    pub fn tell(&mut self, fight: &Fight, slot: u8, event: &Event) {
        if let Some(noise) = noise_of(fight, slot, event) {
            self.sound(slot, noise);
        }
        match event {
            Event::Blocked { target, .. } | Event::Deflected { target } => {
                fight.slot_of(*target).into_iter().for_each(|slot| self.block(fight, slot));
            }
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
        self.props.shots.follow(&fight.brawl.volleys, bursts, seconds);
        let hits = std::mem::take(&mut self.saw_hits);
        let things: Vec<_> = fight.made().chain(fight.in_hands(&hits)).collect();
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
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        let Props { shots, devices, fire, .. } = &self.props;
        shots.hums().chain(devices.hums()).chain(fire.iter().map(Fire::hum))
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        std::mem::take(&mut self.noises)
    }

    /// The crown goes to the head in `Update`, and the head to its body only after that, in `LateUpdate`.
    pub fn crown(&mut self, fight: &Fight, king: Option<u8>) {
        self.king = king;
        self.crown_at = king.and_then(|king| self.heads.get(&king).copied());
        self.heads = fight.seats.iter().filter_map(|seat| Some((seat.slot, fight.head(seat.slot)?))).collect();
    }

    pub fn loose(&self, lying: impl Iterator<Item = (Model, Affine3A)>) -> Loose<'_> {
        let Props { shots, devices, gestures, announcer, talk, .. } = &self.props;
        let texts = announcer.iter().map(Announcer::sheets).chain(talk.iter().flat_map(Talk::sheets));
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
        let player = |slot: u8| {
            Some(Player {
                limbs: fight.limbs(slot)?,
                head: fight.head(slot)?,
                color: self.color(slot),
                is_hurt: fight.is_hurt(slot),
            })
        };
        fight.seats.iter().filter_map(|seat| player(seat.slot)).collect()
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
