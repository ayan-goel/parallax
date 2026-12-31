import { title } from '../engine/catalog.ts'
import type { Atom } from '../engine/types.ts'
export function RecordFields({ value }: { value: Atom }) {
  if (typeof value !== 'object' || !('record' in value)) return null
  return (
    <>
      {' '}
      <strong className="returnedLabel">Returned fields</strong>
      <dl className="resultFields">
        {Object.entries(value.record).map(([key, v]) => (
          <div key={key}>
            <dt>{title(key)}</dt>
            <dd>{JSON.stringify(v)}</dd>
          </div>
        ))}
      </dl>
    </>
  )
}
