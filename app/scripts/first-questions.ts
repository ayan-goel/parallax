// Re-run the typed question path. No GitHub write access, checkout, package
// installation or user account is needed. Keep retrieval failures in counts.
import { readFileSync } from 'node:fs'
import { answerQuestion } from '../engine/briefs.ts'
import { buildQuestion, runAsAsked } from '../engine/questions.ts'
import { publicArchive } from '../server/archive.ts'
import { Store } from '../server/store.ts'
import { mapRepository } from '../server/catalog.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import { previewPoint } from '../server/preview-point.ts'

type Case = { round: number; repo: string; sha: string; question: string }
const cohorts: Case[] = JSON.parse(
  readFileSync(new URL('../../benchmarks/rulebook/questions/revisions.json', import.meta.url), 'utf8'),
)
const selection = process.argv[2]
const cases = cohorts.filter(
  (c) => selection === '--all' || selection === c.repo || selection === String(c.round),
)
if (!cases.length) throw Error('Select round 1–4, one listed owner/repo or --all.')
const results = []
for (const test of cases) {
  const { repo, sha, question } = test
  const db = new Store(':memory:')
  const project = { repo, id: repo, installation: 0 }
  try {
    if (!/^[\w.-]+\/[\w.-]+$/.test(repo) || !/^([0-9a-f]{40})$/.test(sha))
      throw Error('Invalid pinned selection.')
    // A large archive can require tree reads. Force the same pinned commit
    // in that path even after a later change to the default branch.
    class Pinned extends Gateway {
      override async api(token: string, path: string, method = 'GET', data?: unknown) {
        if (token || method !== 'GET' || !path.startsWith('/repos/' + repo))
          throw Error('Expected anonymous source reads.')
        return super.api(
          '',
          path.startsWith('/repos/' + repo + '/commits/') ? '/repos/' + repo + '/commits/' + sha : path,
          method,
          data,
        )
      }
    }
    const gateway = new Pinned({} as AppConfig)
    const map = await mapRepository(db, repo, gateway, project, '', undefined, async () =>
      publicArchive(repo, sha),
    )
    if (map.sha !== sha) throw Error('Source revision mismatch.')
    const direct = answerQuestion(map, question)
    const plans = direct.tier === 'Not checked' ? buildQuestion(map, question) : []
    const point = plans.length
      ? await runAsAsked(map, question, (item, input) =>
          previewPoint(
            map,
            { sha, mapVersion: map.updated, index: map.items.indexOf(item), input },
            project,
            '',
            gateway,
          ),
        )
      : undefined
    const item = point?.choice.item ?? direct.item
    const outcome =
      point || direct.tier !== 'Not checked' ? 'answered' : plans.length ? 'clarify' : 'unanswered'
    results.push({
      repo,
      sha,
      outcome,
      inspected: map.scanned,
      source: item?.path,
      operation: item?.name,
      assumptions: item?.assumptions,
      field: point?.choice.field,
      rows: point?.rows,
      asked: plans.map((p) => p.ask),
      gaps: map.gaps,
    })
  } catch (err) {
    results.push({ repo, sha, outcome: 'unavailable', reason: (err as Error).message })
  } finally {
    db.db.close()
  }
}
console.log(JSON.stringify(results, null, 2))
