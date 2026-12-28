//! Typed internal service contracts for [Atto Studio](https://github.com/atto-studio).
//!
//! This crate owns the versioned schemas exchanged between the desktop IDE, the
//! agent harness and local services. The external agent protocol lives in
//! `atto-studio-agent-protocol`; this crate deliberately does not define it.
//!
//! Design rules:
//! - every message is bounded before it is parsed;
//! - identifiers are validated on construction *and* on deserialization;
//! - patches are transactional and reject stale base revisions;
//! - errors are structured, stable codes and never echo untrusted payloads.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Hard upper bound for a single encoded protocol message (1 MiB).
pub const MAX_MESSAGE_BYTES: usize = 1_048_576;
/// Hard upper bound for a document or patch text payload (256 KiB).
pub const MAX_TEXT_BYTES: usize = 262_144;
/// Hard upper bound for the number of operations in one patch.
pub const MAX_PATCH_OPS: usize = 1024;
/// Hard upper bound for the number of open documents in a store.
pub const MAX_DOCUMENTS: usize = 1024;
/// Hard upper bound for a session event log.
pub const MAX_EVENTS: usize = 4096;

/// Version of the internal protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProtocolVersion {
    /// Breaking-change component.
    pub major: u16,
    /// Backwards-compatible component.
    pub minor: u16,
}

impl ProtocolVersion {
    /// Version implemented by this crate.
    pub const CURRENT: Self = Self { major: 1, minor: 0 };

    /// Construct a version.
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Negotiate a peer version against this (local) version.
    ///
    /// The peer must share our major version and must not require a newer
    /// minor version than we implement. Anything else fails closed.
    pub fn negotiate(self, peer: Self) -> Result<Self, ProtocolError> {
        if peer.major != self.major {
            return Err(ProtocolError::UnsupportedVersion { local: self, peer });
        }
        if peer.minor > self.minor {
            return Err(ProtocolError::UnsupportedVersion { local: self, peer });
        }
        Ok(peer)
    }
}

