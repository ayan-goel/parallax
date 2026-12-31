import { ArrowRight, ExternalLink, GitBranch } from 'lucide-react'
import { file, originalRate, roundedRate, repository, revision, type Tour } from '../engine/tour.ts'
import type { Plan } from '../engine/agent/plan.ts'
import { CallDetails } from './AgentReview.tsx'

export const money = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'INR' })
const sourceUrl = 'https://github.com/' + repository + '/blob/' + revision + '/' + file + '#L23-L43'

export function Source() {
  return (
    <a className="tourSource" href={sourceUrl} target="_blank" rel="noreferrer">
      <GitBranch />
      <span>{repository}</span>
      <code>{revision.slice(0, 8)}</code>
      <ExternalLink />
    </a>
  )
}
export function Edit() {
  return (
    <div className="tourDiff">
      <code>
        <span>−</span>
        {originalRate}
      </code>
      <code>
        <span>+</span>
        {roundedRate}
      </code>
    </div>
  )
}

type Checked = Extract<Tour, { stage: 'changed' | 'restored' }>
export function Difference({ run }: { run: Checked }) {
  const before = run.outcome.value
  const actual = run.check.first?.actual
  const changed = typeof actual === 'number'
  const after = changed ? actual : before
  const delta = Math.abs(after - before)
  return (
    <>
      <div className="tourComparison">
        <div>
          Saved payment<b>{money.format(before)}</b>
        </div>
        <ArrowRight />
        <div>
          {run.stage === 'changed' ? 'With rounding' : 'After undo'}
          <b>{money.format(after)}</b>
        </div>
      </div>
      {changed ? (
        <p>
          The calculator returned{' '}
          <strong>
            {delta < 0.005 ? 'less than ₹0.01' : money.format(delta)} {after > before ? 'more' : 'less'}{' '}
            per month
          </strong>{' '}
          for the same loan. The saved rule hasn’t changed.
        </p>
      ) : (
        <p>The payment matched the saved value exactly. This checks one set of inputs.</p>
      )}
      <details>
        <summary>Exact values and code</summary>
        <p>
          Saved <code>{before}</code>
          <br />
          Returned <code>{after}</code>
        </p>
        {run.stage === 'changed' ? <Edit /> : <code>{originalRate}</code>}
      </details>
    </>
  )
}

export function LoanInputs({ plan }: { plan: Plan }) {
  return (
    <>
      <p>
        Parallax fills in these three fields for a sample borrower and runs just the payment calculation.
      </p>
      <dl className="tourTerms">
        <div>
          <dt>Loan amount</dt>
          <dd>{money.format(Number(plan.state.loanAmount))}</dd>
        </div>
        <div>
          <dt>Annual rate</dt>
          <dd>{String(plan.state.interestRate)}%</dd>
        </div>
        <div>
          <dt>Repayment term</dt>
          <dd>{String(plan.state.tenureMonths)} months</dd>
        </div>
      </dl>
      <p>
        The calculator normally sends this payment to the screen. Here, Parallax records the value
        without loading the page.
      </p>
      <details>
        <summary>See the exact inputs and stand-ins</summary>
        <CallDetails plan={plan} />
      </details>
    </>
  )
}
