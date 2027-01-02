#[derive(Clone, Debug, Default)]
pub struct DontBeRude {
    pub bad_words: Vec<Vec<String>>,
    pub good_words: Vec<String>,
}

fn to_lower(text: &str) -> String {
    text.chars().filter_map(|letter| letter.to_lowercase().next()).collect()
}

impl DontBeRude {
    /// .NET sorts by the language: letters come before their case, and a small one before a capital.
    pub fn new(mut bad_words: Vec<Vec<String>>, good_words: Vec<String>) -> Self {
        let by_the_language = |word: &String| {
            let capitals: Vec<bool> = word.chars().map(char::is_uppercase).collect();
            (to_lower(word), capitals)
        };
        for words in &mut bad_words {
            words.sort_by_cached_key(by_the_language);
        }
        Self { bad_words, good_words }
    }

    pub fn censor_string<'a>(&'a self, text: &'a str) -> &'a str {
        let lower = to_lower(text);
        let is_rude = |words: &Vec<String>| words.iter().any(|word| lower.contains(&to_lower(word)));
        self.bad_words.iter().position(is_rude).map_or(text, |kind| &self.good_words[kind])
    }
}
