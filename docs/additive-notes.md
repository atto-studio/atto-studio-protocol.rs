# Additive notes — atto-studio-protocol

Branch: `additive-tests-docs-2026-12-20` (from `main`).

## What was added

- `tests/additive_contracts.rs` — 7 integration tests using only the public
  API, covering cases not exercised by `tests/protocol.rs`:
  - Version negotiation for equal and older-minor peers, lower-major
    rejection, `Default`/`CURRENT`, and `Display` formatting.
  - Identifier length boundaries (64 accepted, 65 rejected for both kinds),
    kind-specific error messages, and `TryFrom<String>` validation.
  - Document creation at exactly `MAX_TEXT_BYTES` / `+1`, patches with
    exactly `MAX_PATCH_OPS`, insert-at-end / replace multi-byte / zero-length
    delete, insert past the end, and delete whose end is not a char boundary.
  - `apply_patch` wrong-document, revision overflow at `u64::MAX`, and
    document-too-large rejection, all asserting the document is unchanged.
  - `DocumentStore` duplicate open, `close` returning the document once,
    and the `MAX_DOCUMENTS` limit.
  - `EventLog` `push`/`append` sequencing, gap and zero-sequence rejection,
    and the `MAX_EVENTS` limit.
  - `Envelope` validation bounds (Hello client 256/257, Error code/message
    limits), Ack/Event round-trips, `Envelope::new` stamping `CURRENT`, and
    `encode` rejecting a patch whose encoded form exceeds
    `MAX_MESSAGE_BYTES` even though each op passes `validate()`.
- This document.

No existing file was modified and no dependency was added.

## Remaining gaps

- Windows builds/tests: **NOT_EXECUTED** — no Windows runner is configured;
  only Linux CI has passed. Do not claim Windows support.
- Licensing: **pending** — no `LICENSE` file exists; public visibility is not
  a license grant.
- Publishing: `publish = false` in `Cargo.toml`; nothing is published.
- The external agent protocol lives in `atto-studio-agent-protocol`; this
  crate deliberately does not define it, and no cross-crate conformance test
  exists yet.
- No `.atto` fixture was added: this repo's fixtures are JSON
  (`fixtures/*.json`), it has no `.atto` files, and no Atto syntax to
  exercise, so `fixtures/additive/` was skipped.

## Future work

1. Add a Windows CI runner (x86-64 and ARM64) and record VERIFIED /
   NOT_EXECUTED evidence per platform before claiming Windows support.
2. Decide and add a license (`LICENSE` file plus `license` metadata) and a
   private vulnerability-disclosure channel.
3. Add a cross-crate conformance test against `atto-studio-agent-protocol`
   (or a shared fixture set) and a fuzz/property test for `apply_patch`
   transactional rollback on random op sequences.
