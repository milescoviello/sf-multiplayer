use sf_stage::Moment;

pub struct EnableAll<'a> {
    pub enable_on_awake: &'a [usize],
}

impl EnableAll<'_> {
    pub fn awake(&self, moment: &mut Moment) {
        let below = moment.all_below(moment.node);
        below.iter().filter(|node| self.enable_on_awake.contains(node)).for_each(|node| moment.set_active(*node, true));
    }
}

pub struct EnableObjectsOnAwake<'a> {
    pub objects: &'a [usize],
}

impl EnableObjectsOnAwake<'_> {
    pub fn awake(&self, moment: &mut Moment) {
        self.objects.iter().for_each(|node| moment.set_active(*node, true));
    }
}

pub struct EnableObjectEvent {
    pub obj: usize,
}

impl EnableObjectEvent {
    pub fn enable(&self, moment: &mut Moment) {
        moment.set_active(self.obj, true);
    }

    pub fn disable(&self, moment: &mut Moment) {
        moment.set_active(self.obj, false);
    }
}

pub struct EnableComponent<'a> {
    pub component_enabled: &'a mut bool,
}

impl EnableComponent<'_> {
    pub fn enable(&mut self) {
        *self.component_enabled = true;
    }

    pub fn disable(&mut self) {
        *self.component_enabled = false;
    }
}

pub struct DisableIfNetwork {
    pub disable_if_client_only: bool,
}

impl DisableIfNetwork {
    pub fn on_enable(&self, moment: &mut Moment) {
        if !moment.is_online() {
            moment.set_active(moment.node, true);
        } else if !self.disable_if_client_only || moment.is_guest() {
            moment.set_active(moment.node, false);
        }
    }

    pub fn check(&self, moment: &mut Moment) {
        self.on_enable(moment);
    }
}

pub struct SetRandomEnabledObjects {
    counter: f32,
}

impl Default for SetRandomEnabledObjects {
    fn default() -> Self {
        Self { counter: 10.0 }
    }
}

impl SetRandomEnabledObjects {
    pub fn update(&mut self, moment: &mut Moment) {
        self.counter -= moment.seconds;
        if self.counter < 0.0 {
            self.change_mode(moment);
        }
    }

    fn change_mode(&mut self, moment: &mut Moment) {
        const OFF_UP_TO: f32 = 0.9;
        self.counter = moment.draw_whole([10, 20]);
        let children = moment.children_of(moment.node);
        for child in &children {
            moment.set_active(*child, false);
        }
        for child in children {
            if moment.stage.random.value() > OFF_UP_TO {
                moment.set_active(child, true);
            }
        }
    }
}

pub struct EnableScriptIfActive<'a> {
    pub script_enabled: &'a mut bool,
}

impl EnableScriptIfActive<'_> {
    pub fn update(&mut self, is_the_weapon_active: bool) {
        *self.script_enabled = is_the_weapon_active;
    }
}

pub struct EnableIfAttacking<'a> {
    pub obj_active: &'a mut bool,
}

impl EnableIfAttacking<'_> {
    pub fn update(&mut self, is_attacking: bool) {
        *self.obj_active = is_attacking;
    }
}

#[derive(Default)]
pub struct EnableParticlesByRaycast {
    pub is_on: bool,
}

impl EnableParticlesByRaycast {
    pub fn update(&mut self, has_hit_something: bool, is_the_ray_active: bool, emits: &mut [bool]) {
        let is_on = has_hit_something && is_the_ray_active;
        if is_on != self.is_on {
            emits.fill(is_on);
            self.is_on = is_on;
        }
    }
}

#[derive(Default)]
pub struct AnyInputEvent {
    frames: i32,
}

impl AnyInputEvent {
    pub fn update(&mut self, buttons_were_pressed: impl IntoIterator<Item = bool>, any_key: bool) -> bool {
        const FRAMES_BEFORE_IT_LISTENS: i32 = 5;
        let is_invoked = (buttons_were_pressed.into_iter().any(|was_pressed| was_pressed) || any_key)
            && self.frames > FRAMES_BEFORE_IT_LISTENS;
        self.frames += 1;
        is_invoked
    }
}
