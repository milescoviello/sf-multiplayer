const DIGITS_OF_A_DOUBLE: i32 = 15;
const DIGITS_OF_A_SINGLE: i32 = 7;
const DIGITS_THAT_ARE_KEPT_AT_FIRST: i32 = 17;

pub fn double_to_string(value: f64) -> String {
    text_of(value, DIGITS_OF_A_DOUBLE)
}

pub fn single_to_string(value: f32) -> String {
    text_of(value.into(), DIGITS_OF_A_SINGLE)
}

fn special(value: f64) -> Option<String> {
    let sign = if value < 0.0 { "-" } else { "" };
    if value.is_nan() { Some("NaN".into()) } else { value.is_infinite().then(|| format!("{sign}Infinity")) }
}

fn text_of(value: f64, most_digits: i32) -> String {
    if let Some(name) = special(value) {
        return name;
    }
    if value.abs() <= 0.0 {
        return "0".into();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let (digits, exponent) = rounded_twice(value.abs(), most_digits);
    format!("{sign}{}", written(digits.to_string().trim_end_matches('0'), exponent, most_digits))
}

/// The runtime rounds to 17 digits first and from there to as many as it writes.
fn rounded_twice(value: f64, most_digits: i32) -> (u64, i32) {
    let scientific = format!("{value:.0$e}", DIGITS_THAT_ARE_KEPT_AT_FIRST as usize - 1);
    let (digits, exponent) = scientific.split_once('e').expect("an exponent");
    let digits: u64 = digits.replace('.', "").parse().expect("17 digits");
    let exponent: i32 = exponent.parse().expect("a number");
    let unit = 10_u64.pow((DIGITS_THAT_ARE_KEPT_AT_FIRST - most_digits).cast_unsigned());
    let digits = (digits + unit / 2) / unit;
    if digits == 10_u64.pow(most_digits.cast_unsigned()) { (digits / 10, exponent + 1) } else { (digits, exponent) }
}

fn written(digits: &str, exponent: i32, most_digits: i32) -> String {
    let split = |at: usize| match digits.split_at(at) {
        (whole, "") => whole.to_owned(),
        (whole, rest) => format!("{whole}.{rest}"),
    };
    if !(-4..most_digits).contains(&exponent) {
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

pub fn single_with_decimals(value: f32, decimals: u32) -> String {
    let value = f64::from(value);
    if let Some(name) = special(value) {
        return name;
    }
    let (digits, exponent) = if value.abs() > 0.0 { rounded_twice(value.abs(), DIGITS_OF_A_SINGLE) } else { (0, 0) };
    let below = DIGITS_OF_A_SINGLE - 1 - exponent - decimals.cast_signed();
    let units = if let Ok(zeros) = usize::try_from(-below) {
        format!("{digits}{}", "0".repeat(zeros))
    } else {
        let unit = 10_u64.checked_pow(below.unsigned_abs());
        unit.map_or(0, |unit| (digits + unit / 2) / unit).to_string()
    };
    let sign = if value < 0.0 && units != "0" { "-" } else { "" };
    let text = format!("{units:0>0$}", decimals as usize + 1);
    let (whole, rest) = text.split_at(text.len() - decimals as usize);
    if rest.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{rest}") }
}
