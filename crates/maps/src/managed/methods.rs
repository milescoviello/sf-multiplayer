use std::collections::BTreeMap;

use super::metadata::{Assembly, METHOD_DEF, TYPE_DEF, Tables, metadata};
use super::words::body;
use crate::unity::Result;

const ONLY_RETURNS: usize = 1;
const READS_OR_WRITES_ONE_FIELD: usize = 8;
const NAMESPACES_OF_THE_GAME: [&str; 3] = ["", "LevelEditor", "Landfall.Network.Sockets"];

type BytesByMethod = BTreeMap<String, usize>;
pub type Methods = BTreeMap<String, BytesByMethod>;

fn made_for(name: &str) -> Option<&str> {
    name.strip_prefix('<')?.split_once('>').map(|(method, _)| method)
}

fn is_of_the_game(assembly: &Assembly, class: usize) -> bool {
    let class = &assembly.types[class];
    class
        .outer
        .map_or_else(|| NAMESPACES_OF_THE_GAME.contains(&&*class.namespace), |outer| is_of_the_game(assembly, outer))
}

/// The compiler moves the body of a coroutine and what a closure holds into classes inside the method's class.
fn owner(assembly: &Assembly, class: usize) -> (String, Option<&str>) {
    let own = &assembly.types[class];
    let made = made_for(&own.name);
    let Some(outer) = own.outer else { return (own.name.clone(), made) };
    let (outer, made_outside) = owner(assembly, outer);
    match made_outside.or(made) {
        Some(method) => (outer, Some(method)),
        None => (format!("{outer}.{}", own.name), None),
    }
}

fn is_left_to_the_compiler(method: &str) -> bool {
    ["Reset", "Dispose", ".ctor", ".cctor"].contains(&method) || method.contains("get_Current")
}

fn does_nothing_of_its_own(method: &str, size: usize) -> bool {
    let is_accessor = ["get_", "set_", "add_", "remove_"].iter().any(|start| method.starts_with(start));
    method.starts_with('.') || size <= ONLY_RETURNS || is_accessor && size <= READS_OR_WRITES_ONE_FIELD
}

pub fn methods(file: &[u8]) -> Result<Methods> {
    let (assembly, tables) = (Assembly::parse(file)?, Tables::open(metadata(file)?)?);
    let mut found = Methods::new();
    let mut parts = Vec::new();
    for class in (0..assembly.types.len()).filter(|class| is_of_the_game(&assembly, *class)) {
        let (name, made) = owner(&assembly, class);
        let first = tables.row::<6>(TYPE_DEF, class)?[5];
        let is_last = class + 1 == assembly.types.len();
        let end = if is_last { tables.rows[METHOD_DEF] + 1 } else { tables.row::<6>(TYPE_DEF, class + 1)?[5] };
        let own = found.entry(name.clone()).or_default();
        for row in first..end {
            let [address, _, _, text] = tables.row(METHOD_DEF, row - 1)?;
            if address == 0 {
                continue;
            }
            let (method, size) = (tables.heaps.text(text)?, body(file, address)?.len());
            match made.or_else(|| made_for(&method)) {
                Some(maker) if !is_left_to_the_compiler(&method) => {
                    parts.push((name.clone(), maker.to_owned(), size));
                }
                Some(_) => {}
                None if does_nothing_of_its_own(&method, size) => {}
                None => {
                    let names =
                        (1..).map(|number| if number == 1 { method.clone() } else { format!("{method}#{number}") });
                    let free = names.into_iter().find(|name| !own.contains_key(name)).unwrap_or_default();
                    own.insert(free, size);
                }
            }
        }
    }
    for (class, method, size) in parts {
        if let Some(whole) = found.get_mut(&class).and_then(|own| own.get_mut(&method)) {
            *whole += size;
        }
    }
    found.retain(|_, own| !own.is_empty());
    Ok(found)
}
