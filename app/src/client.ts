import { exportVersion } from '../engine/rules.ts'
import type { Space } from '../engine/review.ts'

export async function request<T>(path: string, data?: unknown): Promise<T> {
  const r = await fetch('/api/' + path, {
    headers: { 'Content-Type': 'application/json', 'X-Parallax': '1' },
    method: data === undefined ? 'GET' : 'POST',
    body: data === undefined ? undefined : JSON.stringify(data),
  })
  const v = await r.json().catch(() => ({ error: 'The service did not return a readable response.' }))
  if (!r.ok) throw Error(v.error ?? 'Request failed')
  return v
}

export function download(space: Space) {
  // Older agents assume all limits are upper bounds on standalone functions.
  // Require the newer reader if the export would change that interpretation.
  const data = {
    version: exportVersion(space.rules),
    repository: space.name,
    revision: space.version,
    rules: space.rules.filter((r) => r.active),
  }
  const link = document.createElement('a')
  link.href = URL.createObjectURL(
    new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }),
  )
  link.download = 'parallax-rules.json'
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 5000)
}
