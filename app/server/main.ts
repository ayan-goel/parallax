import express from 'express'
import path from 'node:path'
import { run, check } from './run.ts'
const app = express()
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
