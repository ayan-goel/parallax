# Parallax web app

Use Node 24.22.1 from this folder. Run `npm ci --ignore-scripts`, `npm test`, then `npm run dev` and visit http://localhost:4173. For the compiled interface run `npm run build` followed by `npm start`. No login or AI key is needed for the playground.

Paste one named TypeScript function or exported const arrow per side. Keep the same name and argument order. Use typed numbers, strings, booleans, homogeneous literal unions or dense number arrays. Compare explicit values or inclusive integer ranges. The default number range is 0 through 1,000. Try Inputs to change it. For custom fractional inputs switch the range to a list. The tool compares JavaScript runtime outcomes after stripping types. It does not type-check a project.

A review can retain a new output or require the original output for just one input or the selected group. Examples are stored in this browser. Playground source is sent to the analyzer but is not saved in the rule. Never paste secrets. Keep real customer data out of examples.

Only the declared outputs on tested inputs are covered. Sampling, unsupported syntax, runtime limits, signed zero and non-finite outputs do not yield a general proof. Do not equate the bounded comparisons here with the Rust CLI's formal model results.

## Review a sample pull request

Open Reviews, then Review sample PR. Mark the $100 boundary as Bug, explain why, then apply the sample fix. Accept the other price change as Intended. Simulate the merge and try the next edit. Your review decisions and history remain available in that browser session. No GitHub account or external writes are involved.

## Private GitHub App setup

The live workflow requires an owner-operated GitHub App and a public HTTPS origin. No registration is required for local use. Register the callback at `/api/auth/callback` and webhook at `/api/webhook` under the public origin. Request repository contents and pull requests read-only, metadata read, and Checks write. Subscribe to pull requests, installation and installation repository events. Install only on selected repositories. Configure the server with PUBLIC_ORIGIN, GITHUB_APP_ID, GITHUB_APP_SLUG, GITHUB_CLIENT_ID, GITHUB_CLIENT_SECRET, GITHUB_PRIVATE_KEY and GITHUB_WEBHOOK_SECRET in the hosting secret manager. Never put these in frontend environment variables. Installations need the webhook to reach the service. A maintainer with write access signs in with GitHub and selects a repository under Reviews. Permission is rechecked for each request. Use Check PR for already-open changes.

A protected base may declare up to six files in `.parallax/typescript.json`:

```json
{"version":1,"operations":[{"path":"src/shipping.ts","unit":"usd","domains":{"subtotal":{"min":0,"max":200},"member":{"values":[false,true]}}}]}
```

The example bounds are integer dollars. Use explicit lists for fractional inputs. A protected rule stores expected outputs on the actual reviewed inputs. A reviewer other than the PR author records a reason and selects either the whole change group or one input. Bug keeps the old outcome and flags the PR. Intended is held for a verified merge. New commits supersede pending decisions. Conflicts require explicit retirement of the prior rule. Keep the check advisory. Code, example values, identities and reasons are sensitive. Run one server with DATA_DIR on a private durable disk, protect backups, and review retention before onboarding customers. This preview does not provide enterprise audit integrity.
