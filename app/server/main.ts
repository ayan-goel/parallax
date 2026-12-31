import { personalCodex } from './agent/codex.ts'
import express from 'express'
import path from 'node:path'
import { run, check } from './run.ts'
import { Store } from './store.ts'
import { settings, Gateway } from './github.ts'
import { webhook, workspace, startJobs } from './workspace.ts'
const db = new Store(process.env.DATA_DIR ?? 'data')
const config = settings()
const github = config ? new Gateway(config) : undefined
const app = express()
if (github) {
  app.use('/api', webhook(db, github))
  startJobs(db, github)
}
const dev = process.argv.includes('--dev')
app.disable('x-powered-by')
app.get('/health', (_, res) => res.json({ ok: true }))
app.use('/api', express.json({ limit: '2mb' }))
app.use('/api', (req, res, next) => {
  res.set({ 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' })
  if (req.method !== 'GET' && req.get('X-Parallax') !== '1') {
    res.status(403).json({ error: 'Expected a same-site request.' })
    return
  }
  next()
})
// Personal planning is deliberately absent from a default deployment.
const planner = process.env.PARALLAX_CODEX_SESSION
app.use('/api', workspace(db, github, planner ? { planner: personalCodex(planner) } : undefined))
app.post('/api/analyze', async (req, res) => {
  try {
    res.json(await run(req.body))
  } catch (e) {
    res.status(422).json({ error: e instanceof Error ? e.message : 'Unsupported function.' })
  }
})
app.post('/api/enforce', async (req, res) => {
  try {
    res.json(await check(req.body.source, req.body.rules))
  } catch {
    res.status(422).json({ error: 'Could not check saved rules.' })
  }
})
app.use('/api', ((error, req, res, next) => {
  res.status(400).json({
    error:
      error instanceof Error && error.name === 'Error' && !error.message.includes('SQL')
        ? error.message
        : 'Request could not be processed.',
  })
}) as express.ErrorRequestHandler)
app.use('/api', (_, res) => res.status(404).json({ error: 'Unknown API endpoint.' }))
if (dev) {
  const { createServer } = await import('vite')
  const vite = await createServer({ server: { middlewareMode: true }, appType: 'spa' })
  app.use(vite.middlewares)
} else {
  app.use(express.static('dist'))
  app.get('/{*splat}', (_, res) => res.sendFile(path.resolve('dist/index.html')))
}
const port = Number(process.env.PORT ?? 4173)
app.listen(port, process.env.HOST ?? '127.0.0.1', () => console.log('Parallax on port', port))
