use crate::LogMessageType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjectId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoPrefab;

pub trait SingletonScene {
    fn find_objects_of_type(&self) -> Vec<ObjectId>;
    fn find_object_of_the_required_type(&self) -> Option<ObjectId>;
    fn create_game_object(&mut self, name: &str) -> ObjectId;
    fn instantiate_prefab(&mut self, name: &str) -> Result<Option<ObjectId>, NoPrefab>;
    fn is_alive(&self, object: ObjectId) -> bool;
    fn set_name(&mut self, game_object: ObjectId, name: &str);
    fn get_component(&self, game_object: ObjectId) -> Option<ObjectId>;
    fn add_component(&mut self, game_object: ObjectId) -> ObjectId;
    fn destroy_game_object_of(&mut self, component: ObjectId);
    fn destroy_component(&mut self, component: ObjectId);
    fn log(&mut self, message_type: LogMessageType, text: String);
}

#[derive(Clone, Copy, Debug)]
pub struct SingletonMonoBehavior {
    full_name: &'static str,
    required_component: Option<&'static str>,
    prefab: Option<&'static str>,
    instance: Option<ObjectId>,
    has_instance: bool,
}

impl SingletonMonoBehavior {
    pub const fn new(
        full_name: &'static str,
        required_component: Option<&'static str>,
        prefab: Option<&'static str>,
    ) -> Self {
        Self { full_name, required_component, prefab, instance: None, has_instance: false }
    }

    fn name(&self) -> &'static str {
        self.full_name.rsplit(['.', '+']).next().unwrap_or(self.full_name)
    }

    fn create_instance(&mut self, scene: &mut impl SingletonScene) {
        let game_object = if let Some(required) = self.required_component {
            let Some(found) = scene.find_object_of_the_required_type() else {
                let text = format!("Could not find object with required component {required}");
                scene.log(LogMessageType::Error, text);
                return;
            };
            found
        } else {
            scene.create_game_object(self.name())
        };
        scene.log(LogMessageType::Info, format!("Creating instance of singleton component {}", self.name()));
        self.instance = Some(scene.add_component(game_object));
        self.has_instance = true;
    }

    pub fn get_instance(&mut self, scene: &mut impl SingletonScene) -> Result<Option<ObjectId>, NoPrefab> {
        if self.has_instance {
            return Ok(self.instance);
        }
        let found = scene.find_objects_of_type();
        if let [first, rest @ ..] = found.as_slice() {
            self.instance = Some(*first);
            self.has_instance = true;
            if !rest.is_empty() {
                let text = "found; destroying all but the first.";
                let text = format!("Multiple instances of singleton {} {text}", self.full_name);
                scene.log(LogMessageType::Warning, text);
                for other in rest {
                    scene.destroy_game_object_of(*other);
                }
            }
        } else if let Some(prefab) = self.prefab {
            self.create_from_the_prefab(prefab, scene)?;
        } else {
            self.create_instance(scene);
        }
        Ok(self.instance)
    }

    fn create_from_the_prefab(&mut self, prefab: &str, scene: &mut impl SingletonScene) -> Result<(), NoPrefab> {
        let name = self.full_name;
        let Some(game_object) = scene.instantiate_prefab(prefab)? else {
            let text = format!("Could not find prefab {prefab} for singleton of type {name}.");
            scene.log(LogMessageType::Error, text);
            self.create_instance(scene);
            return Ok(());
        };
        scene.set_name(game_object, prefab);
        self.instance = scene.get_component(game_object);
        if self.instance.is_none() {
            let text = format!("There wasn't a component of type \"{name}\" inside prefab \"{prefab}\"");
            scene.log(LogMessageType::Warning, format!("{text}; creating one now."));
            self.instance = Some(scene.add_component(game_object));
            self.has_instance = true;
        }
        Ok(())
    }

    /// The engine gives every object that is destroyed the same number, so two of them pass for one.
    fn is_the_instance(&self, own: ObjectId, scene: &impl SingletonScene) -> bool {
        let alive = |object: &ObjectId| scene.is_alive(*object);
        self.instance.filter(alive) == Some(own).filter(alive)
    }

    pub fn enforce_singleton(&mut self, own: ObjectId, scene: &mut impl SingletonScene) -> Result<bool, NoPrefab> {
        if self.has_instance {
            for other in scene.find_objects_of_type() {
                if !self.is_the_instance(other, scene) {
                    scene.destroy_game_object_of(other);
                }
            }
        }
        self.get_instance(scene)?;
        Ok(self.is_the_instance(own, scene))
    }

    pub fn enforce_singleton_component(&self, own: ObjectId, scene: &mut impl SingletonScene) -> bool {
        let is_another = self.has_instance && !self.is_the_instance(own, scene);
        if is_another {
            scene.destroy_component(own);
        }
        !is_another
    }

    pub fn on_destroy(&mut self) {
        self.has_instance = false;
    }
}
