//! Terminated-varint decoder for the search-index blobs.
//!
//! Encoding (verified on `g_E_202611.jwpub`; see `docs/jwpub-observations.md`):
//! each value is a little-endian run of 7-bit groups, and the byte with bit 7
//! set is the last byte of its value. `search_model` is the only caller.
//! Nothing here decodes document content.

/// bit 7 SET is the last byte of its value. Returns the values and whether
/// the blob ended in the middle of a value. Values over 8 groups are dropped.
pub fn decode_terminated_varints(blob: &[u8]) -> (Vec<u64>, bool) {
    const MAX_GROUPS: u32 = 8; // 56 bits, far above any offset in a unit
    let mut values = Vec::new();
    let mut acc: u64 = 0;
    let mut groups: u32 = 0;
    let mut too_long = false;
    for &b in blob {
        if groups < MAX_GROUPS {
            acc |= u64::from(b & 0x7F) << (7 * groups);
        } else {
            too_long = true;
        }
        groups = groups.saturating_add(1);
        if b & 0x80 != 0 {
            if !too_long {
                values.push(acc);
            }
            acc = 0;
            groups = 0;
            too_long = false;
        }
    }
    (values, groups > 0)
}

#[test]
fn terminated_varints_match_hand_worked_samples() {
    assert_eq!(decode_terminated_varints(&[0x9C]), (vec![28], false));
    assert_eq!(
        decode_terminated_varints(&[0x35, 0x84, 0x4F, 0x84]),
        (vec![565, 591], false)
    );
    assert_eq!(decode_terminated_varints(&[0x35]), (vec![], true));
    let mut long = vec![0x00u8; 9];
    long.push(0x80);
    assert_eq!(decode_terminated_varints(&long), (vec![], false));
}
