//! Integration tests for the internal protocol contracts.

use atto_studio_protocol::{
    Conflict, Document, DocumentId, DocumentPatch as Patch, DocumentStore, Envelope, Event,
    EventKind, EventLog, PatchOp, Payload, ProtocolError, ProtocolVersion, SessionId,
    MAX_MESSAGE_BYTES, MAX_TEXT_BYTES,
};

fn doc_id(value: &str) -> DocumentId {
    DocumentId::new(value).expect("valid fixture id")
}

fn session_id(value: &str) -> SessionId {
    SessionId::new(value).expect("valid fixture id")
}

#[test]
fn round_trips_fixture_envelopes() {
    for name in ["hello.json", "patch.json", "ack.json"] {
        let path = format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&path).expect("fixture readable");
        let envelope = Envelope::decode(&bytes).expect("fixture decodes");
        let encoded = envelope.encode().expect("fixture encodes");
        let again = Envelope::decode(&encoded).expect("re-encoded fixture decodes");
        assert_eq!(envelope, again);
    }
}

#[test]
fn rejects_malformed_json() {
    let err = Envelope::decode(b"{not json").expect_err("must reject");
    assert_eq!(err.code(), "malformed_message");
}

#[test]
fn rejects_non_utf8_payload() {
    let err = Envelope::decode(&[0xff, 0xfe, 0xfd]).expect_err("must reject");
    assert_eq!(err.code(), "malformed_message");
}

#[test]
fn rejects_oversized_message_before_parsing() {
    let bytes = vec![b'a'; MAX_MESSAGE_BYTES + 1];
    let err = Envelope::decode(&bytes).expect_err("must reject");
    assert!(matches!(
        err,
        ProtocolError::MessageTooLarge {
            limit: MAX_MESSAGE_BYTES,
            actual
        } if actual == MAX_MESSAGE_BYTES + 1
    ));
}

#[test]
fn rejects_trailing_garbage() {
    let mut bytes = Envelope::new(Payload::Hello {
        version: ProtocolVersion::CURRENT,
        client: "fixture".into(),
    })
    .encode()
    .expect("encode");
    bytes.extend_from_slice(b"trailing");
    let err = Envelope::decode(&bytes).expect_err("must reject");
    assert_eq!(err.code(), "malformed_message");
}

#[test]
fn rejects_unsupported_versions() {
    let newer = Envelope {
        version: ProtocolVersion::new(1, 1),
        payload: Payload::Hello {
            version: ProtocolVersion::new(1, 1),
            client: "future".into(),
        },
    };
    let err = newer.encode().expect_err("must reject");
    assert_eq!(err.code(), "unsupported_version");

    let major = Envelope {
        version: ProtocolVersion::new(2, 0),
        payload: Payload::Hello {
            version: ProtocolVersion::new(2, 0),
            client: "future".into(),
        },
    };
    assert_eq!(
        major.encode().expect_err("must reject").code(),
        "unsupported_version"
    );
}

#[test]
fn negotiates_compatible_minor_versions() {
    let local = ProtocolVersion::new(1, 2);
    assert_eq!(
        local.negotiate(ProtocolVersion::new(1, 1)),
        Ok(ProtocolVersion::new(1, 1))
    );
    assert!(local.negotiate(ProtocolVersion::new(1, 3)).is_err());
    assert!(local.negotiate(ProtocolVersion::new(2, 0)).is_err());
}

#[test]
fn identifiers_are_validated_on_deserialization() {
    let err = serde_json::from_str::<SessionId>("\"bad id\"").expect_err("must reject");
    assert!(err.to_string().contains("invalid session identifier"));
    let err = serde_json::from_str::<DocumentId>("\"\"").expect_err("must reject");
    assert!(err.to_string().contains("invalid document identifier"));
    assert!(DocumentId::new("ok.doc-1:2_3").is_ok());
}

#[test]
fn applies_patch_and_increments_revision() {
    let id = doc_id("doc-1");
    let mut document = Document::new(id.clone(), "hello").expect("document");
    let patch = Patch::new(
        id,
        0,
        vec![PatchOp::Insert {
            offset: 5,
            text: " world".into(),
        }],
    )
    .expect("patch");
    assert_eq!(document.apply_patch(&patch), Ok(1));
    assert_eq!(document.text, "hello world");
    assert_eq!(document.revision, 1);
}

