//! Matching saved blocks to re-parsed blocks, so unchanged blocks keep their id.

/// For each new block, the index of the old block it continues, if any.
///
/// - Blocks with equal content are matched in order (longest common subsequence).
/// - Between matches, a run of N old and N new blocks is paired one-to-one:
///   those are edits in place.
/// - Anything else is a new block (`None`); unmatched old blocks are deleted.
#[must_use]
pub fn match_blocks(old: &[&str], new: &[&str]) -> Vec<Option<usize>> {
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (old_mid, new_mid) = (
        &old[prefix..old.len() - suffix],
        &new[prefix..new.len() - suffix],
    );

    // Anchors: (old index, new index) pairs with equal content, in order.
    let mut anchors: Vec<(usize, usize)> = (0..prefix).map(|i| (i, i)).collect();
    anchors.extend(
        lcs(old_mid, new_mid)
            .into_iter()
            .map(|(o, n)| (o + prefix, n + prefix)),
    );
    anchors.extend((0..suffix).map(|i| (old.len() - suffix + i, new.len() - suffix + i)));
    anchors.push((old.len(), new.len())); // sentinel closes the last gap

    let mut result = vec![None; new.len()];
    let (mut old_at, mut new_at) = (0, 0);
    for (o, n) in anchors {
        if o - old_at == n - new_at {
            for k in 0..n - new_at {
                result[new_at + k] = Some(old_at + k);
            }
        }
        if n < new.len() {
            result[n] = Some(o);
        }
        (old_at, new_at) = (o + 1, n + 1);
    }
    result
}

/// Longest common subsequence as index pairs. Pages are small, so the plain
/// table is fine; huge inputs skip it and are treated as one changed run.
fn lcs(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    const MAX_CELLS: usize = 4_000_000;
    if a.is_empty() || b.is_empty() || a.len() * b.len() > MAX_CELLS {
        return Vec::new();
    }
    let width = b.len() + 1;
    let mut table = vec![0u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i * width + j] = if a[i] == b[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            pairs.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::match_blocks;

    #[test]
    fn keeps_identity_where_it_can() {
        // Edit in place: paired one-to-one.
        assert_eq!(
            match_blocks(&["a", "b", "c"], &["a", "B", "c"]),
            [Some(0), Some(1), Some(2)]
        );
        // Insert in the middle: the new block is new, the rest keep their place.
        assert_eq!(
            match_blocks(&["a", "c"], &["a", "b", "c"]),
            [Some(0), None, Some(1)]
        );
        // Delete.
        assert_eq!(
            match_blocks(&["a", "b", "c"], &["a", "c"]),
            [Some(0), Some(2)]
        );
        // Move: the moved block is not tracked (documented limit).
        assert_eq!(
            match_blocks(&["a", "b", "c"], &["c", "a", "b"]),
            [None, Some(0), Some(1)]
        );
        // Uneven change: 1 old vs 2 new is not one-to-one.
        assert_eq!(
            match_blocks(&["a", "x", "c"], &["a", "y", "z", "c"]),
            [Some(0), None, None, Some(2)]
        );
        // Identical blocks: one survives, which one is unspecified but valid.
        assert_eq!(
            match_blocks(&["todo", "todo"], &["todo"])
                .iter()
                .flatten()
                .count(),
            1
        );
        assert_eq!(match_blocks(&[], &["a"]), [None]);
        assert_eq!(match_blocks(&["a"], &[]), Vec::new());
    }
}
