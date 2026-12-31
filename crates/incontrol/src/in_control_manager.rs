use crate::utility::is_zero;
use crate::{Input, InputError, InputManager, InputManagerOptions, LogMessage, LogMessageType, VersionInfo};

#[derive(Clone, Debug)]
pub struct InControlManager {
    pub log_debug_info: bool,
    pub invert_y_axis: bool,
    pub use_fixed_update: bool,
    pub dont_destroy_on_load: bool,
    pub suspend_in_background: bool,
    pub enable_i_cade: bool,
    pub enable_x_input: bool,
    pub x_input_override_update_rate: bool,
    pub x_input_update_rate: i32,
    pub x_input_override_buffer_size: bool,
    pub x_input_buffer_size: i32,
    pub enable_native_input: bool,
    pub native_input_enable_x_input: bool,
    pub native_input_prevent_sleep: bool,
    pub native_input_override_update_rate: bool,
    pub native_input_update_rate: i32,
    pub custom_profiles: Vec<String>,
    hears_of_scenes: bool,
}

impl Default for InControlManager {
    fn default() -> Self {
        Self {
            log_debug_info: false,
            invert_y_axis: false,
            use_fixed_update: false,
            dont_destroy_on_load: false,
            suspend_in_background: false,
            enable_i_cade: false,
            enable_x_input: false,
            x_input_override_update_rate: false,
            x_input_update_rate: 0,
            x_input_override_buffer_size: false,
            x_input_buffer_size: 0,
            enable_native_input: false,
            native_input_enable_x_input: true,
            native_input_prevent_sleep: false,
            native_input_override_update_rate: false,
            native_input_update_rate: 0,
            custom_profiles: vec![],
            hears_of_scenes: false,
        }
    }
}

impl InControlManager {
    fn options(&self) -> InputManagerOptions {
        let at_least_none = |number: i32| number.max(0).cast_unsigned();
        InputManagerOptions {
            invert_y_axis: self.invert_y_axis,
            suspend_in_background: self.suspend_in_background,
            enable_i_cade: self.enable_i_cade,
            enable_x_input: self.enable_x_input,
            x_input_update_rate: at_least_none(self.x_input_update_rate),
            x_input_buffer_size: at_least_none(self.x_input_buffer_size),
            enable_native_input: self.enable_native_input,
            native_input_enable_x_input: self.native_input_enable_x_input,
            native_input_prevent_sleep: self.native_input_prevent_sleep,
            native_input_update_rate: at_least_none(self.native_input_update_rate),
        }
    }

    pub fn on_enable(
        &mut self,
        is_the_only_one: bool,
        manager: &mut InputManager,
        input: &impl Input,
    ) -> Result<(), InputError> {
        if !is_the_only_one {
            return Ok(());
        }
        manager.options = self.options();
        if manager.setup_internal(input)? {
            if self.log_debug_info {
                let version = VersionInfo::in_control_version();
                manager.logs.log_to_the_engine(LogMessageType::Info, format!("InControl (version {version})"));
                manager.logs.logger.is_listened_to = true;
            }
            manager.attach_devices_with_profiles(&self.custom_profiles);
        }
        self.hears_of_scenes = true;
        Ok(())
    }

    pub fn hears_of_scenes(&self) -> bool {
        self.hears_of_scenes
    }

    pub fn on_disable(&mut self, is_the_instance: bool, manager: &mut InputManager, input: &impl Input) {
        self.hears_of_scenes = false;
        if is_the_instance {
            manager.reset_internal(input);
        }
    }

    pub fn update(&self, time_scale: f32, manager: &mut InputManager, input: &impl Input) -> Result<bool, InputError> {
        let is_its_turn = !self.use_fixed_update || is_zero(time_scale);
        if is_its_turn { manager.update_internal(input) } else { Ok(false) }
    }

    pub fn fixed_update(&self, manager: &mut InputManager, input: &impl Input) -> Result<bool, InputError> {
        if self.use_fixed_update { manager.update_internal(input) } else { Ok(false) }
    }

    pub fn on_scene_was_loaded(manager: &mut InputManager, input: &impl Input) -> Result<bool, InputError> {
        manager.on_level_was_loaded(input)
    }

    pub fn log_message(manager: &mut InputManager, LogMessage { text, message_type }: LogMessage) {
        manager.logs.log_to_the_engine(message_type, text);
    }
}