#[test]
fn rejects_stale_patch_without_mutating() {
    let id = doc_id("doc-1");
    let mut document = Document::new(id.clone(), "hello").expect("document");
    let patch = Patch::new(id, 7, vec![PatchOp::Delete { offset: 0, len: 1 }]).expect("patch");
    let err = document.apply_patch(&patch).expect_err("must reject");
    assert!(matches!(
        err,
        ProtocolError::StaleRevision {
            expected: 7,
            actual: 0
        }
    ));
    assert_eq!(document.text, "hello");
    assert_eq!(document.revision, 0);
}

#[test]
fn invalid_later_operation_rolls_back_whole_patch() {
    let id = doc_id("doc-1");
    let mut document = Document::new(id.clone(), "abc").expect("document");
    let patch = Patch::new(
        id,
        0,
        vec![
            PatchOp::Insert {
                offset: 3,
                text: "d".into(),
            },
            PatchOp::Delete { offset: 99, len: 1 },
        ],
    )
    .expect("patch");
    let err = document.apply_patch(&patch).expect_err("must reject");
    assert_eq!(err.code(), "invalid_offset");
    assert_eq!(document.text, "abc");
    assert_eq!(document.revision, 0);
}

#[test]
fn rejects_non_boundary_and_overflow_offsets() {
    let id = doc_id("doc-1");
    let mut document = Document::new(id.clone(), "é").expect("document");
    let patch =
        Patch::new(id.clone(), 0, vec![PatchOp::Delete { offset: 1, len: 1 }]).expect("patch");
    assert_eq!(
        document
            .apply_patch(&patch)
            .expect_err("must reject")
            .code(),
        "not_char_boundary"
    );

    let patch = Patch::new(
        id,
        0,
        vec![PatchOp::Delete {
            offset: usize::MAX,
            len: 2,
        }],
    )
    .expect("patch");
    assert_eq!(
        document
            .apply_patch(&patch)
            .expect_err("must reject")
            .code(),
        "invalid_offset"
    );
}

#[test]
fn rejects_wrong_document_and_unknown_document() {
    let mut store = DocumentStore::new();
    store
        .open(Document::new(doc_id("a"), "one").expect("doc"))
        .expect("open");
    let patch = Patch::new(doc_id("b"), 0, vec![]).expect("patch");
    assert_eq!(
        store.apply_patch(&patch).expect_err("must reject").code(),
        "unknown_document"
    );
}

#[test]
fn rejects_too_many_operations() {
    let id = doc_id("doc-1");
    let ops = vec![
        PatchOp::Insert {
            offset: 0,
            text: String::new()
        };
        atto_studio_protocol::MAX_PATCH_OPS + 1
    ];
    let err = Patch::new(id, 0, ops).expect_err("must reject");
    assert_eq!(err.code(), "too_many_ops");
}

#[test]
fn rejects_oversized_text() {
    let id = doc_id("doc-1");
    let err = Patch::new(
        id,
        0,
        vec![PatchOp::Insert {
            offset: 0,
            text: "x".repeat(MAX_TEXT_BYTES + 1),
        }],
    )
    .expect_err("must reject");
    assert_eq!(err.code(), "text_too_large");
}

#[test]
fn event_log_requires_monotonic_sequence() {
    let mut log = EventLog::new(session_id("s-1"));
    log.push(EventKind::SessionCreated).expect("push");
    let duplicate = Event {
        seq: 1,
        session_id: session_id("s-1"),
        kind: EventKind::SessionClosed,
    };
    let err = log.append(duplicate).expect_err("must reject");
    assert!(matches!(
        err,
        ProtocolError::EventSequence {
            expected: 2,
            actual: 1
        }
    ));
    let wrong_session = Event {
        seq: 2,
        session_id: session_id("s-2"),
        kind: EventKind::SessionClosed,
    };
    assert_eq!(
        log.append(wrong_session).expect_err("must reject").code(),
        "invalid_identifier"
    );
    assert_eq!(log.events().len(), 1);
}

#[test]
fn prototype_patch_checks_identity_version_and_utf8_bytes() {
    use atto_studio_protocol::Patch;

    let mut patch = Patch {
        document: 1,
        revision: 3,
        replacement: "é".into(),
    };
    assert_eq!(patch.next_revision(1, 3, 2), Ok(4));
    assert_eq!(patch.next_revision(1, 3, 1), Err(Conflict::TooLarge));
    assert_eq!(patch.next_revision(2, 3, 2), Err(Conflict::WrongDocument));
    assert_eq!(patch.next_revision(1, 4, 2), Err(Conflict::Stale));
    patch.revision = u64::MAX;
    assert_eq!(
        patch.next_revision(1, u64::MAX, 2),
        Err(Conflict::Exhausted)
    );
}
