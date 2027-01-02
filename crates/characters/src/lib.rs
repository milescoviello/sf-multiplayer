use sf_maps::managed::{Record, ScriptSettings};
use sf_maps::{CharacterPart, Curve, Result, fail};

mod anatomy;
mod animations;
#[cfg(test)]
#[path = "../../game/tests/scripts/answers.rs"]
mod answers;
mod armory;
mod fighter;
mod glue;
#[cfg(feature = "puppet")]
pub mod puppet;

#[cfg(test)]
mod a_snake_hunts;
mod add_circular_force;
mod add_force_by_wobble;
mod add_force_over_time;
mod add_force_when_looking_down;
mod add_shake;
mod ai;
mod attach_object;
mod balance;
mod beam;
mod black_hole;
mod block_animation;
mod block_handler;
mod blunt_collision;
mod body_part;
mod bomb_spawn;
mod boss_health;
mod boss_timer;
mod bow_handler;
#[cfg(test)]
mod bullets_hit;
mod character_information;
mod character_stats;
mod check_for_ground_collision;
mod collision_damage;
#[cfg(test)]
mod computer_players;
mod controller;
mod controller_achievements;
mod count_down;
#[cfg(test)]
#[path = "../../game/tests/scripts/curves.rs"]
mod curves;
mod devices;
#[cfg(test)]
#[path = "../../game/tests/scripts/dice.rs"]
mod dice;
mod drag_handler;
mod end_of_the_round;
mod explosion;
#[cfg(test)]
mod fighters_grab;
#[cfg(test)]
mod fighters_hurt_each_other;
mod fighting;
#[cfg(test)]
mod fights_over_the_network;
mod foot_dust;
mod force_rotation;
mod grab_handler;
mod grabber;
mod gravity;
mod health_handler;
mod hip;
mod hoard_handler;
mod inside_unit_sphere;
mod is_being_thrown;
mod joint_animation;
mod keep_up_using_dot;
mod kill_all_out_of_range;
mod killing_floor;
mod levels;
mod loose;
mod memory_bucket;
mod movement;
mod network;
mod one_shot;
mod projectile_bounce;
mod projectile_collision;
mod punch_force;
mod ray_cast_forward;
mod reach_for_player;
pub mod recorded;
mod remove_ai;
mod rigidbody_movement;
mod rigidbody_settings;
mod rotation;
pub mod saw;
mod scenes;
#[cfg(test)]
mod scripts_of_fighters;
mod set_color_when_damaged;
mod set_movement_ability;
mod shaking;
mod shots;
mod snake;
mod snake_ai;
mod solid_shot;
mod spawn_object;
mod spin;
mod standing;
pub mod stay_in_dimension;
mod steam_stats_and_achievements;
mod step_controller;
mod sticky_object;
mod thrown_weapon;
mod trigger_damage_once;
mod value_animation;
mod weapon;
mod weapon_events;
mod weapon_pick_up;
#[cfg(test)]
mod weapons_shoot;
#[cfg(test)]
mod weapons_that_lie;
#[cfg(test)]
mod what_a_limb_meets;
mod wings;
mod zones;

pub use anatomy::{Anatomy, Limb};
pub use armory::{Armament, Leftover};
pub use character_stats::CharacterStats;
pub use fighter::{Aim, Brawl, Event, Fighter, FightingState, Held, Input, Moment, Piece, PushKind, Report, Underway};

