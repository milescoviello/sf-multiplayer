use std::collections::{BTreeMap, HashSet};

use super::calls::Calls;
use super::metadata::{Assembly, METHOD_DEF, TYPE_DEF, Tables, metadata};
use super::words::body;
use crate::unity::Result;

const NAMESPACES_OF_THE_GAME: [&str; 3] = ["", "LevelEditor", "Landfall.Network.Sockets"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Method {
    pub bytes: usize,
    pub is_called: bool,
}

pub type Methods = BTreeMap<String, BTreeMap<String, Method>>;

fn nested_name(assembly: &Assembly, class: usize) -> String {
    let mut name = assembly.types[class].name.clone();
    let mut outer = assembly.types[class].outer;
    while let Some(index) = outer {
        name = format!("{}.{}", assembly.types[index].name, name);
        outer = assembly.types[index].outer;
    }
    name
}

fn namespace_of(assembly: &Assembly, class: usize) -> &str {
    let mut root = class;
    while let Some(outer) = assembly.types[root].outer {
        root = outer;
    }
    &assembly.types[root].namespace
}

fn qualified_name(assembly: &Assembly, class: usize) -> String {
    let namespace = namespace_of(assembly, class);
    let name = nested_name(assembly, class);
    if namespace.is_empty() { name } else { format!("{namespace}.{name}") }
}

fn class_name(assembly: &Assembly, class: usize) -> String {
    if NAMESPACES_OF_THE_GAME.contains(&namespace_of(assembly, class)) {
        nested_name(assembly, class)
    } else {
        qualified_name(assembly, class)
    }
}

pub fn methods(file: &[u8], names_elsewhere: HashSet<String>) -> Result<Methods> {
    let calls = Calls::read(file, names_elsewhere)?;
    let (assembly, tables) = (Assembly::parse(file)?, Tables::open(metadata(file)?)?);
    let mut short_names: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for class in 0..assembly.types.len() {
        short_names.entry(class_name(&assembly, class)).or_default().push(class);
    }
    let mut qualified = BTreeMap::new();
    for classes in short_names.values().filter(|classes| classes.len() > 1) {
        for class in classes {
            qualified.insert(*class, qualified_name(&assembly, *class));
        }
    }
    let mut found = Methods::new();
    for class in 0..assembly.types.len() {
        let first = tables.row::<6>(TYPE_DEF, class)?[5];
        let is_last = class + 1 == assembly.types.len();
        let end = if is_last { tables.rows[METHOD_DEF] + 1 } else { tables.row::<6>(TYPE_DEF, class + 1)?[5] };
        let name = qualified.get(&class).cloned().unwrap_or_else(|| class_name(&assembly, class));
        let own = found.entry(name).or_default();
        for row in first..end {
            let [address, _, _, text] = tables.row(METHOD_DEF, row - 1)?;
            let method = tables.heaps.text(text)?;
            let bytes = if address == 0 { 0 } else { body(file, address)?.len() };
            let is_called = calls.knows(row, &method);
            let names = (1..).map(|number| if number == 1 { method.clone() } else { format!("{method}#{number}") });
            let free = names.into_iter().find(|name| !own.contains_key(name)).unwrap_or_default();
            own.insert(free, Method { bytes, is_called });
        }
    }
    Ok(found)
}
