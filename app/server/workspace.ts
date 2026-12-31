import { tourRoutes } from './tour.ts'
import { agentRoutes, paired, type Assistant } from './agent/routes.ts'
import { previewPoint } from './preview-point.ts'
import type { Catalog } from '../engine/catalog.ts'
import {
  current as catalog,
  demoMap,
  mapRepository,
  createRule,
  approveRule,
  saveMap,
} from './catalog.ts'
import { publicReview } from './public.ts'
import { createHash } from 'node:crypto'
import express from 'express'
import { randomBytes, randomUUID } from 'node:crypto'
import { Gateway, verified, type Installation } from './github.ts'
import { Store } from './store.ts'
import { ingest, demo, refresh } from './reviews.ts'
import {
  closeReview,
  decide,
  retire,
  record,
  revokePending,
  type Review,
  type Space,
} from '../engine/review.ts'
import { equal } from '../engine/types.ts'
import { check } from './run.ts'

const opaque = () => randomBytes(32).toString('hex')
type Session = { id: string; login?: string; userId?: number }
type Job = Installation & { number: number }
function installs(db: Store): Installation[] {
  return db.db.prepare('SELECT * FROM installs').all() as unknown as Installation[]
}
function project(db: Store, id: string) {
  const i = installs(db).find((item) => item.id === id)
  if (!i) throw Error('This repository has no active installation.')
  return i
}
function session(req: express.Request, res: express.Response, db: Store): Session {
  const id = req.headers.cookie?.match(/(?:^|;\s*)pax=([a-f0-9]{64})(?:;|$)/)?.[1]
  const value = id ? db.get('session:' + id) : undefined
  if (value) return value as Session
  const next = { id: opaque() }
  createSession(res, db, next)
  return next
}
function createSession(res: express.Response, db: Store, s: Session) {
  db.put('session:' + s.id, s, 12 * 3600000)
  res.cookie('pax', s.id, {
    httpOnly: true,
    sameSite: 'lax',
    secure: !!process.env.PUBLIC_ORIGIN,
    maxAge: 12 * 3600000,
    path: '/',
  })
}

// The included demo has a separate namespace per browser. A real installation
// always requires fresh repository permission, even to read a saved review.
async function authorize(req: express.Request, res: express.Response, db: Store, gh?: Gateway) {
  const s = session(req, res, db)
  const id = String(req.params.id)
  if (/^public-[a-f0-9]{16}$/.test(id)) {
    const name = db.get('recent:' + s.id)?.[id]
    if (!name) throw Error('This public preview belongs to a different session.')
    return { key: s.id + ':' + id, space: db.load(s.id + ':' + id, name), actor: 'You' }
  }
  if (id === 'demo')
    return { key: 'demo:' + s.id, space: db.load('demo:' + s.id, 'northstar / checkout'), actor: 'You' }
  if (!gh || !s.login || !s.userId) throw Error('Sign in with GitHub to review this repository.')
  const i = project(db, id)
  const token = await gh.access(i, s.login, s.userId)
  return { key: id, space: db.load(id, i.repo), actor: s.login, i, token }
}

