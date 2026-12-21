# atto-studio-protocol.rs

Typed internal service contracts for [Atto Studio](https://github.com/atto-studio).

> Status: local hardened scaffold of the versioned internal service contracts, with fixtures and negative parsing tests. Nothing is published; Linux CI passed on GitHub Actions; Windows and other non-host platforms are NOT_EXECUTED.

## Implementation status

- Typed versioned message schemas exchanged between IDE, harness and local services.
- Bounded messages (1 MiB), text payloads (256 KiB) and patch operation counts (1024); oversized input is rejected, not truncated.
- Validated identifiers on construction and deserialization; structured stable error codes that do not echo untrusted payloads.
- Transactional patches reject stale base revisions; fixtures `fixtures/hello.json`, `patch.json`, `ack.json` round-trip in tests.
- Compatibility `Patch` / `Conflict` whole-buffer contract from the earlier prototype (`Patch::next_revision`); newer service traffic uses `DocumentPatch`.

## Build and test

Use a current stable Rust toolchain (verified with rustc/cargo 1.98.0):

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

## Verification record

- Date: 2026-12-20
- Platform: macOS 26.6.2 arm64 (Apple Silicon)
- Toolchain: rustc 1.98.0 (88d9e12ae 2026-08-18), cargo 1.98.0 (797e8a9bc 2026-08-05)
- Implementation revision: `d90ed127c5622e3ea6439b1d02e2e1a5248aab2b` (this README status update is the following documentation-only commit)
- Source audit: no `LICENSE` file added (licensing pending); `#![forbid(unsafe_code)]`; crate lints deny `clippy::all` and `missing_docs`; shell-interpolation greps clean; `src` has no `unwrap`/`expect` (test code uses `expect` only in tests).
- Evidence labels: `VERIFIED` = command executed locally with the stated outcome; `FAILED` = executed and failed (none at final verification); `NOT_EXECUTED` = not run or not available.

| Check | Outcome |
| --- | --- |
| Formatting: `cargo fmt --all -- --check` | VERIFIED (pass) |
| Lints: `cargo clippy --all-targets --all-features -- -D warnings` | VERIFIED (pass) |
| Tests: `cargo test --all-targets --all-features` | VERIFIED (17 passed, 0 failed) |
| GitHub Actions CI on `ubuntu-latest` | VERIFIED (run 50713147273 passed for revision `746bfd0ab1bc94416e0cdcf703d26db924fc876d`) |
| Windows builds/tests | NOT_EXECUTED (no Windows runner configured) |

## Known limitations and non-claims

- No network transport or live service integration is implemented; this crate owns schemas and validation only.
- External agent protocol messages are intentionally owned by `atto-studio-agent-protocol`, not this crate.
- Linux CI passed on GitHub Actions; Windows and other non-host platforms are NOT_EXECUTED.


## Scope and ownership

Owns internal schemas; external agent protocol is separate.

## Planned capabilities

- Document revisions, transactional patches, session IDs and events.
- Version negotiation, structured errors and fixtures.

## Security and correctness requirements

Bound message sizes; reject unsupported versions and invalid revisions; identifiers are not authorization. Fail closed on invalid input or missing authorization. Record actionable errors without secrets.

## Initial acceptance criteria

Round-trip fixtures; reject malformed, oversized and stale messages. Record exact source revisions, commands, platform and actual outcomes; distinguish VERIFIED, FAILED and NOT_EXECUTED.

## Dependencies and integration

- [Desktop IDE](https://github.com/atto-studio/atto-studio.rs)
- [Harness](https://github.com/atto-studio/atto-harness.rs)
- [Agent runtime](https://github.com/atto-studio/atto-agent.rs)
- [Internal protocol](https://github.com/atto-studio/atto-studio-protocol.rs)
- [Atto language and tooling](https://github.com/atto-lang): canonical syntax and upstream compiler services.

Links identify integration boundaries, not released dependencies. Pin compatible revisions once interfaces exist.

## Roadmap

1. Define architecture, interfaces and threat model.
2. Create minimal buildable scaffolding and deterministic fixtures.
3. Implement acceptance criteria and negative tests.
4. Qualify applicable macOS, Linux and Windows targets, including ARM64 and x86-64, before claiming support.

## Contributing and licensing

Use focused pull requests with reproducible evidence. Do not commit secrets or private source. Report suspected vulnerabilities privately to maintainers rather than publishing exploit details. License selection and a dedicated disclosure channel remain pending; public visibility is not a license grant.
