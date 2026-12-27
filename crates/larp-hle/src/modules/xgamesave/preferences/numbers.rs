// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a small container of the title holds when it is a list of numbered values, such as what the player
//! agreed to. It is only read: the title's checksums over it are not known, so it is kept whole or not at all.
//!
//! Read from containers of build 1.0.2.1 (2026-12-25): `ASAV`, the header's length at 20 and the blob's at
//! 28; after the header the number of pairs, the layout's version and a checksum, then each pair as two
//! 32-bit numbers, its key and its value. The rest is zero.

const MAGIC: &[u8] = b"ASAV";
const HEADER_LENGTH_AT: usize = 20;
const BLOB_LENGTH_AT: usize = 28;
/// The only version of the list seen.
const LIST_VERSION: u32 = 3;
/// The pair count, the version and the checksum before the pairs.
const LIST_HEAD: usize = 12;
const PAIR: usize = 8;

fn number(blob: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        blob.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// The keys of the pairs in `blob`; `None` when it is anything else.
fn keys(blob: &[u8]) -> Option<Vec<u32>> {
    if blob.get(..MAGIC.len())? != MAGIC || number(blob, BLOB_LENGTH_AT)? as usize != blob.len() {
        return None;
    }
    let list = number(blob, HEADER_LENGTH_AT)? as usize;
    if number(blob, list.checked_add(4)?)? != LIST_VERSION {
        return None;
    }
    let first = list.checked_add(LIST_HEAD)?;
    let end = first.checked_add((number(blob, list)? as usize).checked_mul(PAIR)?)?;
    let (pairs, rest) = (blob.get(first..end)?, blob.get(end..)?);
    if rest.iter().any(|&byte| byte != 0) {
        return None;
    }
    pairs
        .chunks_exact(PAIR)
        .map(|pair| number(pair, 0))
        .collect()
}

/// Whether `blob` is such a list and has no key but `known`.
pub(super) fn holds_only(blob: &[u8], known: &[u32]) -> bool {
    keys(blob).is_some_and(|keys| keys.iter().all(|key| known.contains(key)))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A list of `pairs`, as the title writes it, but for its checksums.
    pub(in super::super) fn list(pairs: &[(u32, u32)]) -> Vec<u8> {
        const HEADER: usize = 368;
        let mut blob = vec![0; 2012];
        let mut put =
            |at: usize, value: u32| blob[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(HEADER_LENGTH_AT, HEADER as u32);
        put(BLOB_LENGTH_AT, 2012);
        put(HEADER, pairs.len() as u32);
        put(HEADER + 4, LIST_VERSION);
        for (index, (key, value)) in pairs.iter().enumerate() {
            put(HEADER + LIST_HEAD + PAIR * index, *key);
            put(HEADER + LIST_HEAD + PAIR * index + 4, *value);
        }
        blob[..4].copy_from_slice(MAGIC);
        blob
    }

    #[test]
    fn only_a_list_of_known_keys_is_taken() {
        let known = [190, 200];
        assert!(holds_only(&list(&[(190, 28), (200, 3072)]), &known));
        assert!(holds_only(&list(&[]), &known));
        assert!(
            !holds_only(&list(&[(190, 28), (77, 1)]), &known),
            "a number nobody knows"
        );
    }

    #[test]
    fn anything_that_is_not_such_a_list_is_refused() {
        let good = list(&[(190, 28)]);
        let known = [190];
        assert!(!holds_only(b"", &known));
        assert!(!holds_only(b"solo mission", &known));
        assert!(!holds_only(&good[..good.len() - 1], &known), "cut short");
        let changed = |at: usize, value: u8| {
            let mut blob = good.clone();
            blob[at] = value;
            blob
        };
        assert!(!holds_only(&changed(0, b'X'), &known));
        assert!(
            !holds_only(&changed(372, 4), &known),
            "another version of the list"
        );
        assert!(
            !holds_only(&changed(1900, 1), &known),
            "something behind the pairs"
        );
        assert!(
            !holds_only(&changed(371, 0xFF), &known),
            "more pairs than there is room for"
        );
        assert!(
            !holds_only(&changed(23, 0xFF), &known),
            "a header past the end"
        );
    }
}