impl Default for ProtocolVersion {
    fn default() -> Self {
        Self::CURRENT
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Structured protocol failures with stable machine-readable codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// The message was not valid UTF-8 JSON or had an unexpected shape.
    MalformedMessage,
    /// The message exceeded [`MAX_MESSAGE_BYTES`].
    MessageTooLarge {
        /// Configured limit.
        limit: usize,
        /// Observed size.
        actual: usize,
    },
    /// The peer protocol version is not supported.
    UnsupportedVersion {
        /// Local version.
        local: ProtocolVersion,
        /// Peer version.
        peer: ProtocolVersion,
    },
    /// An identifier failed validation.
    InvalidIdentifier {
        /// Which identifier kind (`session`, `document`).
        kind: &'static str,
    },
    /// The patch targets a different document.
    WrongDocument,
    /// The patch base revision is not the current revision.
    StaleRevision {
        /// Revision the patch expected.
        expected: u64,
        /// Current revision.
        actual: u64,
    },
    /// An operation offset or length was out of bounds.
    InvalidOffset {
        /// Byte offset.
        offset: usize,
        /// Byte length.
        len: usize,
    },
    /// An operation offset did not fall on a UTF-8 character boundary.
    NotCharBoundary {
        /// Byte offset.
        offset: usize,
    },
    /// A text payload exceeded [`MAX_TEXT_BYTES`].
    TextTooLarge {
        /// Observed size.
        actual: usize,
    },
    /// A document would exceed [`MAX_TEXT_BYTES`] after the patch.
    DocumentTooLarge {
        /// Observed size.
        actual: usize,
    },
    /// Too many operations in a patch.
    TooManyOps {
        /// Observed count.
        actual: usize,
    },
    /// The revision counter overflowed.
    RevisionOverflow,
    /// The document is not open in this store.
    UnknownDocument,
    /// The store already holds [`MAX_DOCUMENTS`] documents.
    DocumentLimit,
    /// Event sequence numbers must increase by exactly one.
    EventSequence {
        /// Expected sequence number.
        expected: u64,
        /// Observed sequence number.
        actual: u64,
    },
    /// The event log reached [`MAX_EVENTS`].
    EventLimit,
}

impl ProtocolError {
    /// Stable snake_case error code suitable for logs and wire responses.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::MalformedMessage => "malformed_message",
            Self::MessageTooLarge { .. } => "message_too_large",
            Self::UnsupportedVersion { .. } => "unsupported_version",
            Self::InvalidIdentifier { .. } => "invalid_identifier",
            Self::WrongDocument => "wrong_document",
            Self::StaleRevision { .. } => "stale_revision",
            Self::InvalidOffset { .. } => "invalid_offset",
            Self::NotCharBoundary { .. } => "not_char_boundary",
            Self::TextTooLarge { .. } => "text_too_large",
            Self::DocumentTooLarge { .. } => "document_too_large",
            Self::TooManyOps { .. } => "too_many_ops",
            Self::RevisionOverflow => "revision_overflow",
            Self::UnknownDocument => "unknown_document",
            Self::DocumentLimit => "document_limit",
            Self::EventSequence { .. } => "event_sequence",
            Self::EventLimit => "event_limit",
        }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedMessage => f.write_str("malformed protocol message"),
            Self::MessageTooLarge { limit, actual } => {
                write!(f, "message too large: {actual} > {limit} bytes")
            }
            Self::UnsupportedVersion { local, peer } => {
                write!(f, "unsupported protocol version {peer} (local {local})")
            }
            Self::InvalidIdentifier { kind } => write!(f, "invalid {kind} identifier"),
            Self::WrongDocument => f.write_str("patch targets a different document"),
            Self::StaleRevision { expected, actual } => {
                write!(f, "stale revision: expected {expected}, current {actual}")
            }
            Self::InvalidOffset { offset, len } => {
                write!(f, "invalid edit range offset={offset} len={len}")
            }
            Self::NotCharBoundary { offset } => {
                write!(f, "offset {offset} is not a UTF-8 character boundary")
            }
            Self::TextTooLarge { actual } => {
                write!(f, "text too large: {actual} > {MAX_TEXT_BYTES} bytes")
            }
            Self::DocumentTooLarge { actual } => {
                write!(f, "document too large: {actual} > {MAX_TEXT_BYTES} bytes")
            }
            Self::TooManyOps { actual } => {
                write!(f, "too many patch operations: {actual} > {MAX_PATCH_OPS}")
            }
            Self::RevisionOverflow => f.write_str("document revision overflow"),
            Self::UnknownDocument => f.write_str("unknown document"),
            Self::DocumentLimit => f.write_str("document limit reached"),
            Self::EventSequence { expected, actual } => {
                write!(
                    f,
                    "event sequence mismatch: expected {expected}, got {actual}"
                )
            }
            Self::EventLimit => f.write_str("event log limit reached"),
        }
    }
}

impl std::error::Error for ProtocolError {}

fn validate_identifier(value: &str, kind: &'static str) -> Result<(), ProtocolError> {
    if value.is_empty() || value.len() > 64 {
        return Err(ProtocolError::InvalidIdentifier { kind });
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
    {
        return Err(ProtocolError::InvalidIdentifier { kind });
    }
    Ok(())
}

macro_rules! validated_id {
    ($name:ident, $kind:literal) => {
        #[doc = concat!("Validated ", $kind, " identifier (1..=64 ASCII characters).")]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            #[doc = concat!("Validate and construct a ", $kind, " identifier.")]
            pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
                let value = value.into();
                validate_identifier(&value, $kind)?;
                Ok(Self(value))
            }

            /// Borrow the identifier as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = ProtocolError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                validate_identifier(&value, $kind)?;
                Ok(Self(value))
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

validated_id!(SessionId, "session");
validated_id!(DocumentId, "document");

/// Conflict categories for the earlier whole-buffer patch contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// The patch named a different document.
    WrongDocument,
    /// The patch named a different base revision.
    Stale,
    /// The replacement exceeded the configured byte limit.
    TooLarge,
    /// The revision counter would overflow.
    Exhausted,
}

/// A proposed whole-buffer replacement retained from the earlier prototype
/// contract. The host owns authorization; normal service traffic uses
/// [`DocumentPatch`] instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    /// Target document numeric id.
    pub document: u64,
    /// Revision the replacement was computed against.
    pub revision: u64,
    /// Complete replacement text.
    pub replacement: String,
}

