import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { lockedFiles } from '../scripts/sandbox/locked.ts'
import { dockerArguments } from '../scripts/sandbox/docker.ts'

test('native verification never chooses a host image, network or writable mount from test data', () => {
  const digest = 'sha256:' + 'a'.repeat(64)
  const args = dockerArguments(digest)
  assert.ok(args.includes('--network=none'))
  assert.ok(args.includes('--read-only'))
  assert.ok(args.includes('--pull=never'))
  assert.ok(args.includes('--cap-drop=ALL'))
  assert.ok(!args.some((x) => x.startsWith('--volume') || x.startsWith('--mount')))
  assert.throws(() => dockerArguments('node:latest'))
  assert.throws(() => dockerArguments('sha256:5 --network=host'))
})
test('bind the external package manifest to the exact reviewed lock before fetching anything', async () => {
  let requests = 0
  const manifest = {
    lock: 'pnpm-lock.yaml',
    sha256: '0'.repeat(64),
    packages: { library: { version: '1.0.0', integrity: 'sha512-AA==', entry: 'index.js' } },
  }
  const allow = async () => {
    requests++
    return new Response('arbitrary bytes')
  }
  await assert.rejects(() => lockedFiles(manifest, 'lock', allow), /lock/i)
  manifest.sha256 = createHash('sha256').update('lock').digest('hex')
  await assert.rejects(() => lockedFiles(manifest, 'lock', allow), /integrity/i)
  assert.equal(requests, 0)
})