async function updateAll(space: Space) {
  for (const pr of space.reviews) if (pr.state === 'open') await refresh(space, pr)
}
export async function syncPull(db: Store, gh: Gateway, job: Job) {
  const i = project(db, job.id)
  if (i.installation !== job.installation || i.repo !== job.repo) return
  const token = await gh.token(i)
  if (job.number === 0) {
    await mapRepository(db, i.id, gh, i, token)
    return
  }
  const meta = await gh.info(i, token, job.number)
  const space = db.load(i.id, i.repo)
  const old = space.reviews.find((p) => p.number === job.number)
  if (meta.state === 'closed') {
    if (!old || old.state !== 'open') return
    let confirmed = !!(meta.merged && meta.head.sha === old.head && meta.merge_commit_sha)
    // Never inherit a decision after an unreviewed merge rewrite. Verify the
    // resulting source bytes and replay every proposed rule at that merge.
    if (confirmed) {
      if (!old.sources || !Object.keys(old.sources).length) confirmed = false
      for (const [path, digest] of Object.entries(old.sources ?? {})) {
        try {
          const merged = await gh.source(i, token, meta.merge_commit_sha, path)
          if (createHash('sha256').update(merged).digest('hex') !== digest) confirmed = false
        } catch {
          confirmed = false
        }
      }
      for (const f of old.files) {
        const rules = space.rules.filter(
          (r) =>
            r.path === f.path &&
            r.operation === f.result.name &&
            (r.active || (r.pending && r.pr === old.number)),
        )
        if ((await check(f.after, rules, f.runner)).some((v) => v.gap || v.failed)) confirmed = false
      }
    }
    if (meta.merged && !confirmed) {
      revokePending(space, old, 'Parallax')
      old.gaps.push('Merge bytes or rules differ. New rules were not activated.')
    }
    closeReview(space, old, !!meta.merged, 'GitHub')
    await updateAll(space)
    db.save(i.id, space)
    for (const p of space.reviews) if (p.state === 'open') await gh.publish(i, token, p, space)
    return
  }
  const pull = await gh.pull(i, token, job.number, meta, space.rules)
  const pr = await ingest(space, pull)
  db.save(i.id, space)
  await gh.publish(i, token, pr, space)
}

export function webhook(db: Store, gh: Gateway) {
  const router = express.Router()
  router.post('/webhook', express.raw({ type: 'application/json', limit: '2mb' }), (req, res) => {
    if (
      !Buffer.isBuffer(req.body) ||
      !verified(req.body, req.get('x-hub-signature-256') || '', gh.config.webhook)
    ) {
      res.sendStatus(401)
      return
    }
    const kind = req.get('x-github-event')
    const delivery = req.get('x-github-delivery')
    if (!delivery) {
      res.sendStatus(400)
      return
    }
    const body = JSON.parse(req.body.toString('utf8'))
    const installation = body.installation?.id
    if (
      !installation ||
      !['installation', 'installation_repositories', 'pull_request', 'push'].includes(kind ?? '')
    ) {
      res.sendStatus(204)
      return
    }
    const remove = db.db.prepare('DELETE FROM installs WHERE id=? AND installation=?')
    if (kind === 'installation' && ['deleted', 'suspend'].includes(body.action))
      db.db.prepare('DELETE FROM installs WHERE installation=?').run(installation)
    else {
      for (const r of body.repositories_removed ?? []) remove.run(String(r.id), installation)
      const list =
        kind === 'pull_request' || kind === 'push'
          ? [body.repository]
          : (body.repositories_added ?? body.repositories ?? [])
      for (const repo of list) {
        if (!repo?.id || !/^[-.\w]+\/[-.\w]+$/.test(repo.full_name)) continue
        const data = { id: String(repo.id), repo: repo.full_name, installation }
        db.db
          .prepare('INSERT OR REPLACE INTO installs VALUES(?,?,?)')
          .run(data.id, installation, data.repo)
        if (
          kind !== 'pull_request' &&
          (kind !== 'push' || body.ref === 'refs/heads/' + repo.default_branch)
        ) {
          db.db
            .prepare('INSERT OR IGNORE INTO jobs(id,body,ready) VALUES(?,?,?)')
            .run(delivery + ':' + data.id, JSON.stringify({ ...data, number: 0 }), Date.now())
        }
        if (
          kind === 'pull_request' &&
          ['opened', 'reopened', 'synchronize', 'ready_for_review', 'closed', 'edited'].includes(
            body.action,
          )
        ) {
          db.db
            .prepare('INSERT OR IGNORE INTO jobs(id,body,ready) VALUES(?,?,?)')
            .run(delivery, JSON.stringify({ ...data, number: body.number }), Date.now())
        }
      }
    }
    res.sendStatus(202)
  })
  return router
}

