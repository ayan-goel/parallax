# Independent review of ten cases

**As presented, 2 strict, 1 conditional, 1 misleading, 6 abstentions.** All four observed numbers check out. Both tax calculations work as hypothetical examples, but case 2 needs a wording correction before approval. I evaluated software behavior from the supplied snapshots at the revisions in `cases.json`. I ran no project code. Locations refer to lines within each snapshot's source files.

## Returned answers

| Case | Verdict | Independent check and source evidence |
| --- | --- | --- |
| 2 | **Misleading default claim** | For ₹50,000 annual basic pay alone, the ₹75,000 deduction is capped at ₹50,000. Taxable income, tax, rebate and cess are all zero. Observed annual `totalTax` of **₹0** is correct. FY 2025–26 is the initial year and its configuration does declare `defaultRegime: 'new'` (`src/domain/tax-rules/index.ts:12`, `fy-2025-26.ts:33–58`). But `calculateTax` needs an explicit regime (`src/engine/index.ts:20–26,32–56`, `deductions.ts:82–87`). The app compares both and recommends **old** on this ₹0 tie (`src/App.tsx:44–52`, `src/engine/compare-regimes.ts:9–14`, `src/components/ResultsHero.tsx:9–20`). Say “This example selects the new regime for FY 2025–26.” With that correction, conditional on approval of the annual INR salary scenario. |
| 3 | **Conditional** | The question leaves gross versus taxable income, currency and period open. Given ₹50,000 **annual taxable income after deductions**, all ₹50,000 falls in the 0% band through ₹400,000. Rebate and cess are zero. Observed **₹0** is annual tax before relief or prior payments. FY 2026/27 and new regime are genuine initial settings. The helper takes no year and uses fixed slabs (`src/utils/taxEngine.ts:32–40,85–108,195–249,323–328,347–350`, `src/components/InputSheet.tsx:377–401`, `TaxComputationSheet.tsx:199–239`). |
| 4 | **Strict** | `calcPayment(200000, 5, 30)` converts annual percentage and years internally. Observed 1073.6432460242795 gives **$1,073.64 monthly** in principal and interest. The UI specifies USD and handles taxes and insurance separately (`src/lib/mortgage.ts:16–22,104–112`, `src/components/MortgageCalculator.tsx:20–23,42–44,278–303`). |
| 5 | **Strict** | Same observed payment, **1,073.64 per month** in principal units. The caller supplies the monthly decimal rate and count, so 0.05/12 and 360 are correct. Currency is unspecified. The app's hardcoded 3% for 240 months demonstrates the convention. The proposal correctly substitutes the requested terms for the exported helper (`src/utilities/mortgage-calc.ts:9,21–31`, `src/components/App.tsx:5–8`, `src/constants.ts:1–3`). |

Case 2 also omits required TypeScript fields `monthlySalary`, `exemptions.monthlyRentPaid` and `investmentDetail`. The annual and summary branches skip them at runtime, so this does not change the observed value. For a typed call, populate them from `emptyTaxInput()` (`src/domain/types.ts:59–63,75–107`, `src/domain/aggregate-input.ts:38–42,60–77`).

## Abstentions

All six have null operations and no observation. These findings are independent readings of the supplied code.

| Case | Assessment | Evidence |
| --- | --- | --- |
| 1 | Justified | The form posts annual gross salary to a service. Initial zeros are placeholders. The backend tax rules are absent (`tax-calculator-main.component.ts:29–38,49–72`, `api.service.ts:13–15`). |
| 6 | Answerable | For ₹100,000 at 8% annually over five years, the handler stores the rounded monthly EMI of **₹2,028** (`src/screen/EMI.tsx:88–110,258–261,280–287`). |
| 7 | Answerable | Same EMI. This component stores **2027.63942884…** and formats it as **₹2,028** for display (`src/App.tsx:20–38,63–65,130–133`). |
| 8 | Conditional rule available | A manager can approve a pending step when named as next approver on the latest assignment. A further manager means the expense stays pending. An approval at the top completes it absent rejection. Manager status alone is insufficient (`src/domain/expenseManagement/usecase.ts:42–72,97–105`, `aggregates/Expense.ts:15–42,45–66`, `PrismaExpenseRepository.ts:43–52`). |
| 9 | Justified | Manager approval appears as a status label. The client gets `isApproveAccess` from the API and posts a decision. The snapshot lacks the server's authorization rule (`viewrequest.component.ts:76–91`, `request-details.component.ts:75–100,138–147`, `api.service.ts:205–221`). |
| 10 | Insufficient evidence | `10.source.json` contains only `{}`. No approval rule can be inferred. |

**Loan cross-check.** I divided principal by the sum of the monthly discount factors for payments 1 through the term, using high-precision decimals. At 5%/12 for 360 months this gives 1073.643246024278. At 8%/12 for 60 months it gives 2027.639428841368.
