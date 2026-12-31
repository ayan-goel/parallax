import test from 'node:test'
import assert from 'node:assert/strict'
import { personalCodex } from '../server/agent/codex.ts'

const session = 'session:test:dedicated'
const plan = 'codex:gpt-6.3-astra'
function fixture(
  mods: {
    used?: number
    pay?: string
    foreign?: boolean
    tool?: boolean
    finishing?: boolean
    other?: boolean
    access?: boolean
  } = {},
) {
  const ops: string[] = []
  const api = async (op: string, b: any) => {
    ops.push(op)
    if (op === 'listModelAccounts')
      return {
        providers: [{ provider: 'openai', paying: { kind: mods.pay ?? 'chatgpt', id: 'personal' } }],
        chatgpt: [{ id: 'personal', status: 'connected' }],
      }
    if (op === 'readPlanUsage')
      return {
        chatgpt: [
          {
            id: 'personal',
            usage: { windows: [{ windowMinutes: 10080, usedPercent: mods.used ?? 68 }] },
          },
        ],
      }
    if (op === 'getProcess')
      return {
        session: {
          model: mods.other && ops.includes('sendMessage') ? 'other' : plan,
          state: mods.finishing && b.waitMs === 180000 ? 'working' : 'idle',
          access: { things: mods.access ? [{}] : [] },
        },
      }
    if (op === 'sendMessage') {
      assert.equal(b.selection.thinking, 'max')
      return { delivery: { turnId: 'expected' } }
    }
    if (op === 'readSession')
      return {
        items: [
          { kind: 'user', turnId: 'expected' },
          ...(mods.tool ? [{ kind: 'tool', turnId: 'expected' }] : []),
          { kind: 'assistant', turnId: mods.foreign ? 'old' : 'expected', text: '{"status":"skip"}' },
        ],
      }
    throw Error(op)
  }
  return { ops, provider: personalCodex(session, api) }
}
test('the plan floor and the active personal account are mandatory before sending source', async () => {
  for (const opt of [
    { used: 95 },
    { used: 100 },
    { pay: 'instance' },
    { pay: 'key' },
    { access: true },
  ]) {
    const f = fixture(opt)
    await assert.rejects(() => f.provider.propose('test'))
    assert.ok(!f.ops.includes('sendMessage'))
  }
})
test('a finishing turn can be attested once without another model request', async () => {
  const f = fixture({ finishing: true })
  assert.equal(await f.provider.propose('test'), '{"status":"skip"}')
  assert.equal(f.ops.filter((o) => o === 'sendMessage').length, 1)
})
test('a stale reply, a tool call or a model change cannot supply a plan', async () => {
  for (const f of [{ other: true }, { foreign: true }, { tool: true }])
    await assert.rejects(() => fixture(f).provider.propose('test'))
})
