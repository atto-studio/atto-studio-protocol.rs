# atto-studio-protocol.rs architecture

Status: design notes for the current prototype. The README remains the
authority on scope.

## Role in the workspace

The protocol crate is the foundation of the dependency graph:

```
protocol ──► sandbox, harness ──► studio, code ──► integration
                                    models ───────┘
agent (standalone)
```

Nothing depends on it except other crates; it depends on nothing. Every type
in it is a plain data type with `Debug + PartialEq + Eq`, which is what lets
every other crate assert on behaviour without mocking.

## The two types

### `Patch`

```rust
pub struct Patch {
    pub document: u64,
    pub revision: u64,
    pub replacement: String,
}
```

A patch is a *proposal*, not a command: it names the document it targets, the
revision it was produced against, and the full replacement text. Whole-text
replacement (rather than ranges) is a prototype simplification that keeps the
conflict rules total; revisit if edits ever need to be partial.

### `Conflict`

`next_revision` is the only behaviour in the crate, and its check order is
part of the public contract:

1. `WrongDocument` — the patch does not target this document id.
2. `Stale` — the patch's revision is not the current revision.
3. `TooLarge` — the replacement exceeds `max_bytes` (UTF-8 bytes, not
   characters).
4. `Exhausted` — the revision counter cannot advance (`u64::MAX`).
5. Otherwise `Ok(revision + 1)`.

Order matters: identity and freshness are cheaper and more informative than
size, so they are checked first. `tests/contract.rs` pins the order by
constructing patches that fail two checks at once.

## Design rules

- **Total function.** `next_revision` returns `Result<u64, Conflict>` for every
  input; there is no panic path and no I/O.
- **Fail closed.** An unknown document, a stale revision and an overlong
  patch are all errors, never silent acceptances.
- **Byte limits.** `replacement.len()` is UTF-8 bytes, matching how budgets
  are counted elsewhere in the workspace (harness, code).
- **No allocation on success paths beyond the patch itself.** The crate moves
  `replacement` into the buffer rather than copying it.

## Consumers

- `atto-studio.rs` wraps every `Conflict` in `Rejection::Conflict`.
- `atto-harness.rs` returns `Patch` values from `propose`.
- `atto-studio-integration.rs` exercises the full path end to end.