impl Patch {
    /// Validate identity, revision and UTF-8 byte length, then return the next
    /// revision.
    ///
    /// # Errors
    ///
    /// Returns [`Conflict`] when the document or revision does not match, the
    /// replacement exceeds `limit` bytes, or the revision would overflow.
    pub fn next_revision(
        &self,
        document: u64,
        revision: u64,
        limit: usize,
    ) -> Result<u64, Conflict> {
        if self.document != document {
            return Err(Conflict::WrongDocument);
        }
        if self.revision != revision {
            return Err(Conflict::Stale);
        }
        if self.replacement.len() > limit {
            return Err(Conflict::TooLarge);
        }
        revision.checked_add(1).ok_or(Conflict::Exhausted)
    }
}

/// A single edit operation inside a transactional patch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum PatchOp {
    /// Insert `text` at byte `offset`.
    Insert {
        /// Byte offset on a UTF-8 boundary.
        offset: usize,
        /// Text to insert.
        text: String,
    },
    /// Delete `len` bytes starting at byte `offset`.
    Delete {
        /// Byte offset on a UTF-8 boundary.
        offset: usize,
        /// Number of bytes to delete.
        len: usize,
    },
    /// Replace `len` bytes at `offset` with `text`.
    Replace {
        /// Byte offset on a UTF-8 boundary.
        offset: usize,
        /// Number of bytes to remove.
        len: usize,
        /// Replacement text.
        text: String,
    },
}

impl PatchOp {
    fn validate_shape(&self) -> Result<(), ProtocolError> {
        let text_len = match self {
            Self::Insert { text, .. } | Self::Replace { text, .. } => text.len(),
            Self::Delete { .. } => 0,
        };
        if text_len > MAX_TEXT_BYTES {
            return Err(ProtocolError::TextTooLarge { actual: text_len });
        }
        Ok(())
    }
}

/// A transactional patch against one document revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentPatch {
    /// Target document.
    pub document_id: DocumentId,
    /// Revision the patch was computed against.
    pub base_revision: u64,
    /// Ordered operations.
    pub ops: Vec<PatchOp>,
}

impl DocumentPatch {
    /// Construct a patch, validating operation count and text bounds.
    pub fn new(
        document_id: DocumentId,
        base_revision: u64,
        ops: Vec<PatchOp>,
    ) -> Result<Self, ProtocolError> {
        let patch = Self {
            document_id,
            base_revision,
            ops,
        };
        patch.validate()?;
        Ok(patch)
    }

    /// Validate operation count and per-operation text bounds.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.ops.len() > MAX_PATCH_OPS {
            return Err(ProtocolError::TooManyOps {
                actual: self.ops.len(),
            });
        }
        for op in &self.ops {
            op.validate_shape()?;
        }
        Ok(())
    }
}

/// A versioned text document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    /// Stable document identifier.
    pub id: DocumentId,
    /// Monotonic revision, starting at 0.
    pub revision: u64,
    /// Current UTF-8 text.
    pub text: String,
}

impl Document {
    /// Create a document at revision 0.
    pub fn new(id: DocumentId, text: impl Into<String>) -> Result<Self, ProtocolError> {
        let text = text.into();
        if text.len() > MAX_TEXT_BYTES {
            return Err(ProtocolError::DocumentTooLarge { actual: text.len() });
        }
        Ok(Self {
            id,
            revision: 0,
            text,
        })
    }

