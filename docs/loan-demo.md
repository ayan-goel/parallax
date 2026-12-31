# Show a loan quote changing in 90 seconds

Open **Guided demo** in the navigation (under **Menu** on phones), or go straight to `/#tour`. Present by screen share. Guests need no account, repository access or pairing. Keep the personal preview and any sign-in link private.

## What to say

| Click | Say |
| --- | --- |
| **Connect repository** | “This is a real public loan calculator. We’ll use one [fixed version of its payment code](https://github.com/PraveenMarappan/Lend-Easy/blob/a976563bbab3f4d698e6ff88c789b66d1d1428de/src/pages/EmiCalculator.tsx#L23-L43). The setup is prepared. The numbers come from running the code.” |
| **Ask** | “What is the monthly payment on 100,000 at 8% for 5 years?” |
| **Approve and run** | “Check the assumptions with me. We supply ₹100,000, an annual rate of 8% and 60 months. We capture the value the calculator would send to the screen.” |
| **Save rule** | “It returned ₹2,027.64 a month. Let’s keep this quote consistent. The rule remembers the exact unrounded payment, those inputs and our reason.” |
| **Check this change** | “Suppose someone rounds the monthly rate to 0.67% before calculating. Would you ship that change?” Pause. “Now it’s ₹2,029.55. The rule caught an increase of ₹1.91 per month.” |
| **Undo and recheck** | “The original amount matches again. Which quote, fee or refund in your system would you want to protect like this?” |

For a second example, select **New demo** and replace 8% with 6%. The same edit leaves the monthly payment at ₹1,933.28 because the monthly rate is already 0.50%. Only the reviewed loan is tested. The exercise leaves GitHub untouched and makes no claim about the whole app or other borrowers.

## Setup checklist

- **Existing private preview.** Use a browser with first-party cookies enabled. Open the demo and connect once before presenting to check access to the file. Return to `/#tour` for a fresh start. The server caches the verified source for 12 hours. Reloading the individual walkthrough in the same browser restores its step until the session expires, at most 12 hours. The demo keeps its rule separate from ordinary projects. **Export saved rule** downloads a version 5 copy for [local preflight](../app/README.md#agent-preflight).
- **Fresh local host.** Use a checkout of this branch, Node 24.22.1, npm, a private writable `app/data` directory or `DATA_DIR`, and port 4173. The host needs npm registry access for installation and HTTPS to `raw.githubusercontent.com` for an uncached file. From the repository root run the commands below and visit [the local demo](http://localhost:4173/#tour). No Rust, Z3, GitHub App, model account or API key is required.

```sh
cd app
npm ci --ignore-scripts
npm run build
npm start
```

## If someone wants to try their code

- **Public TypeScript.** Exit the demo, choose **Add repository**, paste a public GitHub URL and select **Build map**. Open **Ask** to try a question. Use synthetic examples. Ordinary checks need no login. The initial map inspects up to six files. A different project may return **Not checked**. The prepared edit belongs only to the loan demo.
- **Optional live Codex suggestions.** On a trusted private Blob host, the operator needs the Blob CLI, an active connected ChatGPT plan with more than 5% weekly capacity left and one dedicated GPT-6.3 Astra session at max. Follow [operator setup](../app/README.md#operator-setup) once. The Node service needs `PARALLAX_CODEX_SESSION`. Its sign-in command `node scripts/agent-signin.ts` must use the same data directory. Open the one-use path privately within 60 seconds. **Tax with Codex** under **Add repository** confirms pairing for this browser session. Only eligible unanswered questions about public projects send source excerpts and the question. Review all stand-ins before running.
- **Private code or real PR checks.** Skip these during the walkthrough. They require the separate [GitHub App installation and permissions](../app/README.md#private-github-app-setup) and a maintainer. A public demo session grants no such access.
