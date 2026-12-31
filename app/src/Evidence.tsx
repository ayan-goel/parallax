import { scope, testStep, type Behavior } from '../engine/catalog.ts'
import { display } from '../engine/types.ts'
export function unsupportedCount(count: number) {
  return count === 1
    ? 'One input had an unsupported result.'
    : count + ' inputs had unsupported results.'
}

export function Proof({ item, field }: { item: Behavior; field?: string }) {
  const fact = item.facts.find((x) => x.field === field)
  return (
    <details>
      <summary>Evidence & limits</summary>
      <p>
        {item.path} · {item.name}
      </p>
      {item.gap ? (
        <p>{item.gap}</p>
      ) : (
        <>
          <p>Test inputs · {scope(item)}</p>
          <p>
            {item.count.toLocaleString()} {item.count === 1 ? 'input ran' : 'inputs ran'} in isolated
            JavaScript. Only return values and supported errors are observed. External effects and other
            inputs remain unchecked.
          </p>
          {item.context && <p>{item.context}</p>}
          {item.proofGap && <p>{item.proofGap}</p>}
          {item.omitted?.length && (
            <details>
              <summary>Inputs with unsupported results ({item.omitted.length})</summary>
              <pre>{item.omitted.map((x) => JSON.stringify(x)).join('\n')}</pre>
            </details>
          )}
          {!!item.sharedCases?.length && (
            <p>At least one observation is shared with {item.sharedCases.join(', ')}.</p>
          )}
          {item.fixture?.steps &&
            item.examples.map((x, i) => {
              const step = testStep(item, x)
              return step ? (
                <p key={i}>
                  Case {step.step} · {step.path} · line {step.line}
                  <br />
                  <code>
                    {step.expression} → {display(x.value, item.unit)}
                  </code>
                </p>
              ) : null
            })}
          {item.fixture && (
            <details>
              <summary>Test scenario</summary>
              <pre>{JSON.stringify(item.fixture, null, 2)}</pre>
            </details>
          )}
          {fact?.proof && (
            <>
              <p>
                {scope(item, fact.field)} · {fact.proof.scope} Verified by {fact.proof.solver} with two
                replayed solver queries. This proof assumes the TypeScript translation matches the
                original function.
              </p>
              <code>{fact.proof.model}</code>
            </>
          )}
        </>
      )}
    </details>
  )
}
