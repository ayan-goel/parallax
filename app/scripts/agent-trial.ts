// Offline scoring only. A simulated run here does not grant an approval,
// expose the result in the web app, or write into a user's rulebook.
import { writeFileSync, readFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { mapRepository } from '../server/catalog.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import { publicArchive } from '../server/archive.ts'
import { Store } from '../server/store.ts'
import { previewPoint } from '../server/preview-point.ts'
import { buildQuestion, runAsAsked } from '../engine/questions.ts'
import { answerQuestion } from '../engine/briefs.ts'
import { propose, publicReader, runApproved } from '../server/agent/flow.ts'
import { personalCodex } from '../server/agent/codex.ts'
import { Abstained } from '../engine/agent/plan.ts'

const directory = process.argv[2]
if (!directory || process.argv[3] !== '--test-only' || !process.env.PARALLAX_CODEX_SESSION)
  throw Error('Expected a fresh output directory, --test-only and a dedicated planner.')
mkdirSync(directory, { mode: 0o700 })
const list: { repo: string; sha: string; question: string }[] = JSON.parse(
  readFileSync(new URL('../../benchmarks/rulebook/automatic/revisions.json', import.meta.url), 'utf8'),
)
const planner = personalCodex(process.env.PARALLAX_CODEX_SESSION)
const reports = []
for (const [i, pin] of list.entries()) {
  const { repo, sha, question } = pin
  const project = { repo, id: repo, installation: 0 }
  const db = new Store(':memory:')
  const row: Record<string, unknown> = { ...pin, position: i + 1 }
  const started = Date.now()
  try {
    class Pinned extends Gateway {
      override async api(token: string, path: string, method = 'GET', body?: unknown) {
        if (
          token ||
          method !== 'GET' ||
          !(path === '/repos/' + repo || path.startsWith('/repos/' + repo + '/'))
        )
          throw Error('Only selected public sources are eligible.')
        return super.api(
          '',
          path.startsWith('/repos/' + repo + '/commits/') ? '/repos/' + repo + '/commits/' + sha : path,
          method,
          body,
        )
      }
    }
    const gateway = new Pinned({} as AppConfig)
    const map = await mapRepository(db, repo, gateway, project, '', undefined, async () =>
      publicArchive(repo, sha),
    )
    if (map.sha !== sha) throw Error('Source revision mismatch.')
    row.inspected = map.scanned
    const direct = answerQuestion(map, question)
    const choices = direct.tier === 'Not checked' ? buildQuestion(map, question) : []
    const point = choices.length
      ? await runAsAsked(map, question, (item, input) =>
          previewPoint(
            map,
            { index: map.items.indexOf(item), sha, mapVersion: map.updated, input },
            project,
            '',
            gateway,
          ),
        )
      : undefined
    const baseline =
      point || direct.tier !== 'Not checked' ? 'answered' : choices.length ? 'clarify' : 'unanswered'
    row.baseline = baseline
    if (baseline !== 'unanswered') {
      row.status = 'standard'
      row.evidence = point
        ? {
            operation: point.choice.item.name,
            path: point.choice.item.path,
            field: point.choice.field,
            scope: point.choice.item.assumptions,
            rows: point.rows,
          }
        : direct.tier === 'Not checked'
          ? choices.map((c) => c.ask)
          : {
              text: direct.text,
              scope: direct.note,
              rows: direct.rows ?? direct.example,
              operation: direct.item?.name,
            }
    } else {
      const reader = await publicReader(repo, map)
      const reviewed: Record<string, string> = {}
      const read = async (p: string) => {
        const text = await reader(p)
        reviewed[p] = text
        return text
      }
      try {
        const proposal = await propose(map, question, read, {
          async propose(prompt) {
            row.promptSHA256 = createHash('sha256').update(prompt).digest('hex')
            row.requestLength = prompt.length
            const raw = await planner.propose(prompt)
            row.proposalSHA256 = createHash('sha256').update(raw).digest('hex')
            return raw
          },
        })
        row.proposal = proposal
        row.status = 'replay rejected'
        const outcome = await runApproved(proposal.plan, proposal.hash, read)
        row.evidence = outcome
        row.status = 'shadow tested'
      } catch (error) {
        row.status = error instanceof Abstained ? 'abstained' : (row.status ?? 'no valid plan')
        row.reason = (error as Error).message.slice(0, 230)
      } finally {
        writeFileSync(join(directory, i + 1 + '.source.json'), JSON.stringify(reviewed), { mode: 0o600 })
      }
    }
  } catch (e) {
    row.status = 'unavailable'
    row.reason = (e as Error).message.slice(0, 230)
  } finally {
    db.db.close()
  }
  row.elapsedMs = Date.now() - started
  reports.push(row)
  writeFileSync(join(directory, 'report.json'), JSON.stringify(reports, null, 2) + '\n', { mode: 0o600 })
}
console.log(JSON.stringify(reports.map((r) => [r.position, r.baseline, r.status, r.reason])))