export function startJobs(db: Store, gh: Gateway) {
  let active = false
  const timer = setInterval(async () => {
    if (active) return
    const task = db.db
      .prepare(
        'SELECT id,body,attempts FROM jobs WHERE body IS NOT NULL AND ready<=? ORDER BY ready LIMIT 1',
      )
      .get(Date.now())
    if (!task) return
    active = true
    try {
      await syncPull(db, gh, JSON.parse(String(task.body)))
      db.db.prepare('UPDATE jobs SET body=NULL WHERE id=?').run(task.id)
    } catch {
      const n = Number(task.attempts) + 1
      db.db
        .prepare('UPDATE jobs SET attempts=?,ready=? WHERE id=?')
        .run(n, Date.now() + Math.min(3600000, 5000 * 2 ** n), task.id)
      console.warn('A GitHub delivery needs another attempt.', task.id)
    } finally {
      active = false
    }
  }, 1500)
  timer.unref()
  return timer
}
export function workspace(db: Store, gh?: Gateway, assistant?: Assistant) {
  const router = express.Router()
  tourRoutes(router, db, (req, res) => session(req, res, db).id)
  if (assistant) agentRoutes(router, db, assistant, (req, res) => session(req, res, db).id)
  if (gh) {
    router.get('/auth/login', (req, res) => {
      const s = session(req, res, db),
        state = opaque()
      db.put('login:' + state, s.id, 600000)
      const params = new URLSearchParams({
        client_id: gh.config.client,
        state,
        redirect_uri: gh.config.origin + '/api/auth/callback',
      })
      res.redirect('https://github.com/login/oauth/authorize?' + params)
    })
    router.get('/auth/callback', async (req, res) => {
      const s = session(req, res, db)
      if (
        db.get('login:' + String(req.query.state), true) !== s.id ||
        typeof req.query.code !== 'string'
      ) {
        res.sendStatus(400)
        return
      }
      const identity = await gh.login(req.query.code)
      db.get('session:' + s.id, true)
      createSession(res, db, { ...identity, id: opaque() })
      res.redirect(gh.config.origin + '/#reviews')
    })
  }
  router.post('/public', async (req, res) => {
    const s = session(req, res, db)
    res.json(await publicReview(db, s.id, req.body.url))
  })
  router.get('/account', async (req, res) => {
    const s = session(req, res, db)
    const repos = Object.entries(db.get('recent:' + s.id) ?? {}).map(([id, name]) => ({
      id,
      name: String(name),
    }))
    if (gh && s.login && s.userId)
      for (const i of installs(db)) {
        try {
          await gh.access(i, s.login, s.userId)
          repos.push({ id: i.id, name: i.repo })
        } catch {
          continue
        }
      }
    res.json({
      personalPlanner: !!assistant && paired(db, s.id),
      login: s.login ?? null,
      configured: !!gh,
      install: gh ? 'https://github.com/apps/' + gh.config.slug + '/installations/new' : null,
      repos,
    })
  })
  router.post('/logout', (req, res) => {
    db.get('session:' + session(req, res, db).id, true)
    res.clearCookie('pax')
    res.json({ ok: true })
  })
  router.post('/connect', async (req, res) => {
    const input = String(req.body.url)
      .trim()
      .replace(/^https:\/\/github\.com\//, '')
      .replace(/\/$/, '')
    if (!/^[a-zA-Z0-9_-]+\/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*$/.test(input))
      throw Error('Enter a public GitHub URL or owner/repository.')
    const s = session(req, res, db),
      id = 'public-' + createHash('sha256').update(input.toLowerCase()).digest('hex').slice(0, 16)
    const gateway = new Gateway({} as import('./github.ts').AppConfig)
    await mapRepository(db, s.id + ':' + id, gateway, { repo: input, id, installation: 0 }, '')
    const recent = db.get('recent:' + s.id) ?? {}
    recent[id] = input
    db.put('recent:' + s.id, recent, 12 * 3600000)
    res.json({ id })
  })
  router.post('/map/:id/try', async (req, res) => {
    const { key, space, i, token } = await authorize(req, res, db, gh)
    const current = catalog(db, key)
    if (key.startsWith('demo:') || !current) throw Error('Choose an inspected repository first.')
    const point = await previewPoint(
      current,
      req.body,
      i ?? { repo: space.name, id: key, installation: 0 },
      token ?? '',
      gh ?? new Gateway({} as import('./github.ts').AppConfig),
    )
    if (catalog(db, key)?.updated !== current.updated)
      throw Error('The map changed. Try again on the new revision.')
    res.json(point)
  })
  router.post('/map/:id', async (req, res) => {
    const { space, key, token, i } = await authorize(req, res, db, gh)
    if (key.startsWith('demo:')) {
      res.json(await demoMap(db, key, space, !!req.body.refresh))
      return
    }
    const existing = catalog(db, key)
    if (existing && !req.body.refresh && !req.body.path && req.body.batch === undefined) {
      res.json(existing)
      return
    }
    const client = i && gh ? gh : new Gateway({} as import('./github.ts').AppConfig)
    const info = i ?? { repo: space.name, id: key, installation: 0 }
    res.json(
      await mapRepository(db, key, client, info, token ?? '', req.body.path, undefined, req.body.batch),
    )
  })
  router.get('/projects/:id', async (req, res) => {
    const { space } = await authorize(req, res, db, gh)
    res.json(space)
  })
  router.post('/projects/:id', async (req, res) => {
    const { space, actor, key, i, token } = await authorize(req, res, db, gh)
    const { action, version, ...body } = req.body
    let extra: Catalog | undefined
    if (version !== space.version) throw Error('Review changed. Refresh before deciding.')
    if (action === 'demo' && key.startsWith('demo:')) await demo(space, body.operation)
    else if (action === 'create' || action === 'approve') {
      const snapshot = catalog(db, key)
      if (!snapshot) throw Error('Refresh the map before making a decision.')
      // A preview from another session or a modified browser response
      // cannot authorize a point. Recompute before accepting the decision.
      const point =
        action === 'create' && body.trial !== undefined
          ? await previewPoint(
              snapshot,
              {
                index: body.index,
                sha: body.sha,
                mapVersion: body.mapVersion,
                input: body.trial?.input,
              },
              i ?? { repo: space.name, id: key, installation: 0 },
              token ?? '',
              gh ?? new Gateway({} as import('./github.ts').AppConfig),
            )
          : undefined
      if (point && !equal(point.value, body.trial?.value))
        throw Error('This result changed. Check it again before saving.')
      if (i && token && gh) {
        const latest = await gh.api(
          token,
          '/repos/' + i.repo + '/commits/' + encodeURIComponent(snapshot.branch),
        )
        if (latest.sha !== snapshot.sha)
          throw Error('The branch changed. Refresh and review the new map.')
      }
      if (action === 'create' && body.mapVersion !== snapshot.updated)
        throw Error('Refresh the current map before saving.')
      if (action === 'create') {
        createRule(space, snapshot, body, actor, !i, point)
        if (point) extra = snapshot
      } else approveRule(space, snapshot, body, actor)
    } else if (action === 'decide') {
      const prior = space.reviews.find((p) => p.number === body.number)
      if (i && token && gh && prior) {
        const current = await gh.info(i, token, prior.number)
        if (
          current.state !== 'open' ||
          current.head.sha !== prior.head ||
          current.base.sha !== prior.base ||
          current.user.login.toLowerCase() === actor.toLowerCase()
        )
          throw Error('Independent review on the current commit is required.')
      }
      const decided = decide(space, body, actor, randomUUID())
      if (key.includes(':public-')) {
        const rule = space.rules[0]
        rule.active = true
        rule.pending = false
        record(space, decided, actor, 'Saved locally', rule.reason, rule.id)
      }
    } else if (action === 'retire') retire(space, body.id, actor, body.reason)
    else if (action === 'sync' && i && gh && Number.isSafeInteger(body.number) && body.number > 0) {
      await syncPull(db, gh, { ...i, number: body.number })
      res.json(db.load(i.id, i.repo))
      return
    } else throw Error('Unsupported action.')
    await updateAll(space)
    if (
      extra &&
      (catalog(db, key)?.updated !== extra.updated || JSON.stringify(extra).length > 12000000)
    )
      throw Error('The map changed or reached its size limit. Refresh before saving.')
    db.save(key, space)
    if (extra) saveMap(db, key, extra)
    if (i && token && gh)
      for (const pr of space.reviews)
        if (pr.state === 'open') {
          try {
            await gh.publish(i, token, pr, space)
          } catch {
            db.db
              .prepare('INSERT INTO jobs(id,body,ready) VALUES(?,?,?)')
              .run(randomUUID(), JSON.stringify({ ...i, number: pr.number }), Date.now())
          }
        }
    res.json(space)
  })
  return router
}
