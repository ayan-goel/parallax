import { collect } from './collect.ts'
import { snapshot } from './snapshot.ts'
import { createHash } from 'node:crypto'
// Keep credentials on the server. Installation tokens are short-lived and
// stay out of records, workers, review pages and comparison payloads.
import { createHmac, timingSafeEqual, sign } from 'node:crypto'
import type { Pull } from './reviews.ts'
import type { Space, Review } from '../engine/review.ts'
import { status } from '../engine/review.ts'
import type { Options } from '../engine/types.ts'

export type Installation = { repo: string; id: string; installation: number }
export type AppConfig = {
  origin: string
  slug: string
  appId: string
  client: string
  secret: string
  key: string
  webhook: string
}
export function settings(env = process.env): AppConfig | undefined {
  if (!env.GITHUB_APP_ID) return
  const c = {
    origin: env.PUBLIC_ORIGIN,
    slug: env.GITHUB_APP_SLUG,
    appId: env.GITHUB_APP_ID,
    client: env.GITHUB_CLIENT_ID,
    secret: env.GITHUB_CLIENT_SECRET,
    key: env.GITHUB_PRIVATE_KEY?.replaceAll('\\n', '\n'),
    webhook: env.GITHUB_WEBHOOK_SECRET,
  }
  if (
    !Object.values(c).every(Boolean) ||
    !c.origin?.startsWith('https://') ||
    new URL(c.origin).origin !== c.origin
  )
    throw Error('GitHub App configuration is incomplete. Check the setup guide.')
  return c as AppConfig
}
export function verified(raw: Buffer, header: string, secret: string) {
  const expected = 'sha256=' + createHmac('sha256', secret).update(raw).digest('hex')
  return (
    /^sha256=[0-9a-f]{64}$/.test(header) && timingSafeEqual(Buffer.from(expected), Buffer.from(header))
  )
}
function jwt(c: AppConfig) {
  const encode = (v: unknown) => Buffer.from(JSON.stringify(v)).toString('base64url')
  const now = Math.floor(Date.now() / 1000)
  const body =
    encode({ alg: 'RS256', typ: 'JWT' }) + '.' + encode({ iat: now - 60, exp: now + 540, iss: c.appId })
  return body + '.' + sign('RSA-SHA256', Buffer.from(body), c.key).toString('base64url')
}
export class MetadataCapacity extends Error {}
export class Gateway {
  config: AppConfig
  transport: typeof fetch
  constructor(config: AppConfig, transport = fetch) {
    this.config = config
    this.transport = transport
  }
  async api(token: string, path: string, method = 'GET', body?: unknown) {
    const r = await this.transport('https://api.github.com' + path, {
      method,
      headers: {
        Accept: 'application/vnd.github+json',
        ...(token ? { Authorization: 'Bearer ' + token } : {}),
        'Content-Type': 'application/json',
        'X-GitHub-Api-Version': '2022-11-28',
      },
      body: body ? JSON.stringify(body) : undefined,
      signal: AbortSignal.timeout(15000),
      redirect: 'error',
    })
    if (r.status === 403 && r.headers.get('x-ratelimit-remaining') === '0')
      throw Error('GitHub rate limit reached. Try later or use the local Git command.')
    if (!r.ok)
      throw Error(
        'GitHub returned ' + r.status + '. Verify the installation, permission and file selection.',
      )
    if (!token && r.body) {
      // A public recursive tree can be much larger than the chosen files.
      // Reject excess data before JSON allocation and never follow redirects.
      const chunks: Buffer[] = []
      let size = 0
      for await (const part of r.body as any) {
        size += part.length
        if (size > 8000000)
          throw new MetadataCapacity('GitHub metadata exceeds 8 MB. Use a smaller selection.')
        chunks.push(Buffer.from(part))
      }
      return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks)))
    }
    return r.json() as Promise<any>
  }
  async login(code: string) {
    const c = this.config
    const r = await this.transport('https://github.com/login/oauth/access_token', {
      method: 'POST',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
      body: JSON.stringify({
        client_id: c.client,
        client_secret: c.secret,
        code,
        redirect_uri: c.origin + '/api/auth/callback',
      }),
      redirect: 'error',
      signal: AbortSignal.timeout(10000),
    })
    if (!r.ok) throw Error('Could not complete GitHub sign-in.')
    const token = ((await r.json()) as { access_token?: string }).access_token
    if (!token) throw Error('GitHub did not authorize this sign-in.')
    const user = await this.api(token, '/user')
    return { login: user.login as string, userId: user.id as number }
  }
  async token(i: Installation) {
    const r = await this.api(
      jwt(this.config),
      '/app/installations/' + i.installation + '/access_tokens',
      'POST',
      {
        repository_ids: [Number(i.id)],
        permissions: { contents: 'read', pull_requests: 'read', checks: 'write' },
      },
    )
    return r.token as string
  }
  async access(i: Installation, login: string, id: number) {
    const token = await this.token(i)
    const info = await this.api(
      token,
      '/repos/' + i.repo + '/collaborators/' + encodeURIComponent(login) + '/permission',
    )
    if (info.user?.id !== id || !['admin', 'write', 'maintain'].includes(info.permission))
      throw Error('Repository maintainer access required.')
    return token
  }
  async source(i: Installation, token: string, sha: string, path: string) {
    if (
      !/^[0-9a-f]{40}$/.test(sha) ||
      typeof path !== 'string' ||
      !path ||
      path.length > 512 ||
      path.split('/').some((p) => !p || p === '.' || p === '..')
    )
      throw Error('Invalid immutable source selection.')
    if (!token) {
      // Public blobs use GitHub's immutable raw content origin. Never pass
      // credentials or follow redirects, including for private repositories.
      const file = path.split('/').map(encodeURIComponent).join('/')
      const response = await this.transport(
        'https://raw.githubusercontent.com/' + i.repo + '/' + sha + '/' + file,
        { redirect: 'error', credentials: 'omit', signal: AbortSignal.timeout(8000) },
      )
      if (!response.ok || !response.body)
        throw Error('Public file unavailable (' + response.status + ').')
      const chunks: Buffer[] = []
      let bytes = 0
      for await (const chunk of response.body as any) {
        bytes += chunk.length
        if (bytes > 240000) throw Error('Public file over budget.')
        chunks.push(Buffer.from(chunk))
      }
      return new TextDecoder('utf8', { fatal: true }).decode(Buffer.concat(chunks))
    }
    const url =
      '/repos/' +
      i.repo +
      '/contents/' +
      path.split('/').map(encodeURIComponent).join('/') +
      '?ref=' +
      sha
    const r = await this.api(token, url)
    if (r.type !== 'file' || r.encoding !== 'base64' || r.size > 240000 || r.path !== path)
      throw Error('Source must be a small regular file.')
    return new TextDecoder('utf-8', { fatal: true }).decode(Buffer.from(r.content, 'base64'))
  }
  async info(i: Installation, token: string, n: number) {
    return this.api(token, '/repos/' + i.repo + '/pulls/' + n)
  }
  async pull(
    i: Installation,
    token: string,
    n: number,
    meta: any,
    active: Space['rules'] = [],
  ): Promise<Pull> {
    const base = meta.base.sha,
      head = meta.head.sha
    const pull: Pull = {
      number: n,
      base,
      head,
      title: meta.title,
      author: meta.user.login,
      gaps: [],
      pairs: [],
    }
    const configPath = '.parallax/typescript.json'
    const tree = new Map<string, Promise<string[]>>()
    const entries = (commit: string) => {
      if (!tree.has(commit))
        tree.set(
          commit,
          this.api(token, '/repos/' + i.repo + '/git/trees/' + commit + '?recursive=1')
            .then((data) =>
              data.tree
                .filter((f: any) => f.type === 'blob' && f.mode !== '120000')
                .slice(0, 20000)
                .map((v: any) => v.path),
            )
            .catch(() => []),
        )
      return tree.get(commit)!
    }
    const paths = new Set<string>()
    const scenarios = new Map<string, import('../engine/adapters/scenarios.ts').Scenario[]>()
    const files = await this.api(token, '/repos/' + i.repo + '/pulls/' + n + '/files?per_page=100')
    if (files.length !== meta.changed_files || files.length >= 100)
      pull.gaps.push('File list incomplete. Only the first 100 files could be inspected.')
    pull.sources = {}
    const sha = (s: string) => createHash('sha256').update(s).digest('hex')
    const cache = new Map<string, Promise<string>>()
    const read = (commit: string) => async (path: string) => {
      const key = commit + '_' + path
      if (!cache.has(key)) {
        if (cache.size >= 60) throw Error('Dependency lookup budget exhausted.')
        cache.set(key, this.source(i, token, commit, path))
      }
      const s = await cache.get(key)!
      if (commit === head) pull.sources![path] = sha(s)
      return s
    }
    let cfg
    try {
      const raw = await read(base)(configPath)
      cfg = JSON.parse(raw)
      pull.sources[configPath] = sha(raw)
      if (
        cfg.version !== 1 ||
        !Array.isArray(cfg.operations) ||
        (!cfg.operations.length && !cfg.scenarios?.length) ||
        cfg.operations.length > 6
      )
        throw Error('Invalid policy.')
      // Only a protected base can supply fixtures, never a proposed patch.
      if (token && Array.isArray(cfg.scenarios)) {
        if (cfg.scenarios.length > 8) throw Error('Too many scenarios.')
        for (const item of cfg.scenarios) {
          if (
            typeof item.path !== 'string' ||
            (!item.path.endsWith('.ts') && !item.path.endsWith('.tsx'))
          )
            throw Error('Invalid scenario.')
          scenarios.set(item.path, [...(scenarios.get(item.path) ?? []), item])
        }
      }
      for (const op of cfg.operations as (Options & { path: string })[]) {
        const path = op.path
        if (!path?.endsWith('.ts') || paths.has(path) || !op.domains || !Object.keys(op.domains).length)
          throw Error('Invalid operation.')
        paths.add(path)
        try {
          const [before, after] = await Promise.all([read(base)(path), read(head)(path)])
          pull.pairs.push({ path, before, after, options: { domains: op.domains, unit: op.unit } })
        } catch {
          pull.gaps.push(path + ' · could not read both revisions.')
        }
      }
    } catch (e) {
      if (!/GitHub returned 404|Public file unavailable \(404/.test((e as Error).message))
        pull.gaps.push('Could not validate the protected scope. Showing automatic checks only.')
    }
    pull.jobs = []
    const candidates = new Map<string, { path: string; old: string; removed: boolean; added: boolean }>()
    for (const f of files) {
      if (f.filename === configPath || f.previous_filename === configPath)
        pull.gaps.push('The review configuration changed. Review it independently.')
      if (paths.has(f.filename)) continue
      if (!/\.[cm]?tsx?$/i.test(f.filename)) {
        if (!/\.(md|txt|rst)$/i.test(f.filename))
          pull.gaps.push(f.filename + ' · outside the TypeScript adapter.')
        continue
      }
      candidates.set(f.filename, {
        path: f.filename,
        old: f.previous_filename || f.filename,
        removed: f.status === 'removed',
        added: f.status === 'added',
      })
    }
    // Recheck protected operations even if only a dependency changed.
    for (const rule of active)
      if (rule.active && !paths.has(rule.path) && !candidates.has(rule.path))
        candidates.set(rule.path, { path: rule.path, old: rule.path, added: false, removed: false })
    const allowed = (token ? (process.env.PACKAGE_ALLOWLIST ?? '') : '').split(',').filter(Boolean)
    for (const { path, old, removed, added } of candidates.values()) {
      if (pull.jobs.length >= 12) {
        pull.gaps.push(path + ' · beyond twelve-file budget.')
        continue
      }
      try {
        const [a, b] = await Promise.all([
          added ? { path: old, files: {} } : snapshot(old, read(base), allowed),
          removed ? { path, files: {} } : snapshot(path, read(head), allowed),
        ])
        const pkg = i.repo.split('/')[1]
        if (!added && !removed)
          await Promise.all([
            collect(a, await entries(base), pkg, read(base)),
            collect(b, await entries(head), pkg, read(head)),
          ])
        pull.jobs.push({
          base: a,
          head: b,
          scenarios: [
            ...active.filter((r) => r.active && r.path === path && r.fixture).map((r) => r.fixture!),
            ...(scenarios.get(path) ?? []),
          ],
          watch: active.filter((r) => r.active && r.path === path).map((r) => r.operation),
        })
      } catch (e) {
        pull.gaps.push(path + ' · ' + (e as Error).message)
      }
    }
    return pull
  }
  async publish(i: Installation, token: string, pr: Review, space: Space) {
    const meta = await this.info(i, token, pr.number)
    if (meta.head.sha !== pr.head || meta.base.sha !== pr.base || meta.state !== 'open')
      throw Error('Pull request moved. Refresh before publishing.')
    const verdict = status(pr)
    const conclusion =
      verdict === 'Checks passed'
        ? 'success'
        : verdict === 'Changes requested'
          ? 'failure'
          : 'action_required'
    const external_id = 'parallax-' + i.id + '-' + pr.number + '-' + pr.head
    const body = {
      name: 'Parallax / behavior',
      external_id,
      status: 'completed',
      conclusion,
      details_url: this.config.origin + '/#reviews/' + i.id + '/' + pr.number,
      output: {
        title: verdict,
        summary: [
          ['proven', 'tested', 'unchecked']
            .map((k) => k + ': ' + (pr.findings ?? []).filter((f) => f.tier === k).length)
            .join(' · '),
          pr.files.reduce((s, f) => s + f.result.checked, 0) +
            ' inputs compared. Tested examples only unless an explicit proof is linked.',
          ...(pr.findings ?? [])
            .filter((f) => f.tier === 'unchecked')
            .slice(0, 4)
            .map(
              (f) =>
                'Not checked at line ' +
                f.line +
                ' · ' +
                f.reason.replace(/[^a-zA-Z0-9 .,]/g, ' ').slice(0, 150),
            ),
          pr.files.reduce((s, f) => s + f.result.changes.length, 0) +
            ' change groups · ' +
            pr.gaps.length +
            ' gaps · ' +
            pr.violations.filter((v) => v.failed).length +
            ' broken rules.',
          'Open the private review for inputs, decisions and scope. Workspace revision ' +
            space.version +
            '.',
        ].join('\n\n'),
      },
    }
    const base = '/repos/' + i.repo
    const prior = await this.api(
      token,
      base +
        '/commits/' +
        pr.head +
        '/check-runs?check_name=Parallax%20%2F%20behavior&filter=all&per_page=100',
    )
    const match = prior.check_runs.find(
      (x: any) => x.external_id === external_id && String(x.app?.id) === this.config.appId,
    )
    if (match) await this.api(token, base + '/check-runs/' + match.id, 'PATCH', body)
    else await this.api(token, base + '/check-runs', 'POST', { ...body, head_sha: pr.head })
  }
}
