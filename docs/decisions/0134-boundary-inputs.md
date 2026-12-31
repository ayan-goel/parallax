# 0134 · Test numerical boundaries and preserve exact integer inputs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

The release-pair sample exercised one changed function on its initial run and missed a rounding edit. Application calculations taking imported records were not reached. A separate monetary utility required values beyond the integer precision of JavaScript Number.

## Evidence and limits

- Add adjacent binary64 numbers around half steps to inferred rounding inputs, varying one component while keeping others near zero if possible. Keep the existing 256-call automatic limit and 64-input typed scenario cap. This can displace other generated inputs. It never implies dense coverage. [Boundary-focused test generation](https://doi.org/10.1109/12.863034) motivated testing neighbors explicitly. We do not implement that paper's number-theoretic generator.
- Resolve direct named imports and small record intersections from the same in-memory snapshot. Stop at twelve parsed source files, depth seven or an unresolved or conflicting definition. Keep typed examples separate from the original module's public call graph. A small record can produce an output from a helper that is never observed by an ordinary caller. Comparison with a published rounding change demonstrates relevance but gives no general guarantee.
- Exercise anonymous default arrows through the default module binding. Name the input by file and retain its binding with the saved rule. Refuse an implicit switch to a named operation. Generate explicitly typed BigInt arguments and store them as tagged decimal strings of at most 128 digits. A plain string, a numeric array and a returned object are different observations. Leave BigInt outside the formal subset. A rule must use the same input representation on replay.
- A new export with a BigInt, a record-valued point or a default export needs version 3. Older forms are still accepted for their original scope. Never accept an older tag on the new fields. No change to the Rust contract or release authority.

## Validation

Run the boundary, record, receiver and limit tests from app/, including an absent type file, a half-step regression, a changed default binding and 9007199254740993 plus one. Check the [fixed release pairs](../../benchmarks/rulebook/maps/README.md) and the independently selected last group. Counts include every skipped callback. No assertion about money correctness or proof of all behavior follows.
