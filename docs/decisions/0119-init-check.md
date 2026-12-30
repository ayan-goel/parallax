# 0119 · Generate a first unapproved equivalence check

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

An owner of a Rust repository needs typed inputs before using the existing inspection and verification commands. [Draft a first check](../repository.md#draft-a-first-check) by reading one explicit committed file and its optional shared declaration at one resolved revision. Infer a possible interface with the bounded token reader. Reparse the entire unit with the existing comparison grammar and type-check the resulting model against the proposed specification. Reject unsupported code or ambiguous inputs with no partial proposal.

The v1 repository_draft document contains Git identities, the symbol, a [single-check configuration](0118-repository-checks.md), a version 1 specification and review guidance. Keep the ID and suggested paths within the same repository schema. A scalar check compares one output. Methods compare the tag and bits and, where supported, the numeric error code. Declare all requirements required and unapproved. Scope explicitly states the full input domain and equality assumption.

## Tradeoffs and migration

Infer neither business intent nor approval from existing code. Identical wrong implementations can be equivalent. For intentional changes, replace inappropriate equalities with reviewed conditions before adoption. Print JSON rather than making in-place edits to an existing policy. Drafting reads no working-tree replacement, starts no provider or proof tool, and changes no existing verification or approval format.

## Validation

Run the guide, `cargo test --locked -p parallax-cli --test revisions starter::` and `cargo test --locked -p parallax-rust --lib starter::`. Use the scalar, private helper, signed trait, custom error and external trait examples. Verify each generated check with the ordinary repository command. A proven unapproved comparison must remain incomplete. Reject malformed syntax, unsupported bodies, extra methods, missing inputs, invalid IDs and collisions that prevent an unambiguous interface.
