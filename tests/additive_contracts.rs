//! Additive contract tests: boundaries and negative cases not covered by
//! `tests/protocol.rs`. Public API only.

use atto_studio_protocol::{
    Document, DocumentId, DocumentPatch, DocumentStore, Envelope, Event, EventKind, EventLog,
    PatchOp, Payload, ProtocolError, ProtocolVersion, SessionId, MAX_DOCUMENTS, MAX_EVENTS,
    MAX_PATCH_OPS, MAX_TEXT_BYTES,
};

fn doc_id(value: &str) -> DocumentId {
    DocumentId::new(value).expect("valid document id")
}

fn session_id(value: &str) -> SessionId {
    SessionId::new(value).expect("valid session id")
}

#[test]
fn version_negotiation_equal_older_and_default() {
    // Equal versions negotiate; an older peer minor is accepted.
    assert_eq!(
        ProtocolVersion::new(1, 0).negotiate(ProtocolVersion::new(1, 0)),
        Ok(ProtocolVersion::new(1, 0))
    );
    assert_eq!(
        ProtocolVersion::new(1, 2).negotiate(ProtocolVersion::new(1, 0)),
        Ok(ProtocolVersion::new(1, 0))
    );
    // A lower major is also a mismatch (not just a higher one).
    let err = ProtocolVersion::new(2, 0)
        .negotiate(ProtocolVersion::new(1, 9))
        .expect_err("lower major");
    assert!(matches!(
        err,
        ProtocolError::UnsupportedVersion {
            local: ProtocolVersion { major: 2, .. },
            peer: ProtocolVersion { major: 1, .. }
        }
    ));
    assert_eq!(err.code(), "unsupported_version");
    assert_eq!(ProtocolVersion::default(), ProtocolVersion::CURRENT);
    assert_eq!(ProtocolVersion::CURRENT.to_string(), "1.0");
    assert_eq!(ProtocolVersion::new(1, 2).to_string(), "1.2");
}

#[test]
fn identifier_length_boundaries_and_kinds() {
    // 64 accepted, 65 rejected for both kinds.
    assert!(DocumentId::new("d".repeat(64)).is_ok());
    assert_eq!(
        DocumentId::new("d".repeat(65)).expect_err("65").code(),
        "invalid_identifier"
    );
    assert!(SessionId::new("s".repeat(64)).is_ok());
    assert!(SessionId::new("s".repeat(65)).is_err());
    // Error kind distinguishes session from document.
    assert_eq!(
        DocumentId::new("bad id").expect_err("doc").to_string(),
        "invalid document identifier"
    );
    assert_eq!(
        SessionId::new("bad/id").expect_err("session").to_string(),
        "invalid session identifier"
    );
    // TryFrom<String> validates identically.
    assert!(DocumentId::try_from("ok-1".to_string()).is_ok());
    assert!(SessionId::try_from("bad id".to_string()).is_err());
    // Display round-trips the validated value.
    assert_eq!(doc_id("doc-1").to_string(), "doc-1");
}

