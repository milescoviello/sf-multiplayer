/// The profiles only use plain text, `.`, groups and alternatives of the regular expressions.
pub(crate) fn is_match(text: &str, pattern: &str) -> bool {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let plain = |pattern: &str| pattern.to_lowercase().chars().filter(|own| !"()".contains(*own)).collect();
    let mut alternatives = pattern.split('|').map(plain);
    alternatives.any(|wanted: Vec<char>| (0..=text.len()).any(|start| starts_with(&text[start..], &wanted)))
}

fn starts_with(text: &[char], wanted: &[char]) -> bool {
    let is_alike = |(own, wanted): (&char, &char)| *wanted == '.' && *own != '\n' || own == wanted;
    text.len() >= wanted.len() && text.iter().zip(wanted).all(is_alike)
}
