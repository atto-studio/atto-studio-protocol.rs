//! External contract tests for the patch and conflict vocabulary.
//!
//! These tests drive `atto_studio_protocol` from outside the crate, the way
//! a consumer does. They pin the public API and the conflict taxonomy so any
//! refactor that changes observable behaviour must update a test here.

use atto_studio_protocol::{Conflict, Patch};

fn patch(document: u64, revision: u64, replacement: &str) -> Patch {
    Patch {
        document,
        revision,
        replacement: replacement.to_owned(),
    }
}

#[test]
fn accepted_patch_advances_revision() {
    assert_eq!(patch(1, 0, "a").next_revision(1, 0, 8), Ok(1));
    assert_eq!(patch(1, 7, "a").next_revision(1, 7, 8), Ok(8));
}

#[test]
fn empty_replacement_is_accepted() {
    // A patch may clear a document; the limit is an upper bound, not a floor.
    assert_eq!(patch(1, 0, "").next_revision(1, 0, 0), Ok(1));
}

#[test]
fn replacement_exactly_at_limit_is_accepted() {
    assert_eq!(patch(1, 0, "abcd").next_revision(1, 0, 4), Ok(1));
}

#[test]
fn replacement_one_byte_over_limit_is_rejected() {
    assert_eq!(
        patch(1, 0, "abcde").next_revision(1, 0, 4),
        Err(Conflict::TooLarge)
    );
}

#[test]
fn limit_is_measured_in_bytes_not_characters() {
    // "é" is two UTF-8 bytes: it fits a 2-byte limit even though it is one character.
    assert_eq!(patch(1, 0, "é").next_revision(1, 0, 2), Ok(1));
    assert_eq!(
        patch(1, 0, "é").next_revision(1, 0, 1),
        Err(Conflict::TooLarge)
    );
}

#[test]
fn wrong_document_is_rejected_before_size_checks() {
    // Check order is part of the contract: document identity is checked first.
    assert_eq!(
        patch(2, 0, "toolong").next_revision(1, 0, 2),
        Err(Conflict::WrongDocument)
    );
}

#[test]
fn stale_revision_is_rejected_before_size_checks() {
    assert_eq!(
        patch(1, 0, "toolong").next_revision(1, 3, 2),
        Err(Conflict::Stale)
    );
}

#[test]
fn revision_overflow_is_exhausted() {
    assert_eq!(
        patch(1, u64::MAX, "a").next_revision(1, u64::MAX, 8),
        Err(Conflict::Exhausted)
    );
}

#[test]
fn conflicts_are_distinguishable() {
    let all = [
        Conflict::WrongDocument,
        Conflict::Stale,
        Conflict::TooLarge,
        Conflict::Exhausted,
    ];
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate() {
            assert_eq!(a == b, i == j, "conflict variants must not alias");
        }
    }
}

#[test]
fn patches_are_cloneable_and_comparable() {
    let p = patch(1, 2, "text");
    let q = p.clone();
    assert_eq!(p, q);
    assert_ne!(p, patch(1, 3, "text"));
    assert_ne!(p, patch(2, 2, "text"));
    assert_ne!(p, patch(1, 2, "other"));
}