#[test]
fn document_creation_and_patch_boundaries() {
    // Exactly MAX_TEXT_BYTES is accepted; +1 is DocumentTooLarge.
    assert!(Document::new(doc_id("max"), "x".repeat(MAX_TEXT_BYTES)).is_ok());
    assert_eq!(
        Document::new(doc_id("over"), "x".repeat(MAX_TEXT_BYTES + 1))
            .expect_err("too large")
            .code(),
        "document_too_large"
    );
    // Empty document is valid at revision 0.
    let empty = Document::new(doc_id("empty"), "").expect("empty");
    assert_eq!(empty.revision, 0);
    // Exactly MAX_PATCH_OPS is accepted; empty ops increment the revision.
    let mut document = Document::new(doc_id("d"), "abc").expect("doc");
    let ops = vec![
        PatchOp::Insert {
            offset: 0,
            text: String::new()
        };
        MAX_PATCH_OPS
    ];
    let patch = DocumentPatch::new(doc_id("d"), 0, ops).expect("max ops");
    assert_eq!(document.apply_patch(&patch), Ok(1));
    assert_eq!(document.text, "abc");
    // Insert at end, delete whole range, and replace multi-byte text.
    let mut document = Document::new(doc_id("d2"), "héllo").expect("doc");
    let patch = DocumentPatch::new(
        doc_id("d2"),
        0,
        vec![
            PatchOp::Insert {
                offset: 6,
                text: "!".into(),
            },
            PatchOp::Replace {
                offset: 0,
                len: 1,
                text: "H".into(),
            },
        ],
    )
    .expect("patch");
    assert_eq!(document.apply_patch(&patch), Ok(1));
    // "Héllo!" is 7 bytes: H(0), é(1..3), l(3), l(4), o(5), !(6).
    assert_eq!(document.text, "Héllo!");
    // Delete with len 0 at a boundary is a no-op range and succeeds.
    let patch = DocumentPatch::new(doc_id("d2"), 1, vec![PatchOp::Delete { offset: 5, len: 0 }])
        .expect("zero delete");
    assert_eq!(document.apply_patch(&patch), Ok(2));
    // Insert one past the end (offset 8 > len 7) is invalid_offset.
    let patch = DocumentPatch::new(
        doc_id("d2"),
        2,
        vec![PatchOp::Insert {
            offset: 8,
            text: "x".into(),
        }],
    )
    .expect("past end");
    assert_eq!(
        document.apply_patch(&patch).expect_err("past end").code(),
        "invalid_offset"
    );
    // A delete whose end lands inside a multi-byte character is not_char_boundary.
    let mut document = Document::new(doc_id("d3"), "é").expect("doc");
    let patch = DocumentPatch::new(doc_id("d3"), 0, vec![PatchOp::Delete { offset: 0, len: 1 }])
        .expect("patch");
    assert_eq!(
        document
            .apply_patch(&patch)
            .expect_err("end boundary")
            .code(),
        "not_char_boundary"
    );
}

#[test]
fn apply_patch_wrong_document_overflow_and_document_too_large() {
    // WrongDocument via Document::apply_patch (existing tests only cover the store).
    let mut document = Document::new(doc_id("a"), "x").expect("doc");
    let patch = DocumentPatch::new(doc_id("b"), 0, vec![]).expect("patch");
    assert_eq!(
        document.apply_patch(&patch).expect_err("wrong").code(),
        "wrong_document"
    );
    assert_eq!(document.revision, 0);
    // Revision overflow: a document at u64::MAX cannot advance, and is unchanged.
    let mut document = Document::new(doc_id("a"), "x").expect("doc");
    document.revision = u64::MAX;
    let patch = DocumentPatch::new(doc_id("a"), u64::MAX, vec![]).expect("patch");
    assert_eq!(
        document.apply_patch(&patch).expect_err("overflow").code(),
        "revision_overflow"
    );
    assert_eq!(document.revision, u64::MAX);
    // A patch that would push the document over MAX_TEXT_BYTES is rejected
    // transactionally (text and revision unchanged).
    let mut document = Document::new(doc_id("a"), "x".repeat(MAX_TEXT_BYTES - 1)).expect("doc");
    let patch = DocumentPatch::new(
        doc_id("a"),
        0,
        vec![PatchOp::Insert {
            offset: MAX_TEXT_BYTES - 1,
            text: "xy".into(),
        }],
    )
    .expect("patch");
    assert_eq!(
        document.apply_patch(&patch).expect_err("too large").code(),
        "document_too_large"
    );
    assert_eq!(document.text.len(), MAX_TEXT_BYTES - 1);
    assert_eq!(document.revision, 0);
}

#[test]
fn document_store_duplicate_close_and_limit() {
    let mut store = DocumentStore::new();
    assert!(store.is_empty());
    assert_eq!(store.len(), 0);
    store
        .open(Document::new(doc_id("a"), "one").expect("doc"))
        .expect("open");
    // Duplicate open is rejected with wrong_document.
    assert_eq!(
        store
            .open(Document::new(doc_id("a"), "dup").expect("doc"))
            .expect_err("duplicate")
            .code(),
        "wrong_document"
    );
    assert_eq!(store.get(&doc_id("a")).expect("get").text, "one");
    // close returns the document once, then None; get then reports unknown.
    assert_eq!(store.close(&doc_id("a")).expect("close").text, "one");
    assert!(store.close(&doc_id("a")).is_none());
    assert_eq!(
        store.get(&doc_id("a")).expect_err("gone").code(),
        "unknown_document"
    );
    assert!(store.is_empty());
    // Document limit: MAX_DOCUMENTS opens succeed, the next is document_limit.
    for i in 0..MAX_DOCUMENTS {
        store
            .open(Document::new(doc_id(&format!("doc-{i}")), "").expect("doc"))
            .expect("open within limit");
    }
    assert_eq!(store.len(), MAX_DOCUMENTS);
    assert_eq!(
        store
            .open(Document::new(doc_id("one-more"), "").expect("doc"))
            .expect_err("limit")
            .code(),
        "document_limit"
    );
}

