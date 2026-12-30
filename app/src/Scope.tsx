import { useState } from 'react'
import type { Options, Domain } from '../engine/types.ts'
import { Dialog } from './Dialog'
export function Scope({
  options,
  close,
  save,
}: {
  options: Options
  close: () => void
  save: (o: Options) => void
}) {
  const [unit, setUnit] = useState(options.unit ?? 'plain')
  const [domains, set] = useState(options.domains ?? {})
  const [error, show] = useState('')
  function update(name: string, d: Domain) {
    set({ ...domains, [name]: d })
  }
  return (
    <Dialog title="Inputs & coverage" close={close}>
      <p>
        Choose the exact inputs to compare. Up to 12,000 combinations run in full. Larger spaces are
        sampled.
      </p>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          try {
            const data = new FormData(e.currentTarget)
            const values = Object.fromEntries(
              Object.entries(domains).map(([name, d]) => {
                if ('values' in d) return [name, { values: JSON.parse(String(data.get(name))) }]
                const min = Number(data.get(name + '-min')),
                  max = Number(data.get(name + '-max'))
                if (min > max) throw Error('Minimum must be at most the maximum.')
                return [name, { min, max }]
              }),
            )
            save({ domains: values, unit })
          } catch (e) {
            show((e as Error).message)
          }
        }}
      >
        {Object.entries(domains).map(([name, d]) => (
          <fieldset key={name}>
            <legend>{name}</legend>
            {'values' in d ? (
              <label>
                Values · JSON list
                <input name={name} required defaultValue={JSON.stringify(d.values)} />
              </label>
            ) : (
              <>
                <div className="fields">
                  <label>
                    Minimum
                    <input type="number" name={name + '-min'} defaultValue={d.min} required />
                  </label>
                  <label>
                    Maximum
                    <input type="number" name={name + '-max'} defaultValue={d.max} required />
                  </label>
                </div>
                <button
                  className="link"
                  type="button"
                  onClick={() => update(name, { values: [...new Set([d.min, d.max])] })}
                >
                  Use a list instead
                </button>
              </>
            )}
          </fieldset>
        ))}
        <label>
          Number format
          <select value={unit} onChange={(e) => setUnit(e.target.value)}>
            <option value="plain">Numbers</option>
            <option value="usd">US dollars</option>
            <option value="cents">Cents</option>
          </select>
        </label>
        {error && <p className="error">{error}</p>}
        <footer>
          <button type="button" className="secondary" onClick={() => save({ unit })}>
            Infer inputs again
          </button>
          <button className="primary" type="submit">
            Apply & compare
          </button>
        </footer>
      </form>
    </Dialog>
  )
}
