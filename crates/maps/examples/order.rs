use std::path::PathBuf;

fn main() -> Result<(), sf_maps::FormatError> {
    let data = PathBuf::from(std::env::args_os().nth(1).unwrap_or_default());
    let mut orders = sf_maps::script_execution_orders(&data)?;
    orders.sort_unstable();
    for (name, order) in orders {
        println!("{order}\t{name}");
    }
    Ok(())
}
