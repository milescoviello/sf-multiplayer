#[derive(Clone, Debug, Default)]
pub struct DontBeRude {
    pub bad_words: Vec<Vec<String>>,
    pub good_words: Vec<String>,
}

fn to_lower(text: &str) -> String {
    text.chars().filter_map(|letter| letter.to_lowercase().next()).collect()
}

impl DontBeRude {
    pub fn censor_string<'a>(&'a self, text: &'a str) -> &'a str {
        let lower = to_lower(text);
        let is_rude = |words: &Vec<String>| words.iter().any(|word| lower.contains(&to_lower(word)));
        self.bad_words.iter().position(is_rude).map_or(text, |kind| &self.good_words[kind])
    }
}
