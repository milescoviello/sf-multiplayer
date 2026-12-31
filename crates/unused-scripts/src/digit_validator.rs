pub fn validate(position: &mut usize, letter: char) -> Option<char> {
    let is_a_digit = letter.is_ascii_digit();
    *position += usize::from(is_a_digit);
    is_a_digit.then_some(letter)
}
