use super::{Art, Node, Scene};
use crate::extract::hierarchy::Hierarchy;
use crate::extract::start_scene::{DRAWN_WITH_THE_ROOM, list, pointers, reference};
use crate::extract::{MAIN_SCENE, PRESENT, prefabs};
use crate::managed::Value;
use crate::unity::{Pointer, Result, fail};

impl Art {
    pub fn character(&mut self) -> Result<Scene> {
        let character = self.character_prefab()?;
        self.read(&character)
    }

    pub fn wings(&mut self) -> Result<Vec<Scene>> {
        let character = self.character_prefab()?;
        let whole = self.read(&character)?;
        let (_, script) = character.find_script("SetMovementAbility")?;
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let Value::List(abilities) = settings.get("abilities")? else { return fail("no list of abilities") };
        let wings = abilities.iter().map(|ability| {
            let Value::Record(ability) = ability else { return fail("an ability without settings") };
            let (Value::List(objects), Value::Reference(material)) = (ability.get("objects")?, ability.get("wingMat")?)
            else {
                return fail("an ability without wings");
            };
            let [Value::Reference(object)] = objects[..] else { return fail("wings that are not one object") };
            let Some(root) = character.owner(&self.files, &script.at, object)? else { return fail("no wings") };
            let material = self.material(&script.at, *material)?;
            let mut wings = whole.copy_of(root);
            wings.particles.iter_mut().for_each(|particles| particles.look.material = material);
            Ok(wings)
        });
        wings.collect()
    }

    pub(super) fn character_prefab(&self) -> Result<Hierarchy> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        Hierarchy::prefab(&self.files, &prefabs(&self.files, &main)?.character)
    }

    pub fn presents(&mut self) -> Result<Vec<Scene>> {
        let present = Hierarchy::prefab(&self.files, &self.files.resource(PRESENT)?)?;
        let mut hung = self.read(&present)?;
        let root =
            Node { position: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], ..hung.nodes[0].clone() };
        for node in &mut hung.nodes {
            node.parent = Some(node.parent.map_or(0, |parent| parent + 1));
        }
        hung.nodes.insert(0, root);
        hung.drawables.iter_mut().for_each(|drawable| drawable.node += 1);
        let (_, script) = present.find_script("RandomMaterial")?;
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let wrapped = list(&settings, "PossibleMaterials")?.iter().map(|paper| {
            let Value::Reference(paper) = paper else { return fail("a paper that is no material") };
            let paper = self.material(&script.at, *paper)?;
            let mut present = hung.copy_of(0);
            present.drawables.iter_mut().for_each(|drawable| drawable.materials = vec![paper]);
            Ok(present)
        });
        wrapped.collect()
    }

    pub(super) fn prefab(&mut self, object: &Pointer) -> Result<Scene> {
        let hierarchy = Hierarchy::prefab(&self.files, object)?;
        self.read(&hierarchy)
    }

    pub fn room_or_map(&mut self, level: u32) -> Result<Scene> {
        if level == 0 { self.waiting_room() } else { self.scene(level) }
    }

    pub fn camera_rig(&mut self) -> Result<Scene> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let rig = main.branch(&self.files, "RigidCam")?;
        self.read(&rig)
    }

    fn waiting_room(&mut self) -> Result<Scene> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let mut room = Hierarchy::default();
        for name in DRAWN_WITH_THE_ROOM {
            room.extend(main.branch(&self.files, name)?);
        }
        for object in self.what_the_room_switches_on(&main)? {
            if let Some(node) = room.node_of(&object) {
                room.nodes[node].object.active = true;
            }
        }
        self.read(&room)
    }

    fn what_the_room_switches_on(&self, main: &Hierarchy) -> Result<Vec<Pointer>> {
        let (_, online_room) = main.find_script("OnlineRoom")?;
        let settings = self.settings.read(&self.files, &online_room.at)?.values;
        let mut switched_on = pointers(&self.files, &online_room.at, list(&settings, "enable")?)?;
        for script in main.nodes.iter().flat_map(|node| &node.components) {
            if script.script.as_deref() == Some("EnableObject") {
                let settings = self.settings.read(&self.files, &script.at)?.values;
                switched_on.extend(self.files.follow(&script.at, reference(&settings, "go")?)?);
            }
        }
        Ok(switched_on)
    }

    pub fn player_materials(&mut self) -> Result<Vec<usize>> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (_, handler) = main.find_script("ControllerHandler")?;
        let settings = self.settings.read(&self.files, &handler.at)?.values;
        let Value::List(materials) = settings.get("colors")? else { return fail("no list of player colours") };
        let own = materials.iter().map(|material| {
            let Value::Reference(material) = material else { return fail("a player colour that is not a material") };
            self.material(&handler.at, *material)?.map_or_else(|| fail("a player without a colour"), Ok)
        });
        own.collect()
    }

    pub fn player_colors(&mut self) -> Result<Vec<[f32; 4]>> {
        let own = self.player_materials()?.into_iter();
        Ok(own.map(|own| self.materials.items[own].color("_Color").unwrap_or([1.0; 4])).collect())
    }
}
