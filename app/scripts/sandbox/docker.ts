import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'

export function dockerArguments(image: string) {
  if (!/^sha256:[a-f0-9]{64}$/.test(image))
    throw Error('Choose a preinstalled trusted image by SHA-256 ID.')
  // INVARIANT: no host volume, network, shell, inherited secret or Docker
  // socket can be supplied to the guest. Limit both OS and JS resources.
  return [
    'run',
    '--rm',
    '--pull=never',
    '--network=none',
    '--read-only',
    '--user=1000:1000',
    '--cap-drop=ALL',
    '--security-opt=no-new-privileges',
    '--pids-limit=48',
    '--memory=256m',
    '--cpus=1',
    '-i',
    '--entrypoint=/usr/bin/env',
    image,
    '-i',
    'PATH=/usr/local/bin:/usr/bin:/bin',
    '/usr/bin/timeout',
    '-k',
    '1',
    '16',
    '/usr/local/bin/node',
    '--permission',
    '--no-addons',
    '--max-old-space-size=96',
    '--input-type=module',
    '-e',
    readFileSync(new URL('guest.mjs', import.meta.url), 'utf8'),
  ]
}

export function executeBatch(image: string, payload: unknown) {
  const input = JSON.stringify(payload)
  if (Buffer.byteLength(input) > 9000000) throw Error('Batch exceeds 9 MB.')
  const name = 'parallax-case-' + randomUUID()
  const args = dockerArguments(image)
  args.splice(1, 0, '--name', name)
  const result = spawnSync('docker', args, {
    input,
    encoding: 'utf8',
    timeout: 22000,
    maxBuffer: 1000000,
    killSignal: 'SIGKILL',
  })
  if (result.status !== 0) {
    // Scope cleanup to this invocation. A missing or timed-out batch never
    // supplies partial evidence, even when the client received some stdout.
    spawnSync('docker', ['rm', '-f', name], { timeout: 5000, stdio: 'ignore' })
    throw Error('Isolated case worker did not complete.')
  }
  return JSON.parse(result.stdout)
}
