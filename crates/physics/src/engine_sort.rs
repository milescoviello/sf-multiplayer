const SORTED_BY_CHOICE_BELOW: usize = 5;

/// Equals do not keep their order, and where the engine puts them decides which of two hits comes first.
pub fn sort<T>(elements: &mut [T], is_before: impl Fn(&T, &T) -> bool) {
    let mut open = vec![];
    let (mut first, mut last) = (0, elements.len().saturating_sub(1));
    loop {
        while last > first {
            if last - first < SORTED_BY_CHOICE_BELOW {
                sort_by_choice(&mut elements[first..=last], &is_before);
                break;
            }
            let middle = part(elements, [first, last], &is_before);
            if middle - first < last - middle {
                open.push((first, middle - 1));
                first = middle + 1;
            } else {
                open.push((middle + 1, last));
                last = middle - 1;
            }
        }
        let Some(next) = open.pop() else { return };
        (first, last) = next;
    }
}

fn sort_by_choice<T>(elements: &mut [T], is_before: &impl Fn(&T, &T) -> bool) {
    for at in 0..elements.len() {
        let mut least = at;
        for other in at + 1..elements.len() {
            if is_before(&elements[other], &elements[least]) {
                least = other;
            }
        }
        elements.swap(at, least);
    }
}

fn part<T>(elements: &mut [T], [first, last]: [usize; 2], is_before: &impl Fn(&T, &T) -> bool) -> usize {
    let middle = usize::midpoint(first, last);
    for [low, high] in [[first, middle], [first, last], [middle, last]] {
        if is_before(&elements[high], &elements[low]) {
            elements.swap(low, high);
        }
    }
    let pivot = last - 1;
    elements.swap(middle, pivot);
    let (mut from_below, mut from_above) = (first + 1, pivot - 1);
    loop {
        while is_before(&elements[from_below], &elements[pivot]) {
            from_below += 1;
        }
        while is_before(&elements[pivot], &elements[from_above]) {
            from_above -= 1;
        }
        if from_below >= from_above {
            break;
        }
        elements.swap(from_below, from_above);
        from_below += 1;
        from_above -= 1;
    }
    elements.swap(from_below, pivot);
    from_below
}

#[cfg(test)]
mod tests {
    use super::sort;

    #[test]
    fn what_counts_as_equal_is_shuffled_as_by_the_engine() {
        let sorted = |mut numbers: Vec<(u32, usize)>| {
            sort(&mut numbers, |a, b| a.0 < b.0);
            numbers.iter().map(|(_, turn)| *turn).collect::<Vec<_>>()
        };
        let equal = |count: usize| (0..count).map(|turn| (0, turn)).collect::<Vec<_>>();
        assert_eq!(sorted(equal(5)), [0, 1, 2, 3, 4]);
        assert_eq!(sorted(equal(6)), [0, 3, 2, 1, 4, 5]);
        let many: Vec<(u32, usize)> = (0..200).map(|turn| ((turn as u32 * 7919) % 31, turn)).collect();
        let keys: Vec<u32> = sorted(many.clone()).iter().map(|turn| many[*turn].0).collect();
        assert!(keys.is_sorted());
    }
}
