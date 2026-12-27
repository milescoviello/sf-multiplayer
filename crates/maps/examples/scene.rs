use std::path::PathBuf;
fn main() {
    let mut args = std::env::args().skip(1);
    let mut art = sf_maps::draw::Art::open(&PathBuf::from(args.next().unwrap())).unwrap();
    for number in args {
        let scene = art.scene(number.parse().unwrap()).unwrap();
        println!("== {number}: {} nodes", scene.nodes.len());
        for (i, node) in scene.nodes.iter().enumerate() {
            let depth = std::iter::successors(node.parent, |p| scene.nodes[*p].parent).count();
            if depth < 2 {
                println!(
                    "{}{i} {} {} at {:?} scale {:?} {:?}",
                    "  ".repeat(depth),
                    node.name,
                    if node.active { "" } else { "OFF" },
                    node.position,
                    node.scale,
                    node.scripts
                );
            }
        }
    }
}