#[test]
fn event_log_push_append_gaps_and_limit() {
    let mut log = EventLog::new(session_id("s-1"));
    assert_eq!(log.push(EventKind::SessionCreated).expect("first").seq, 1);
    assert_eq!(log.push(EventKind::SessionClosed).expect("second").seq, 2);
    // append with the correct next sequence succeeds.
    log.append(Event {
        seq: 3,
        session_id: session_id("s-1"),
        kind: EventKind::DocumentOpened {
            document_id: doc_id("d-1"),
        },
    })
    .expect("append next");
    // A gap (seq 5 when 4 is expected) is rejected and does not advance the log.
    assert!(matches!(
        log.append(Event {
            seq: 5,
            session_id: session_id("s-1"),
            kind: EventKind::SessionClosed,
        })
        .expect_err("gap"),
        ProtocolError::EventSequence {
            expected: 4,
            actual: 5
        }
    ));
    assert_eq!(log.events().len(), 3);
    // Sequence 0 is never valid.
    assert!(log
        .append(Event {
            seq: 0,
            session_id: session_id("s-1"),
            kind: EventKind::SessionClosed,
        })
        .is_err());
    // Event limit: MAX_EVENTS pushes succeed, the next is event_limit.
    let mut full = EventLog::new(session_id("s-2"));
    for _ in 0..MAX_EVENTS {
        full.push(EventKind::SessionCreated)
            .expect("push within limit");
    }
    assert_eq!(full.events().len(), MAX_EVENTS);
    assert_eq!(
        full.push(EventKind::SessionCreated)
            .expect_err("limit")
            .code(),
        "event_limit"
    );
}

#[test]
fn envelope_validate_bounds_and_encode_too_large() {
    // Hello client: exactly 256 accepted, 257 is text_too_large.
    let ok = Envelope::new(Payload::Hello {
        version: ProtocolVersion::CURRENT,
        client: "c".repeat(256),
    });
    assert!(ok.validate().is_ok());
    let over = Envelope::new(Payload::Hello {
        version: ProtocolVersion::CURRENT,
        client: "c".repeat(257),
    });
    assert_eq!(
        over.validate().expect_err("client").code(),
        "text_too_large"
    );
    // Error payload: empty code, over-long code, and over-long message are malformed.
    for payload in [
        Payload::Error {
            code: String::new(),
            message: "x".into(),
        },
        Payload::Error {
            code: "c".repeat(65),
            message: "x".into(),
        },
        Payload::Error {
            code: "ok".into(),
            message: "m".repeat(1025),
        },
    ] {
        assert_eq!(
            Envelope::new(payload)
                .validate()
                .expect_err("error payload")
                .code(),
            "malformed_message"
        );
    }
    // Ack and Event payloads round-trip through encode/decode.
    let envelope = Envelope::new(Payload::Ack {
        document_id: doc_id("d-1"),
        revision: 3,
    });
    assert_eq!(
        Envelope::decode(&envelope.encode().expect("encode")).expect("decode"),
        envelope
    );
    let envelope = Envelope::new(Payload::Event(Event {
        seq: 1,
        session_id: session_id("s-1"),
        kind: EventKind::PatchApplied {
            document_id: doc_id("d-1"),
            revision: 1,
        },
    }));
    assert_eq!(
        Envelope::decode(&envelope.encode().expect("encode")).expect("decode"),
        envelope
    );
    // Envelope::new always stamps the current version.
    assert_eq!(
        Envelope::new(Payload::Ack {
            document_id: doc_id("d"),
            revision: 0,
        })
        .version,
        ProtocolVersion::CURRENT
    );
    // A patch whose encoded form exceeds MAX_MESSAGE_BYTES is rejected on encode,
    // even though each op individually passes validate().
    let ops = vec![
        PatchOp::Insert {
            offset: 0,
            text: "x".repeat(MAX_TEXT_BYTES),
        };
        5
    ];
    let patch = DocumentPatch::new(doc_id("d"), 0, ops).expect("patch validates");
    let envelope = Envelope::new(Payload::Patch(patch));
    assert!(envelope.validate().is_ok());
    assert_eq!(
        envelope.encode().expect_err("too large").code(),
        "message_too_large"
    );
}
