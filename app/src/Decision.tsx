import { useState } from 'react'
import { Check, Bug } from 'lucide-react'
import type { Decision as Choice } from '../engine/rules.ts'
import { selection } from '../engine/rules.ts'
import type { Result } from '../engine/types.ts'
import { Delta } from './Report.tsx'
import { Dialog } from './Dialog.tsx'
export function Decision({
  result,
  index,
  single,
  save,
  close,
  local,
}: {
  result: Result
  index: number
  single?: number
  save: (choice: Choice, reason: string) => Promise<void>
  close: () => void
  local?: boolean
}) {
  const [decision, set] = useState<Choice>('Intended'),
    [reason, write] = useState(''),
    [error, fail] = useState(''),
    [pending, busy] = useState(false)
  const { rows, scope } = selection(result, index, single)
  return (
    <Dialog title="What should happen?" close={close}>
      <div className="preview">
        <b>{result.name}</b>
        <Delta row={rows[0]} unit={result.unit} />
      </div>
      <p>
        {scope} · {rows.length.toLocaleString()} exact input{rows.length === 1 ? '' : 's'}
      </p>
      {(['Intended', 'Bug'] as const).map((d) => (
        <button
          key={d}
          className={'choice ' + (decision === d ? 'chosen' : '')}
          aria-pressed={decision === d}
          onClick={() => set(d)}
        >
          {d === 'Intended' ? <Check /> : <Bug />}
          <div>
            <b>{d}</b>
            <small>
              {d === 'Intended'
                ? 'Keep the new result for each selected input.'
                : 'Require the previous result. Flag this as a regression.'}
            </small>
          </div>
        </button>
      ))}
      <label>
        Reason
        <textarea
          rows={2}
          placeholder="Why is this the right behavior?"
          value={reason}
          maxLength={320}
          onChange={(e) => write(e.target.value)}
        />
      </label>
      <p className="hint">
        {local
          ? 'Saved in this browser only.'
          : 'This decision will be recorded in the repository history.'}{' '}
        Only the listed examples become expectations. Other inputs remain open.
      </p>
      {error && <p className="error">{error}</p>}
      <footer>
        <button className="secondary" onClick={close}>
          Cancel
        </button>
        <button
          className="primary"
          disabled={!reason.trim() || pending}
          onClick={async () => {
            busy(true)
            try {
              await save(decision, reason.trim())
              close()
            } catch (e) {
              fail((e as Error).message)
            } finally {
              busy(false)
            }
          }}
        >
          {pending ? 'Saving…' : 'Save rule'}
        </button>
      </footer>
    </Dialog>
  )
}
