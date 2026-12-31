// Only a pre-paired, dedicated Codex session can receive a request. The
// service cannot open new sessions or select another payment method.
import { execFile } from 'node:child_process'
import { randomUUID } from 'node:crypto'

type Call = (op: string, input: object) => Promise<any>
const call: Call = (op, input) =>
  new Promise((resolve, reject) => {
    const proc = execFile(
      'blob',
      ['platform', op, '--json', '@-'],
      { timeout: 205000, maxBuffer: 2_000_000 },
      (error, out) => {
        if (error) return reject(Error('The local Codex connection is unavailable.'))
        try {
          resolve(JSON.parse(out))
        } catch {
          reject(Error('Invalid response from the local planner.'))
        }
      },
    )
    proc.stdin?.on('error', () => {})
    proc.stdin?.end(JSON.stringify(input))
  })
const model = 'codex:gpt-6.3-astra'
export async function checkAccount(api: Call = call) {
  const data = await api('listModelAccounts', {})
  const payer = data.providers?.find((p: any) => p.provider === 'openai')?.paying
  if (
    payer?.kind !== 'chatgpt' ||
    !data.chatgpt?.find((c: any) => c.id === payer.id && c.status === 'connected')
  )
    throw Error('A connected ChatGPT plan must be the active payer.')
  const read = await api('readPlanUsage', { kind: 'chatgpt', id: payer.id })
  const windows = read.chatgpt?.find((x: any) => x.id === payer.id)?.usage?.windows
  const weekly = windows?.find((w: any) => w.windowMinutes === 10080)
  if (
    !weekly ||
    !Number.isFinite(weekly.usedPercent) ||
    weekly.usedPercent >= 95 ||
    windows.some((w: any) => w.usedPercent >= 100)
  )
    throw Error('Planning paused at the account limit or usage could not be verified.')
}
export interface Planner {
  propose: (prompt: string) => Promise<string>
}
export function personalCodex(processId: string, api: Call = call): Planner {
  const match = /^session:([a-zA-Z0-9_-]+):([a-zA-Z0-9_-]+)$/.exec(processId)
  if (!match) throw Error('Invalid personal planner configuration.')
  const [, computerId, sessionId] = match
  let busy = false
  return {
    async propose(message) {
      if (busy) throw Error('The personal planner is busy. Please try again shortly.')
      busy = true
      try {
        await checkAccount(api)
        const info = await api('getProcess', { processId })
        if (
          info.session?.state !== 'idle' ||
          info.session.model !== model ||
          info.session.access?.things?.length !== 0 ||
          info.session.access?.auto?.length
        )
          throw Error('The dedicated Codex planner is unavailable or has unexpected access.')
        const sent = await api('sendMessage', {
          sessionId,
          computerId,
          id: randomUUID(),
          message,
          report: false,
          selection: { model, thinking: 'max' },
        })
        const turn = sent.delivery?.turnId
        if (!turn) throw Error('The planner could not start a new turn.')
        const wake = await api('getProcess', { processId, waitMs: 180000 })
        if (wake.session?.model && wake.session.model !== model) throw Error('Planner model changed.')
        // The turn-end event can arrive before idle metadata is published.
        // Verify the matching transcript and final access on the same turn.
        // Do not resend a prompt or bill the account twice.
        const r = await api('readSession', { sessionId, computerId, limit: 12 })
        const end = await api('getProcess', { processId, waitMs: 10000 })
        if (
          end.session?.state !== 'idle' ||
          end.session.model !== model ||
          end.session.access?.things?.length !== 0 ||
          end.session.access?.auto?.length
        )
          throw Error('Could not confirm a completed turn on your dedicated planner.')
        const items = r.items.filter((x: any) => x.turnId === turn)
        const last = items.at(-1)
        // Never accept the previous answer, a partial response, or work that
        // used a tool. The proposal must originate in this exact model turn.
        if (
          !items.some((x: any) => x.kind === 'user') ||
          items.some((x: any) => x.kind === 'tool') ||
          last?.kind !== 'assistant' ||
          last.cut ||
          !last.text
        )
          throw Error('No complete tool-free answer for this request.')
        return last.text
      } finally {
        busy = false
      }
    },
  }
}
