# 0117 · Compile a shared declaration-only trait crate

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

An implementation can live in a separate crate from the trait it implements. Comparing two methods by name alone cannot confirm that both implement the same interface. Supply one additional [trait source file](../fallible-rust.md#use-a-separate-trait-crate) for both revisions. Accept a single public Sized trait, an associated Error type and one required method over Self. Check every token and bind each implementation to the same declaration. A separate inherent block may supply the private helpers. Require the same concrete error type and variant map across revisions.

Compile the checked signature in the private build directory under the fixed crate name `contract`. Pass only the freshly built library to rustc with `--extern contract=libcontract.rlib`. Use fully qualified dispatch for both observations. Never import a supplied binary, project environment, arbitrary dependency graph or build script. Keep the ordinary harness and preexisting compilation flags unchanged when this option is absent.

## Evidence and migration

The v4 source diagnostic includes the raw declaration digest and qualified interface. Its compiler record includes the raw and normalized declaration digests, crate name, flags and link argument. Rebuild the library when replaying. The library file itself is an intermediate build product. The auditor checks compiler identity, generated code and concrete results, without assuming deterministic library bytes.

The Git v2 envelope takes the trait from the already resolved base commit and binds its exact path, blob and digest alongside the policy. Ignore candidate-side trait changes. Existing v1 Git envelopes and v1–v3 source evidence remain usable with their original inputs. The caller selects any trait file independently of saved evidence. No new dependencies.

## Validation and limits

Use the focused library, CLI and revision tests and the worked transfer example. Verify signed and unsigned wrappers, owned and borrowed receivers, unit and custom errors, and a proposed helper. Reject extra items, default methods, stale trait bytes, substituted associated types and the same trait at another path. Unsupported cases include default behavior, multiple trait methods, generics, blanket implementations and dynamic dispatch. No release authority.