pub use add_circular_force::AddCircularForce;
pub use add_force_by_wobble::AddForceByWobble;
pub use add_force_over_time::{AddForceOverTime, Direction};
pub use add_force_when_looking_down::AddForceWhenLookingDown;
pub use add_shake::AddShake;
pub use ai::{AI, Acts, Surroundings, Target};
pub use balance::Balance;
pub use black_hole::BlackHole;
pub use block_animation::{BlockAnimation, Tint};
pub use block_handler::BlockHandler;
pub use body_part::BodyPart;
pub use bomb_spawn::BombSpawn;
pub use boss_health::BossHealth;
pub use boss_timer::{BossTimer, PhaseText};
pub use bow_handler::BowHandler;
pub use character_information::CharacterInformation;
pub use check_for_ground_collision::CheckForGroundCollision;
pub use controller::{Controller, MovementStateEnum};
pub use controller_achievements::{CounterChanged, EMemoryBucketType};
pub use count_down::CountDown;
pub use devices::{Device, Scorch, Source};
pub use drag_handler::DragHandler;
pub use end_of_the_round::EndOfTheRound;
pub use explosion::{Blast, Explosion};
pub use fighting::{Fighting, MoveTheseAsWell};
pub use force_rotation::ForceRotation;
pub use grab_handler::{Characters, GrabHandler, Grabbed, Holds, Thrown};
pub use grabber::{Collision, Grabber, Joint};
pub use health_handler::{Damage, DamageType, HealthHandler, HealthOptions, KILLING_BLOW};
pub use hip::Hip;
pub use hoard_handler::{Ground, HoardHandler};
pub use inside_unit_sphere::inside_unit_sphere;
pub use is_being_thrown::{Blow, IsBeingThrown, StruckByAThing};
pub use joint_animation::JointAnimation;
pub use keep_up_using_dot::{KeepUpUsingDot, torgueForceDir};
pub use levels::{MAP, News, Thing};
pub use loose::{Empty, Loose, Toss};
pub use memory_bucket::{BlockData, InvalidCast, Kind, Memory, MemoryBucket, Remembered};
pub use movement::Movement;
pub use network::SnakeShot;
pub use one_shot::{Clips, OneShot, Tone};
pub use projectile_collision::ProjectileCollision;
pub use punch_force::PunchForce;
pub use reach_for_player::{Pulls, ReachForPlayer};
pub use remove_ai::{Leaves, RemoveAI};
pub use rigidbody_movement::RigidbodyMovement;
pub use rigidbody_settings::RigidbodySettings;
pub use rotation::Rotation;
pub use saw::{Saw, SawState};
pub use scenes::START;
pub use set_color_when_damaged::{SetColorWhenDamaged, shows_damage};
pub use set_movement_ability::{MovementAbility, SetMovementAbility};
pub use shots::{Bullet, BulletState, Burst, BurstKind, Flight, OnHit, Shot, Volley};
pub use snake::Mind;
pub use snake_ai::SnakeAI;
pub use solid_shot::SolidShot;
pub use spin::Spin;
pub use standing::Standing;
pub use steam_stats_and_achievements::{
    AchievementData, EAchievement, ELevelGroup, EResult, SteamStatsAndAchievements, SteamUserStats, UserStatsRequest,
};
pub use step_controller::StepController;
pub use thrown_weapon::{Hit, Outcome, Struck, ThrownWeapon};
pub use value_animation::{ValueAnimation, ValueCurve};
pub use weapon::{NetworkShot, Weapon};
pub use weapon_events::{CalledPart, WeaponEvents, WeaponPart};
pub use weapon_pick_up::{PickedUp, WeaponPickUp};
pub use wings::Wings;
pub use zones::{Effect, Reach, Trigger, Zone};

pub trait FromScript: Sized {
    const SCRIPT: &'static str;

    fn from_values(values: &Record) -> Result<Self>;
}

pub fn read<S: FromScript>(part: &CharacterPart) -> Result<Option<S>> {
    let Some(ScriptSettings { values, .. }) =
        part.scripts.iter().find(|script| script.script.name.as_ref() == S::SCRIPT)
    else {
        return Ok(None);
    };
    S::from_values(values).map(Some)
}

fn curve(values: &Record, name: &str) -> Result<Curve> {
    values.curve(name).cloned()
}

fn count(values: &Record, name: &str) -> Result<i32> {
    match values.get(name)? {
        sf_maps::managed::Value::List(items) => Ok(items.len() as i32),
        other => fail(format!("{name} is {other:?}, not a list")),
    }
}

fn records<'a>(values: &'a Record, name: &str) -> Result<Vec<&'a Record>> {
    match values.get(name)? {
        sf_maps::managed::Value::List(items) => items
            .iter()
            .map(|item| match item {
                sf_maps::managed::Value::Record(record) => Ok(record),
                other => fail(format!("{name} holds {other:?}, not a record")),
            })
            .collect(),
        other => fail(format!("{name} is {other:?}, not a list")),
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::character;

    use super::{CharacterInformation, Fighting, GrabHandler, Movement, Standing, read};

    #[test]
    #[ignore = "needs the game's files in SF_GAME_DATA"]
    fn the_root_carries_the_scripts_a_character_always_has() {
        let data = std::path::PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
        let root = &character(&data).expect("the character")[0];
        assert!(read::<Movement>(root).expect("Movement").is_some());
        assert!(read::<Standing>(root).expect("Standing").is_some());
        assert!(read::<Fighting>(root).expect("Fighting").is_some());
        assert!(read::<GrabHandler>(root).expect("GrabHandler").is_some());
        assert!(read::<CharacterInformation>(root).expect("CharacterInformation").is_some());
    }
}
