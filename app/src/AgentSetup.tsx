import { useState } from 'react'
import { Check, Copy, Terminal } from 'lucide-react'
import { Dialog } from './Dialog.tsx'

// Keep user-supplied paths, repository names and rule text out of shell commands.
const base = '--repo "$REPO" --rules "$RULES" --base "$BASE"'
const commands = [
  'node scripts/check.ts ' + base + ' --json',
  'node scripts/codex-stop.ts ' + base + ' --print-config',
]
export function AgentSetup({ sample }: { sample: boolean }) {
  const [open, toggle] = useState(false)
  const [hook, select] = useState(false)
  const [saved, copy] = useState(false)
  const [error, fail] = useState(false)
  const command = commands[Number(hook)]
  function reset() {
    copy(false)
    fail(false)
  }
  return (
    <>
      <button
        className="link setupLink"
        onClick={() => {
          reset()
          toggle(true)
        }}
      >
        <Terminal />
        Use with coding agents
      </button>
      {open && (
        <Dialog title="Check an agent’s work" close={() => toggle(false)}>
          <p>
            Run your saved rules against local edits before the agent finishes. No code leaves the
            machine during the check.
          </p>
          {sample && (
            <p className="notice">
              This sample uses a fictional checkout. Choose your own repository and save a rule there
              before setting up a real project.
            </p>
          )}
          <div className="filters">
            <button
              aria-pressed={!hook}
              onClick={() => {
                reset()
                select(false)
              }}
            >
              Any agent
            </button>
            <button
              aria-pressed={hook}
              onClick={() => {
                reset()
                select(true)
              }}
            >
              Codex hook
            </button>
          </div>
          <ol className="agentSteps">
            <li>
              Use Export agent rules. Keep that file and your trusted Parallax installation outside the
              repository being edited.
            </li>
            <li>
              In the Parallax <code>app</code> folder, set <code>REPO</code> and <code>RULES</code> to
              the absolute repository and export paths. Set <code>BASE</code> to the full commit ID you
              trust.
            </li>
            <li>
              {hook
                ? 'Generate a local Stop hook on macOS or Linux. Review the output, add it to your Codex hooks.json and approve it in Codex.'
                : 'Have your agent run this command and report any broken rule or missing evidence. Require a fresh check after fixes.'}
            </li>
          </ol>
          <pre className="agentCommand">{command}</pre>
          <button
            className="link"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(command)
                copy(true)
                fail(false)
              } catch {
                fail(true)
              }
            }}
          >
            {saved ? <Check /> : <Copy />}
            {saved ? 'Copied' : 'Copy command'}
          </button>
          {error && <p>Select and copy the command above.</p>}
          <p className="hint">
            {hook ? 'The hook can request one more pass. Unresolved issues still need a human. ' : ''}
            Refresh your export after decisions. Only active repository rules are included.
          </p>
        </Dialog>
      )}
    </>
  )
}
