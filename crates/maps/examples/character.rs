use std::path::PathBuf;

fn main() -> Result<(), sf_maps::FormatError> {
    let data = PathBuf::from(std::env::args_os().nth(1).unwrap_or_default());
    let parts = sf_maps::character(&data)?;
    for (index, part) in parts.iter().enumerate() {
        if part.body.is_none() && part.colliders.is_empty() && part.scripts.is_empty() {
            continue;
        }
        let parent = part.parent.map(|parent| parts[parent].name.as_str());
        println!(
            "{index} {} in {parent:?} active {} layer {} at {:?} turned {:?} scale {:?}",
            part.name, part.active, part.layer, part.position, part.rotation, part.scale
        );
        if let Some(body) = &part.body {
            println!("    {body:?}");
        }
        for collider in &part.colliders {
            println!("    {collider:?}");
        }
        for joint in &part.joints {
            println!("    joint to {:?}: {:?}", joint.connected.map(|part| &parts[part].name), joint.joint);
        }
        for script in &part.scripts {
            let off = if script.enabled { "" } else { " (off)" };
            println!("    script {}{off} order {}", script.script.name, script.script.execution_order);
            for (name, value) in &script.values.fields {
                println!("        {name} = {value:?}");
            }
        }
    }
    Ok(())
}
