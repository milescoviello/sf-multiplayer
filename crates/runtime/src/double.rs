const DIGITS: i32 = 15;
const LARGEST: u64 = 10_u64.pow(DIGITS as u32);

/// The runtime rounds to 17 digits first and from there to 15.
pub fn double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if value.is_infinite() {
        return format!("{sign}Infinity");
    }
    if value.abs() <= 0.0 {
        return "0".into();
    }
    let (digits, exponent) = rounded_twice(value.abs());
    format!("{sign}{}", written(digits.trim_end_matches('0'), exponent))
}

fn rounded_twice(value: f64) -> (String, i32) {
    let scientific = format!("{value:.16e}");
    let (digits, exponent) = scientific.split_once('e').expect("an exponent");
    let digits: u64 = digits.replace('.', "").parse().expect("17 digits");
    let exponent: i32 = exponent.parse().expect("a number");
    let digits = (digits + 50) / 100;
    if digits == LARGEST { ("1".into(), exponent + 1) } else { (digits.to_string(), exponent) }
}

fn written(digits: &str, exponent: i32) -> String {
    let split = |at: usize| match digits.split_at(at) {
        (whole, "") => whole.to_owned(),
        (whole, rest) => format!("{whole}.{rest}"),
    };
    if !(-4..DIGITS).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{}E{sign}{:02}", split(1), exponent.abs());
    }
    let Ok(whole) = usize::try_from(exponent + 1) else {
        return format!("0.{digits:0>width$}", width = digits.len() + exponent.unsigned_abs() as usize - 1);
    };
    if whole == 0 {
        format!("0.{digits}")
    } else if whole >= digits.len() {
        format!("{digits:0<whole$}")
    } else {
        split(whole)
    }
}
