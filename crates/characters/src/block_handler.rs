use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, UnityRandom};
use sf_physics::math::Vec3;

use super::{Clips, FromScript, count};

use super::block_animation::BlockAnimation;
use super::fighter::rig::angle_degrees;
use super::fighter::{Brawl, Fighter};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BlockHandler {
    pub since_block_start: f32,
    pub is_blocking: bool,
    pub block_force: f32,
    pub(crate) block_angle: Vec3,
    pub(crate) since_a_block: f32,
    pub clips: i32,
    pub block_connect_clips: i32,
}

impl Default for BlockHandler {
    fn default() -> Self {
        Self {
            since_block_start: 1.0,
            is_blocking: false,
            block_force: 0.0,
            block_angle: Vec3::ZERO,
            since_a_block: 0.0,
            clips: 0,
            block_connect_clips: 0,
        }
    }
}

impl FromScript for BlockHandler {
    const SCRIPT: &'static str = "BlockHandler";

    fn from_values(values: &Record) -> Result<Self> {
        let (clips, block_connect_clips) = (count(values, "clips")?, count(values, "blockConnectClips")?);
        Ok(Self { clips, block_connect_clips, ..Self::default() })
    }
}

impl BlockHandler {
    pub(crate) fn update(&mut self, animation: &mut BlockAnimation, aim: Vec3, seconds: f32) {
        self.since_a_block += seconds;
        self.since_block_start += seconds;
        self.block_angle = aim;
        animation.is_blocking = self.is_blocking;
        self.block_force = animation.block_power;
        animation.update(seconds);
    }

    pub(crate) fn start_block(fighter: &mut Fighter, random: &mut UnityRandom) {
        const BETWEEN_BLOCKS: f32 = 0.3;
        let own = &mut fighter.block_handler;
        if own.is_blocking || fighter.fighting.counter < 0.0 || own.since_a_block < BETWEEN_BLOCKS {
            return;
        }
        (own.since_a_block, own.since_block_start, own.is_blocking) = (0.0, 0.0, true);
        fighter.shakes.push(fighter.aim.forward * 0.02);
        fighter.play_one_shot(random, Clips::Blocks, fighter.block_handler.clips, 1.0);
    }

    pub(crate) fn do_block(brawl: &mut Brawl, random: &mut UnityRandom, index: usize) {
        let fighter = &mut brawl.fighters[index];
        fighter.play_one_shot(random, Clips::BlockConnects, fighter.block_handler.block_connect_clips, 1.0);
        fighter.controller.remember_the_block(index, brawl.time_since_level_load);
    }

    pub(crate) fn end_block(&mut self) {
        self.is_blocking = false;
    }

    pub(crate) fn guards_against(&self, toward: Vec3) -> bool {
        const DEGREES_PER_FORCE: f32 = 40.0;
        angle_degrees(-self.block_angle, toward) < self.block_force * DEGREES_PER_FORCE
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::Vec3;

    use super::{BlockAnimation, BlockHandler};

    #[test]
    fn the_force_of_a_block_is_the_power_of_the_frame_before() {
        let mut animation = BlockAnimation::default();
        let mut own = BlockHandler { is_blocking: true, ..BlockHandler::default() };
        let forces = [(); 3].map(|()| {
            own.update(&mut animation, Vec3::ZERO, 0.25);
            own.block_force
        });
        assert_eq!(forces, [1.0, 0.875, 0.75]);
    }
}
