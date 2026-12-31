# First use on public finance repositories

**December 30, 2026 · Browser walkthrough by the developer.** This is a usability check with synthetic inputs. No customers participated. Nothing here measures willingness to pay, time saved or the correctness of a financial policy.

## What happened on first contact

All 15 repository URLs opened in the signed-out preview. A loaded map only means Parallax obtained a source selection. The initial inspection covers up to six TypeScript files. The evidence below concerns particular questions and inputs. It cannot establish the share of an application that works.

The first three projects exposed the original problems. The next six guided changes to discovery, questions and input controls. Two more groups of three were tried after the input form worked. **None of those last six initial questions got a direct result on the first map.** One got the requested calculation after choosing an operation and filling in the amount. One supported a useful different calculation. The other four stayed unanswered. Fixes to wording, links and amount prefilling followed these trials, so the projects are now development examples.

Across all rounds, I saved individual observations in six private preview workspaces, including the two later examples. That count includes work after tuning and a different calculation in one repo. It is neither an independent success rate nor evidence of six validated financial products.

## Method

I selected projects from GitHub metadata searches for TypeScript tax calculators, fee calculators and expense approvals. I pasted their public URLs into the compiled app, inspected the initial view, asked in ordinary language and followed the available controls. A question counts as answered directly only if the requested calculation or decision appeared with its actual scope before following a suggestion, opening another file or entering inputs. A proof of an unrelated helper does not count. A source link counts as a lead only.

Source was read at GitHub revisions shown below. The app executed selected operations in its isolated guest, without running repository install scripts, calling finance providers or changing any upstream repository. The trial used default branch URLs. To repeat on the same source, check the revision displayed by the app against each link. Later revisions may differ. No account, private code, production data or hosted AI was used.

### Original problems

| Public revision | Question | Result after changes |
| --- | --- | --- |
| [Wolt delivery calculator](https://github.com/tvntvn13/wolt-calculator/tree/e157694cc8e19405e70aabc84d75d4c7ce225986) | When is delivery free? | Input parsers originally came first. A replayed cart of 200 had a fee of 0. A cart of 10 had a fee of 2. Both recorded two items and distance 500. Saved the first, refreshed and found the matching rule. No threshold inferred. |
| [OpenPAYE](https://github.com/clarkemedia/openpaye/tree/19ad7789a4170fb5e522e87e48082df9db64c376) | How much tax do I pay on 50000? | The original map highlighted a URL builder. Replaying the test wrapper exposed income tax of 7,200 in 2025 and 2026 and 6,450 in 2027 on an annual amount of 50,000. The third displayed year was original case 2. Saved it without including other deductions. |
| [FinPilot](https://github.com/Abhinavhaldiya/FinPilot/tree/c0650b94cf2416d94b7a64686038d2ec3efcbe3b) | Who can approve a reimbursement? | No decision ran. The previous empty view sent me to nonexistent examples. The new view identifies JavaScript files outside the map and lets me inspect a TypeScript claims screen. That screen still did not establish authorization. |

### Subsequent development cases

| Public revision | Question | What a user could do |
| --- | --- | --- |
| [Customs calculator](https://github.com/korzhyk/customs-calc/tree/2fcc217e764bf35b30c86eb7633bd64531812f3e) | How much VAT do I pay on 500? | Unchecked. Open the tax function at line 13. It references state and a rate helper. No conversion rate was supplied. |
| [Expensly](https://github.com/lakshya324/expensly/tree/d65597cfa2367480b58928be96d8af3e3471c976) | Who can approve an expense? | Unchecked. The large repository opened via selected files from its tree. A filename suggested a possible authorization check. |
| [PayPal fee calculator](https://github.com/x64Bits/paypal-fee-solid/tree/aeac613c3f5a1bc0b463b5954eae8cbd6792429e) | How much is the fee on 100? | Unchecked. The calculation at line 5 references browser storage. The revised view leads there ahead of styling files. No percentage guessed. |
| [Contractor simulator](https://github.com/fcireza/simulator-contract-uy/tree/1b53ead4935f11d4b22d07340a57a43f1ebb6811) | How much tax on 50000? | The broad question stayed unanswered. A narrower VAT comparison at income 100 gave 22 for “local” and 0 for “exterior”. Saved the second row independently. |
| [Canada tax calculator](https://github.com/randomdipesh/canada-tax-calculator/tree/d2a863a307e06ba38682e6e055d2624c7c37a726) | How much tax do I pay on 50000? | Unchecked. Paths to a UI and rate data did not produce a calculation. |
| [Indian financial calculators](https://github.com/Ammar-32-dev/indian-financial-calculators/tree/f94713508e700216de8ecb5e3618d99e8efbabe4) | How much interest do I pay on 100000? | The starting grid missed that amount. Ran the loan calculation at 100000 with annual rate 5 and tenure 2 years. It returned total interest 5291.335361764635. Saved all six fields, refreshed, and asked again to find the matching rule. |

### First tries following the input editor

| Public revision | First question | Later action and outcome |
| --- | --- | --- |
| [Labour tax calculator](https://github.com/coders-for-labour/tax-calculator/tree/4b5a0ebb7a20d5a04dbc59cc9280ec388718612b) | How much income tax on 50,000? | Unchecked. Two code locations were identified. Following the test links to six additional files also gave zero usable results. |
| [Grow](https://github.com/develper21/grow/tree/b2e7439dfd007fe54fb24d9a753191ed00860f75) | How much interest do I pay on 100000? | Unanswered. A different operation, simple return, produced 15 when start and end NAV were 200 and 230. Saved this result. |
| [Travel agent](https://github.com/abharadwaj09/Travel-agent/tree/b81896e7364ef40bfbc034018d7e76300a936d5d) | Who can approve a reimbursement? | Unchecked. Five TypeScript files were inspected. Two UI locations gave clues but no approved role. |
| [Neticents](https://github.com/nathanielseth/neticents/tree/44f3bf374d4211f2cb46743545de01aa40416a48) | How much income tax on 50,000? | Opened Annual income tax and entered taxable annual income 50000. The code returned 0. Saved it and tried 500000, which returned 42500. The verified clamp helper did not prove any tax rule. |
| [Expense management](https://github.com/MohitSutharOfficial/odoo-expense-management/tree/c788b7f9478e6ddcf12c6d5a0c0749f851d1dd9a) | Can a manager approve an expense? | Unchecked. The question identified two possible decision functions, one on the client and one on the server. Neither was executed. The initial list had led with a file size helper. |
| [Move to Israel](https://github.com/quietnotion/movetoisrael/tree/bf15a7ab716eacd918b88a2e6a398e851a1ff31f) | What is the tax on 80,000? | Unchecked. I manually selected the seventh file, `src/lib/calc.ts`. The state tax and property tax functions needed more inputs. A parameter named state was initially mistaken for application state. That heuristic was corrected. |

## Readiness

The useful loop is a pricing or payroll owner choosing a calculation, checking assumptions, reviewing the result and saving one concrete expectation. A discrepancy can then block an agent locally or prompt human review. In a separate private preview I deliberately required a fee of 1 for the observed zero-fee order. Rulebook showed **Broken**, and History recorded creation and retirement. No production check ran.

A team still needs an engineer when the decision depends on a browser, provider, database, service object or an authorization path. The next test should include a developer and a policy owner who did not write the adapter, a decision they choose before seeing the map, and an actual change that should break their saved example. Record the first relevant result, assumptions the reviewer can identify, whether they save the right case, and whether the changed code is caught. Keep a distinct category for a useful alternative to an unanswered question.
