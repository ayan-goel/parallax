# 0143 · Separate browsing, asking and adding a repository

**Accepted for the web preview · 2026-12-31** · [Specification](../../SPEC.md#1-product) · [Checklist and screen audit](../interface-review.md)

## Context and decision

The original map combined three text inputs. Ask repeated the map, and the GitHub route led with installation instructions. A palette change alone would leave these paths competing for attention. Separate them while retaining the existing hashes and data contracts.

The map shows the source, observation and evidence together. Ask uses the selected repository, offers examples and makes room for one answer. Editing clears the previous response. Switching back to the map clears submission state so returning cannot reissue a planner request. Add repository leads with the public URL and keeps GitHub App setup separate. This adds one navigation step to paste a URL and leaves the map available for browsing. The rulebook links to a behavior selection view and acknowledges a saved rule or pending proposal only after the server responds.

The desktop navigation uses a rail. A native dialog provides the same links on small screens. Shared type, color, spacing and focus styles apply to the editors, reviews and guided demo. Labels carry evidence status independently of color. Long raw test data can expand in place. The reviewed inputs, approval gates and exact results retain their original scope.

## Compatibility and checks

The frontend adds an optional `#map/<project>/new` view. Existing links, saved rules, server, calculation engine, dependencies and report formats require no migration. A clean browser can check the sample and guided demo without a model. From `app`, run `npm run build` and `npm test`, then follow the [screen audit](../interface-review.md#screen-audit) at phone and desktop widths. Review the live installation and planner screens with authorized test accounts before a release. Local checks alone cannot establish accessibility for every assistive technology.
