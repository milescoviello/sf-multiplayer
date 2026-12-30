use std::collections::BTreeMap;
use std::fmt::Write;

use crate::report::{AROUND_IT, CODE, Count, GAME, Kind, Report, State};

type Known<'a> = BTreeMap<[&'a str; 3], (State, Kind)>;

fn known(report: &Report) -> Known<'_> {
    let mut found = BTreeMap::new();
    for section in &report.sections {
        for group in &section.groups {
            for part in &group.parts {
                found.insert([&section.title, &group.name, &part.name].map(String::as_str), (part.state, section.kind));
            }
        }
    }
    found
}

fn totals(words: &str, kinds: &[Kind], base: &Report, head: &Report) -> String {
    let (before, after) = (base.count(kinds), head.count(kinds));
    let one = |Count { done, runs, uncalled, all }: Count| {
        let uncalled = if uncalled == 0 { String::new() } else { format!(", {uncalled} never called") };
        format!("{done} of {all}, {runs} running{uncalled}")
    };
    if before == after {
        format!("- {words}: {}\n", one(after))
    } else {
        format!("- {words}: {} → **{}**\n", one(before), one(after))
    }
}

pub fn compare(base: &Report, head: &Report) -> Option<String> {
    const MOST_LISTED: usize = 60;
    let (before, after) = (known(base), known(head));
    let mut lists: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, (state, kind)) in &after {
        let words = |state: &State| state.words(*kind);
        let line = match before.get(name) {
            Some((old, _)) if old == state => continue,
            Some((old, _)) => format!("{}: {} → {}", name.join(" / "), words(old), words(state)),
            None => format!("{}: {}", name.join(" / "), words(state)),
        };
        let heading = match before.get(name) {
            Some((old, _)) if state < old => "Further than before",
            Some(_) => "**Worse than before**",
            None => "New in the list",
        };
        lists.entry(heading).or_default().push(line);
    }
    let gone = before.keys().filter(|name| !after.contains_key(*name)).map(|name| name.join(" / "));
    lists.entry("No longer in the list").or_default().extend(gone);
    lists.retain(|_, lines| !lines.is_empty());
    if lists.is_empty() {
        return None;
    }
    let mut text = totals("The game itself, bit for bit", GAME, base, head);
    text += &totals("Its looks and everything around it", AROUND_IT, base, head);
    text += &totals("Functions of the game's own code, ported and exact", CODE, base, head);
    for (heading, lines) in lists {
        let _ = write!(text, "\n<details><summary>{heading}: {}</summary>\n\n", lines.len());
        for line in lines.iter().take(MOST_LISTED) {
            let _ = writeln!(text, "- {line}");
        }
        if lines.len() > MOST_LISTED {
            let _ = writeln!(text, "- and {} more", lines.len() - MOST_LISTED);
        }
        text += "\n</details>\n";
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::compare;
    use crate::report::{Group, Kind, Part, Report, Section, State};

    fn report(parts: &[(&str, State)]) -> Report {
        let part = |(name, state): &(&str, State)| Part { name: (*name).into(), state: *state, proof: String::new() };
        let groups = vec![Group { name: "Pistols".into(), parts: parts.iter().map(part).collect() }];
        Report { sections: vec![Section { title: "Weapons".into(), kind: Kind::Game, groups }] }
    }

    #[test]
    fn a_comparison_tells_what_got_better_worse_new_and_lost() {
        let base = report(&[("Uzi", State::Open), ("Pistol", State::Done), ("Old", State::Open)]);
        assert_eq!(compare(&base, &base), None);
        let head = report(&[("Uzi", State::Runs), ("Pistol", State::Runs), ("Deagle", State::Open)]);
        let text = compare(&base, &head).expect("differences");
        for wanted in [
            "bit for bit: 1 of 3, 0 running → **0 of 3, 2 running**",
            "Further than before: 1</summary>\n\n- Weapons / Pistols / Uzi: not yet → runs, not bit for bit yet",
            "**Worse than before**: 1</summary>\n\n- Weapons / Pistols / Pistol: bit for bit → runs",
            "New in the list: 1</summary>\n\n- Weapons / Pistols / Deagle: not yet",
            "No longer in the list: 1</summary>\n\n- Weapons / Pistols / Old",
        ] {
            assert!(text.contains(wanted), "{wanted}\nis not in\n{text}");
        }
    }
}