    /// Apply a patch transactionally. On any error the document is unchanged.
    pub fn apply_patch(&mut self, patch: &DocumentPatch) -> Result<u64, ProtocolError> {
        if patch.document_id != self.id {
            return Err(ProtocolError::WrongDocument);
        }
        if patch.base_revision != self.revision {
            return Err(ProtocolError::StaleRevision {
                expected: patch.base_revision,
                actual: self.revision,
            });
        }
        patch.validate()?;

        let mut text = self.text.clone();
        for op in &patch.ops {
            apply_op(&mut text, op)?;
        }
        if text.len() > MAX_TEXT_BYTES {
            return Err(ProtocolError::DocumentTooLarge { actual: text.len() });
        }
        let next = self
            .revision
            .checked_add(1)
            .ok_or(ProtocolError::RevisionOverflow)?;
        self.text = text;
        self.revision = next;
        Ok(next)
    }
}

fn apply_op(text: &mut String, op: &PatchOp) -> Result<(), ProtocolError> {
    match op {
        PatchOp::Insert {
            offset,
            text: insert,
        } => {
            check_range(text, *offset, 0)?;
            text.insert_str(*offset, insert);
        }
        PatchOp::Delete { offset, len } => {
            check_range(text, *offset, *len)?;
            text.replace_range(*offset..*offset + *len, "");
        }
        PatchOp::Replace {
            offset,
            len,
            text: replacement,
        } => {
            check_range(text, *offset, *len)?;
            text.replace_range(*offset..*offset + *len, replacement);
        }
    }
    Ok(())
}

fn check_range(text: &str, offset: usize, len: usize) -> Result<(), ProtocolError> {
    let end = offset
        .checked_add(len)
        .ok_or(ProtocolError::InvalidOffset { offset, len })?;
    if end > text.len() {
        return Err(ProtocolError::InvalidOffset { offset, len });
    }
    if !text.is_char_boundary(offset) {
        return Err(ProtocolError::NotCharBoundary { offset });
    }
    if !text.is_char_boundary(end) {
        return Err(ProtocolError::NotCharBoundary { offset: end });
    }
    Ok(())
}

/// In-memory document store used by local services and tests.
#[derive(Debug, Default)]
pub struct DocumentStore {
    documents: BTreeMap<DocumentId, Document>,
}

impl DocumentStore {
    /// Create an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Open (insert) a document. Rejects duplicates and the document limit.
    pub fn open(&mut self, document: Document) -> Result<(), ProtocolError> {
        if self.documents.contains_key(&document.id) {
            return Err(ProtocolError::WrongDocument);
        }
        if self.documents.len() >= MAX_DOCUMENTS {
            return Err(ProtocolError::DocumentLimit);
        }
        self.documents.insert(document.id.clone(), document);
        Ok(())
    }

    /// Borrow a document.
    pub fn get(&self, id: &DocumentId) -> Result<&Document, ProtocolError> {
        self.documents.get(id).ok_or(ProtocolError::UnknownDocument)
    }

    /// Apply a patch by document id.
    pub fn apply_patch(&mut self, patch: &DocumentPatch) -> Result<u64, ProtocolError> {
        let document = self
            .documents
            .get_mut(&patch.document_id)
            .ok_or(ProtocolError::UnknownDocument)?;
        document.apply_patch(patch)
    }

    /// Remove a document, returning it if present.
    pub fn close(&mut self, id: &DocumentId) -> Option<Document> {
        self.documents.remove(id)
    }

    /// Number of open documents.
    #[must_use]
    pub fn len(&self) -> usize {
        self.documents.len()
    }

    /// Whether the store is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }
}

/// Session-scoped event kinds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventKind {
    /// A session was created.
    SessionCreated,
    /// A document was opened in the session.
    DocumentOpened {
        /// Document identifier.
        document_id: DocumentId,
    },
    /// A patch was applied.
    PatchApplied {
        /// Document identifier.
        document_id: DocumentId,
        /// Resulting revision.
        revision: u64,
    },
    /// A patch was rejected.
    PatchRejected {
        /// Document identifier.
        document_id: DocumentId,
        /// Stable error code.
        code: String,
    },
    /// A session was closed.
    SessionClosed,
}

/// A sequenced session event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    /// Strictly increasing sequence number, starting at 1.
    pub seq: u64,
    /// Owning session.
    pub session_id: SessionId,
    /// Event payload.
    pub kind: EventKind,
}

