/// The runtime rounds down and goes one up from there, so what is a little below zero becomes 0 and not -0.
pub fn round(value: f64) -> f64 {
    let whole = value.floor();
    let rest = value - whole;
    let is_odd = whole.rem_euclid(2.0) > 0.0;
    if rest > 0.5 || rest >= 0.5 && is_odd { whole + 1.0 } else { whole }
}
