use crate::health_handler::HealthHandler;

#[derive(Clone, Copy, Debug, Default)]
pub struct SetColorWhenDamaged {
    pub is_red: bool,
}

impl SetColorWhenDamaged {
    pub(crate) fn update(&mut self, health: &HealthHandler) {
        const STAYS_RED_FOR: f32 = 0.1;
        self.is_red = health.since_damage < STAYS_RED_FOR;
    }
}
