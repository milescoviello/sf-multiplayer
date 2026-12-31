use std::collections::BTreeSet;

const MAX_RECURSIONS: i32 = 4;
const OF_THE_GAME: &str = "Assembly-CSharp, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null";
const OF_THE_RUNTIME: &str = "mscorlib, Version=2.0.0.0, Culture=neutral, PublicKeyToken=b77a5c561934e089";
const ANYTHING: &str = "System.Object";

#[derive(Clone, Debug)]
pub struct Type {
    full_name: String,
    assembly: &'static str,
    shape: Shape,
}

#[derive(Clone, Debug)]
enum Shape {
    Primitive,
    Array(Box<Type>),
    Generic { arguments: Vec<Type>, fields: Vec<Type>, is_a_dictionary: bool },
    Class(Vec<Type>),
}

impl Type {
    pub fn primitive(name: &str) -> Self {
        Self { full_name: format!("System.{name}"), assembly: OF_THE_RUNTIME, shape: Shape::Primitive }
    }

    pub fn string() -> Self {
        let fields = vec![Self::primitive("Int32"), Self::primitive("Char")];
        Self { full_name: "System.String".into(), assembly: OF_THE_RUNTIME, shape: Shape::Class(fields) }
    }

    pub fn array_of(element: Self) -> Self {
        let (full_name, assembly) = (format!("{}[]", element.full_name), element.assembly);
        Self { full_name, assembly, shape: Shape::Array(Box::new(element)) }
    }

    fn generic(name: &str, arguments: Vec<Self>, fields: Vec<Self>, is_a_dictionary: bool) -> Self {
        let qualified = arguments.iter().map(|own| format!("[{}, {}]", own.full_name, own.assembly));
        let full_name = format!(
            "System.Collections.Generic.{name}`{}[{}]",
            arguments.len(),
            qualified.collect::<Vec<_>>().join(",")
        );
        Self { full_name, assembly: OF_THE_RUNTIME, shape: Shape::Generic { arguments, fields, is_a_dictionary } }
    }

    pub fn list_of(item: Self) -> Self {
        let fields = vec![Self::array_of(item.clone()), Self::primitive("Int32"), Self::primitive("Int32")];
        Self::generic("List", vec![item], fields, false)
    }

    pub fn dictionary_without_fields_of(key: Self, value: Self) -> Self {
        Self::generic("Dictionary", vec![key, value], vec![], true)
    }

    fn of_the_editor(name: &str, fields: Vec<Self>) -> Self {
        Self { full_name: format!("LevelEditor.{name}"), assembly: OF_THE_GAME, shape: Shape::Class(fields) }
    }

    pub fn custom_level() -> Self {
        let [float, int, flag] = ["Single", "Int32", "Boolean"].map(Self::primitive);
        let place = vec![float.clone(), float.clone()];
        let object =
            [place.clone(), place.clone(), place.clone(), vec![Self::string(), flag.clone(), int.clone()]].concat();
        let weapon = [place.clone(), vec![int.clone(), flag, int.clone()]].concat();
        let fields = vec![
            Self::array_of(Self::of_the_editor("SerializableVector2", place)),
            Self::list_of(Self::of_the_editor("SaveableLevelObject", object)),
            Self::list_of(Self::of_the_editor("SaveableWeaponObject", weapon)),
            float,
            int,
            Self::string(),
        ];
        Self::of_the_editor("CustomLevel", fields)
    }
}

#[derive(Clone, Debug)]
pub struct StronglyTypedBinder {
    allowed_types: BTreeSet<String>,
}

impl StronglyTypedBinder {
    pub fn compute_allowed_types(of: &Type) -> Self {
        let mut own = Self { allowed_types: BTreeSet::new() };
        own.add_allowed_types_recursive(of, 0);
        own
    }

    pub fn allowed_types(&self) -> impl Iterator<Item = &str> {
        self.allowed_types.iter().map(String::as_str)
    }

    pub fn bind_to_type(&self, type_name: &str) -> &str {
        self.allowed_types.get(type_name).map_or(ANYTHING, String::as_str)
    }

    fn add_allowed_types_recursive(&mut self, own: &Type, depth: i32) {
        if depth > MAX_RECURSIONS {
            return;
        }
        self.allowed_types.insert(own.full_name.clone());
        match &own.shape {
            Shape::Primitive => {}
            Shape::Array(element) => self.add_allowed_types_recursive(element, depth + 1),
            Shape::Class(fields) => self.add_all(fields, depth + 1),
            Shape::Generic { arguments, fields, is_a_dictionary } => {
                self.add_all(arguments, depth + 1);
                self.add_all(fields, depth + 1);
                if *is_a_dictionary {
                    let comparer = Type::generic("GenericEqualityComparer", arguments[..1].to_vec(), vec![], false);
                    let pair = Type::generic("KeyValuePair", arguments.clone(), arguments.clone(), false);
                    self.add_all(&[comparer, pair], MAX_RECURSIONS);
                }
            }
        }
    }

    fn add_all(&mut self, types: &[Type], depth: i32) {
        for own in types {
            self.add_allowed_types_recursive(own, depth);
        }
    }
}
