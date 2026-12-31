import { ArrowRight, LoaderCircle, FileSearch } from 'lucide-react'
import type { Catalog } from '../engine/catalog.ts'

export function MoreExamples({ map, busy, run }: { map: Catalog; busy: boolean; run: () => void }) {
  const suggestions = map.suggested ?? []
  const added = map.items.filter((i) => map.extra?.includes(i.path))
  const observed = added.filter((item) => item.count > 0)
  if (!suggestions.length && !added.length) return null
  return (
    <section className="moreExamples">
      {added.length > 0 && (
        <p role="status">
          Last batch · {observed.length} {observed.length === 1 ? 'operation has' : 'operations have'}{' '}
          examples across {map.extra!.length} additional {map.extra!.length === 1 ? 'file' : 'files'}.{' '}
          {added.length - observed.length} entries remain unchecked.
        </p>
      )}
      {!!suggestions.length && (
        <div className="linksRow">
          <FileSearch aria-hidden />
          <div>
            <b>Follow the repository’s tests</b>
            <details>
              <summary>
                See {suggestions.length} suggested {suggestions.length === 1 ? 'file' : 'files'}
              </summary>
              <p>
                Imports and similar filenames suggest where to look. Each result needs an independent
                check.
              </p>
              {suggestions.map((s) => (
                <div key={s.path}>
                  <code>{s.path}</code>
                  <small>
                    {s.by === 'name'
                      ? 'Similar name'
                      : s.by === 'import'
                        ? 'Imported by'
                        : 'Re-export linked to'}{' '}
                    · {s.tests[0]}
                  </small>
                </div>
              ))}
            </details>
          </div>
          <button className="secondary" onClick={run} disabled={busy}>
            {busy ? <LoaderCircle className="spin" /> : <ArrowRight />}
            {busy ? 'Checking…' : 'Check more files'}
          </button>
        </div>
      )}
    </section>
  )
}
