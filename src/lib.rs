#![forbid(unsafe_code)]

/// A proposed whole-buffer replacement. The host owns authorization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    pub document: u64,
    pub revision: u64,
    pub replacement: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Conflict {
    WrongDocument,
    Stale,
    TooLarge,
    Exhausted,
}

impl Patch {
    pub fn next_revision(&self, document: u64, revision: u64, limit: usize) -> Result<u64, Conflict> {
        if self.document != document { return Err(Conflict::WrongDocument) }
        if self.revision != revision { return Err(Conflict::Stale) }
        if self.replacement.len() > limit { return Err(Conflict::TooLarge) }
        revision.checked_add(1).ok_or(Conflict::Exhausted)
    }
}

#[test]
fn check_identity_version_and_utf8_bytes() {
    let mut p = Patch { document: 1, revision: 3, replacement: "é".into() };
    assert_eq!(p.next_revision(1, 3, 2), Ok(4));
    assert_eq!(p.next_revision(1, 3, 1), Err(Conflict::TooLarge));
    assert_eq!(p.next_revision(2, 3, 2), Err(Conflict::WrongDocument));
    assert_eq!(p.next_revision(1, 4, 2), Err(Conflict::Stale));
    p.revision = u64::MAX;
    assert_eq!(p.next_revision(1, u64::MAX, 2), Err(Conflict::Exhausted));
}
