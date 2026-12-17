# atto-studio-protocol.rs

Typed internal service contracts for [Atto Studio](https://github.com/atto-studio).

**Rust prototype.** The in-memory patch type checks document identity, revision and UTF-8 byte limits. Wire encoding remains open. The broader capabilities and acceptance criteria below remain design goals.

## Local checks

With stable Rust and Cargo installed, run `cargo test --offline --all-targets` from the repository root. The initial tests use only the standard library.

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
