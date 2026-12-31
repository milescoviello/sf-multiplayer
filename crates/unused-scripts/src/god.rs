use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_stage::{Coroutines, Yield};

#[derive(Clone, Debug)]
pub struct GodText {
    pub texts: String,
    pub importance: f32,
    pub delay: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Voice(i32),
    Shake(Vec3),
    Burst { start_size: f32, count: i32 },
    RingBurst(i32),
    RingBurstSmall(i32),
    Animation,
    WeaponSpawnParticles,
    Item { fly_up_after: f32, use_gravity: bool, more_force: Vec3 },
    ParticlesStop,
    StartLevelEvent,
}

#[derive(Clone, Copy, Debug)]
enum Then {
    TheFirstName,
    Name(usize),
    Text(usize),
    Announce,
    Spawn,
}

pub struct God {
    pub player_names: Vec<String>,
    pub god_text1: Vec<GodText>,
    pub voices: i32,
    pub text: String,
    pub text_color: [f32; 4],
    pub battle_volume: f32,
    pub calm_volume: f32,
    text_start_color: [f32; 4],
    has_spanwed_weapon: bool,
    coroutines: Coroutines<Then>,
}

pub trait InsideUnitSphere {
    fn inside_unit_sphere(&mut self, random: &mut UnityRandom) -> Vec3;
}

impl God {
    pub fn start(player_names: Vec<String>, god_text1: Vec<GodText>, voices: i32, text_color: [f32; 4]) -> Self {
        const BEFORE_THE_NAMES: f32 = 2.0;
        let mut coroutines = Coroutines::default();
        coroutines.wait(Yield::WaitForSeconds(BEFORE_THE_NAMES), Then::TheFirstName);
        Self {
            player_names,
            god_text1,
            voices,
            text: String::new(),
            text_color,
            battle_volume: 0.0,
            calm_volume: 0.0,
            text_start_color: text_color,
            has_spanwed_weapon: false,
            coroutines,
        }
    }

    pub fn update(
        &mut self,
        random: &mut UnityRandom,
        sphere: &mut impl InsideUnitSphere,
        delta_time: f32,
    ) -> Vec<Deed> {
        const FADES_BY: f64 = 0.5;
        const SWELLS_BY: f64 = 0.3_f32 as f64;
        self.coroutines.begin_a_frame(delta_time);
        let seconds = f64::from(delta_time);
        self.text_color[3] = (f64::from(self.text_color[3]) - seconds * FADES_BY) as f32;
        let (calm, battle) = if self.has_spanwed_weapon { (-SWELLS_BY, SWELLS_BY) } else { (SWELLS_BY, -SWELLS_BY) };
        let after = |volume: f32, by: f64| ((f64::from(volume) + seconds * by) as f32).clamp(0.0, 1.0);
        self.calm_volume = after(self.calm_volume, calm);
        self.battle_volume = after(self.battle_volume, battle);
        let due = self.coroutines.due_after_the_updates();
        due.into_iter().flat_map(|then| self.play_dialogues(then, random, sphere)).collect()
    }

    fn play_dialogues(
        &mut self,
        then: Then,
        random: &mut UnityRandom,
        sphere: &mut impl InsideUnitSphere,
    ) -> Vec<Deed> {
        const AT_A_NAME: f32 = 1.0;
        const BEFORE_THE_SPAWN: f32 = 0.15;
        let (said, next) = match then {
            Then::TheFirstName => (None, 0),
            Then::Name(index) => (Some((self.player_names[index].clone(), AT_A_NAME)), index + 1),
            Then::Text(index) => {
                let own = &self.god_text1[index];
                (Some((own.texts.clone(), own.importance)), self.player_names.len() + index + 1)
            }
            Then::Announce => {
                self.coroutines.wait(Yield::WaitForSeconds(BEFORE_THE_SPAWN), Then::Spawn);
                return vec![Deed::WeaponSpawnParticles];
            }
            Then::Spawn => return self.spawn(),
        };
        self.wait_for(next);
        let Some((text, strength)) = said else { return vec![] };
        self.text = text;
        self.burst(strength, random, sphere)
    }

    fn wait_for(&mut self, next: usize) {
        const BEFORE_A_NAME: f32 = 1.0;
        const BEFORE_THE_WEAPON: f32 = 3.0;
        let names = self.player_names.len();
        let (seconds, then) = if next < names {
            (BEFORE_A_NAME, Then::Name(next))
        } else if let Some(text) = self.god_text1.get(next - names) {
            (text.delay, Then::Text(next - names))
        } else {
            (BEFORE_THE_WEAPON, Then::Announce)
        };
        self.coroutines.wait(Yield::WaitForSeconds(seconds), then);
    }

    fn spawn(&mut self) -> Vec<Deed> {
        const PULLED_DOWN_BY: Vec3 = vec3(0.0, -200.0, 0.0);
        self.has_spanwed_weapon = true;
        let item = Deed::Item { fly_up_after: f32::INFINITY, use_gravity: false, more_force: PULLED_DOWN_BY };
        vec![item, Deed::ParticlesStop, Deed::StartLevelEvent]
    }

    fn burst(&mut self, strength: f32, random: &mut UnityRandom, sphere: &mut impl InsideUnitSphere) -> Vec<Deed> {
        const SHAKES_BY: f32 = 0.6;
        const LEAST_SIZE: f64 = 0.05_f32 as f64;
        const SIZE: f64 = 0.1_f32 as f64;
        let voice = random.range(0, self.voices);
        self.text_color = self.text_start_color;
        let shake = sphere.inside_unit_sphere(random) * strength * SHAKES_BY;
        let strength = f64::from(strength);
        let rings = (strength * 2.0) as i32;
        vec![
            Deed::Voice(voice),
            Deed::Shake(shake),
            Deed::Burst { start_size: (LEAST_SIZE + strength * SIZE) as f32, count: (strength * 200.0) as i32 },
            Deed::RingBurst(rings),
            Deed::RingBurstSmall(rings),
            Deed::Animation,
        ]
    }
}
