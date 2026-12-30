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
