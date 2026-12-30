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
        Authorization: 'Bearer ' + token,
        'Content-Type': 'application/json',
        'X-GitHub-Api-Version': '2022-11-28',
      },
      body: body ? JSON.stringify(body) : undefined,
      signal: AbortSignal.timeout(15000),
      redirect: 'error',
    })
    if (!r.ok)
      throw Error(
        'GitHub returned ' + r.status + '. Verify the installation, permission and file selection.',
      )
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
    const url =
      '/repos/' +
      i.repo +
      '/contents/' +
      path.split('/').map(encodeURIComponent).join('/') +
      '?ref=' +
      sha
    const r = await this.api(token, url)
    if (r.type !== 'file' || r.encoding !== 'base64' || r.size > 64000 || r.path !== path)
      throw Error('Source must be a small regular file.')
    return new TextDecoder('utf-8', { fatal: true }).decode(Buffer.from(r.content, 'base64'))
  }
  async info(i: Installation, token: string, n: number) {
    return this.api(token, '/repos/' + i.repo + '/pulls/' + n)
  }
  async pull(i: Installation, token: string, n: number, meta: any): Promise<Pull> {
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
    try {
      const files = await this.api(token, '/repos/' + i.repo + '/pulls/' + n + '/files?per_page=100')
      if (files.length !== meta.changed_files || files.length >= 100)
        pull.gaps.push('Incomplete pull request file list.')
      // A proposed policy edit never defines its own scope. Owners protect this
      // descriptor separately and the check reports any change to it.
      const cfg = JSON.parse(await this.source(i, token, base, configPath))
      if (
        cfg.version !== 1 ||
        !Array.isArray(cfg.operations) ||
        !cfg.operations.length ||
        cfg.operations.length > 6
      )
        throw Error()
      const paths = new Set<string>()
      for (const op of cfg.operations as (Options & { path: string })[]) {
        const path = op.path
        if (!path?.endsWith('.ts') || paths.has(path) || !op.domains || !Object.keys(op.domains).length)
          throw Error()
        paths.add(path)
        try {
          const [before, after] = await Promise.all([
            this.source(i, token, base, path),
            this.source(i, token, head, path),
          ])
          pull.pairs.push({ path, before, after, options: { domains: op.domains, unit: op.unit } })
        } catch {
          pull.gaps.push(path + ' · could not read both source revisions')
        }
      }
      for (const f of files) {
        for (const path of [f.filename, f.previous_filename].filter(Boolean)) {
          if (path === configPath || (/\.[cm]?[jt]sx?$/.test(path) && !paths.has(path)))
            pull.gaps.push(path + ' · changed outside the protected selection')
        }
      }
    } catch {
      pull.gaps.push(
        'Add a reviewed .parallax/typescript.json to the base branch, or check GitHub access.',
      )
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
          pr.files.reduce((s, f) => s + f.result.checked, 0) +
            ' selected inputs compared. Finite checks only.',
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
