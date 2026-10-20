//! A cut piece's box states (exe, traced 2026-10-19).
//!
//! Per cut box `i` of the parent's states: 0 whole, 1 crossed by a cut (now
//! or before), 2 not in the piece. The game's enemy side
//! (`mgrr-game` `enemy::cutinfo::BoxStates`) infers them from vertex
//! positions instead, since the cluster lists are not loaded there.

/// The box states of a new piece: each box starts from the parent's state
/// (0 when the parent has no states, −1 past their end); a box whose cut
/// record (the cut work's 0x30-byte box records at `+0x10`) has both words
/// `+0x00` and `+0x18` set (≠ −1) becomes 1; a box no cluster of the piece
/// names (the piece's 0x14-byte cluster records, `u16` box index at `+4`)
/// becomes 2. The count is the parent's (`+0x78`); none: no states.
///
/// Original: 0x00976700
pub fn piece_box_states(count: usize, parent: Option<&[i32]>, crossed: impl Fn(usize) -> bool, cluster_boxes: &[u16]) -> Vec<i32> {
    (0..count)
        .map(|i| {
            let mut s = match parent {
                None => 0,
                Some(p) => p.get(i).copied().unwrap_or(-1),
            };
            if crossed(i) {
                s = 1;
            }
            if !cluster_boxes.iter().any(|&b| b as usize == i) {
                s = 2;
            }
            s
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherits_crosses_and_drops() {
        let s = piece_box_states(4, Some(&[0, 1, 0, 0]), |i| i == 2, &[0, 1, 2]);
        assert_eq!(s, vec![0, 1, 1, 2]);
    }

    #[test]
    fn no_parent_states_start_whole() {
        assert_eq!(piece_box_states(2, None, |_| false, &[0, 1]), vec![0, 0]);
        assert_eq!(piece_box_states(2, Some(&[1]), |_| false, &[0, 1]), vec![1, -1]);
        assert!(piece_box_states(0, None, |_| true, &[]).is_empty());
    }
}
