use std::cmp::Ordering;

/// The runtime of the game sorts with its own quicksort, which puts equal ones in an order of its own.
pub fn sort<T: Clone>(list: &mut [T], comparison: &impl Fn(&T, &T) -> Ordering) {
    let (mut low, mut high) = (0, list.len().saturating_sub(1));
    if low >= high {
        return;
    }
    let end = high;
    let pivot = list[end / 2].clone();
    loop {
        while low < end && comparison(&list[low], &pivot).is_lt() {
            low += 1;
        }
        while high > 0 && comparison(&pivot, &list[high]).is_lt() {
            high -= 1;
        }
        if low > high {
            break;
        }
        list.swap(low, high);
        low += 1;
        if high == 0 {
            return sort(&mut list[low..], comparison);
        }
        high -= 1;
    }
    sort(&mut list[..=high], comparison);
    if low < end {
        sort(&mut list[low..], comparison);
    }
}