/// Bounded, strictly sequenced event log.
#[derive(Debug)]
pub struct EventLog {
    session_id: SessionId,
    next_seq: u64,
    events: Vec<Event>,
}

impl EventLog {
    /// Create an empty log for `session_id`.
    #[must_use]
    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            next_seq: 1,
            events: Vec::new(),
        }
    }

    /// Append an event, assigning the next sequence number.
    pub fn push(&mut self, kind: EventKind) -> Result<&Event, ProtocolError> {
        if self.events.len() >= MAX_EVENTS {
            return Err(ProtocolError::EventLimit);
        }
        let event = Event {
            seq: self.next_seq,
            session_id: self.session_id.clone(),
            kind,
        };
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or(ProtocolError::RevisionOverflow)?;
        let index = self.events.len();
        self.events.push(event);
        Ok(&self.events[index])
    }

    /// Append a pre-built event, verifying the session and sequence.
    pub fn append(&mut self, event: Event) -> Result<(), ProtocolError> {
        if event.session_id != self.session_id {
            return Err(ProtocolError::InvalidIdentifier { kind: "session" });
        }
        if event.seq != self.next_seq {
            return Err(ProtocolError::EventSequence {
                expected: self.next_seq,
                actual: event.seq,
            });
        }
        if self.events.len() >= MAX_EVENTS {
            return Err(ProtocolError::EventLimit);
        }
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or(ProtocolError::RevisionOverflow)?;
        self.events.push(event);
        Ok(())
    }

    /// Events in sequence order.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }
}

/// Payload carried by an [`Envelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Payload {
    /// Initial version/capability exchange.
    Hello {
        /// Protocol version spoken by the sender.
        version: ProtocolVersion,
        /// Human-readable client name, bounded.
        client: String,
    },
    /// A transactional document patch.
    Patch(DocumentPatch),
    /// A session event.
    Event(Event),
    /// A structured error response.
    Error {
        /// Stable error code.
        code: String,
        /// Short human-readable message.
        message: String,
    },
    /// Acknowledgement of a patch revision.
    Ack {
        /// Document identifier.
        document_id: DocumentId,
        /// Resulting revision.
        revision: u64,
    },
}

/// Versioned wire envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    /// Protocol version.
    pub version: ProtocolVersion,
    /// Message payload.
    pub payload: Payload,
}

impl Envelope {
    /// Construct an envelope at the current protocol version.
    #[must_use]
    pub fn new(payload: Payload) -> Self {
        Self {
            version: ProtocolVersion::CURRENT,
            payload,
        }
    }

    /// Validate version and payload bounds.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        ProtocolVersion::CURRENT.negotiate(self.version)?;
        match &self.payload {
            Payload::Patch(patch) => patch.validate()?,
            Payload::Hello { client, .. } => {
                if client.len() > 256 {
                    return Err(ProtocolError::TextTooLarge {
                        actual: client.len(),
                    });
                }
            }
            Payload::Error { code, message } => {
                if code.is_empty() || code.len() > 64 || message.len() > 1024 {
                    return Err(ProtocolError::MalformedMessage);
                }
            }
            Payload::Event(_) | Payload::Ack { .. } => {}
        }
        Ok(())
    }

    /// Encode to bounded JSON bytes.
    pub fn encode(&self) -> Result<Vec<u8>, ProtocolError> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|_| ProtocolError::MalformedMessage)?;
        if bytes.len() > MAX_MESSAGE_BYTES {
            return Err(ProtocolError::MessageTooLarge {
                limit: MAX_MESSAGE_BYTES,
                actual: bytes.len(),
            });
        }
        Ok(bytes)
    }

    /// Decode from bounded JSON bytes, rejecting oversized input before parsing.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() > MAX_MESSAGE_BYTES {
            return Err(ProtocolError::MessageTooLarge {
                limit: MAX_MESSAGE_BYTES,
                actual: bytes.len(),
            });
        }
        let envelope: Self =
            serde_json::from_slice(bytes).map_err(|_| ProtocolError::MalformedMessage)?;
        envelope.validate()?;
        Ok(envelope)
    }
}
