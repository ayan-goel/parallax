import { suggest } from './test-index.ts'
import { testStep } from '../engine/catalog.ts'
import { readTree, pathPriority } from './tree.ts'
import { relation } from '../engine/bounds.ts'
import { ArchiveCapacity, publicArchive, type Archive } from './archive.ts'
import { randomUUID } from 'node:crypto'
import { presets } from '../engine/examples.ts'
import type { Behavior, Catalog, Example } from '../engine/catalog.ts'
import { unknown } from '../engine/adapters/catalog.ts'
import type { Space } from '../engine/review.ts'
import { conflict, type Rule } from '../engine/rules.ts'
import { inspectFile } from './run.ts'
import { snapshot } from './snapshot.ts'
import { collect } from './collect.ts'
import type { Gateway, Installation } from './github.ts'
import type { Store } from './store.ts'
import type { Options } from '../engine/types.ts'
export const demoOperations = [
  {
    name: 'refund',
    source:
      'export function refund(requested: number, charge: number) { return requested > charge ? charge : requested }',
    options: { unit: 'usd', domains: { requested: { min: 0, max: 100 }, charge: { min: 0, max: 100 } } },
    label: 'Refunds',
    description: 'In the checked range of $0 to $100, a refund never exceeded the original charge.',
  },
  {
    name: 'shipping',
    source: presets['Shipping fees'].before,
    options: presets['Shipping fees'].options,
    label: 'Shipping costs',
    description: 'For a member, shipping cost $8 on a $100 order and $0 on a $101 order.',
  },
  {
    name: 'transfer',
    source: presets['Transfer limit'].before,
    options: presets['Transfer limit'].options,
    label: 'Transfer limits',
    description: 'The sample approved a transfer of 500 and declined 501.',
  },
  {
    name: 'payout',
    source: 'export async function payout(account: Account) { return bank.send(account) }',
    label: 'Bank payouts',
    description: '',
  },
]
export function current(db: Store, key: string): Catalog | undefined {
  const row = db.db.prepare('SELECT data FROM catalogs WHERE id=?').get(key)
  if (row) return JSON.parse(String(row.data))
}
export function saveMap(db: Store, key: string, catalog: Catalog) {
  db.db.prepare('INSERT OR REPLACE INTO catalogs(id,data) VALUES(?,?)').run(key, JSON.stringify(catalog))
}
export async function demoMap(db: Store, key: string, space: Space, refresh = false) {
  const recent = space.reviews.find((p) => p.state === 'merged')
  const sha = recent?.head ?? 'sample-v1'
  const cached = current(db, key)
  if (!refresh && cached?.sha === sha) return cached
  const items: Behavior[] = []
  for (const op of demoOperations) {
    const path = 'src/' + op.name + '.ts'
    const file = recent?.files.find((f) => f.path === path)
    const [b] = await inspectFile({ path, files: { [path]: file?.after ?? op.source } }, op.options)
    b.label = op.label
    if (op.description && !file && !b.gap) b.summary = op.description
    if (file && op.name === 'shipping' && !b.gap) {
      const boundary = b.examples.find((x) => x.input.subtotal === 100 && x.input.member === true)
      if (boundary && typeof boundary.value === 'number')
        b.summary = 'On a $100 order, members pay $' + boundary.value + ' for shipping.'
    }
    if (op.name === 'payout') {
      b.gap = 'The bank call needs a recorded provider response. No payout was sent.'
      b.summary = b.gap
    }
    items.push(b)
  }
  const catalog = {
    sha,
    branch: 'main',
    items,
    paths: items.map((b) => b.path),
    scanned: items.map((b) => b.path),
    gaps: [],
    updated: new Date().toISOString(),
  }
  saveMap(db, key, catalog)
  return catalog
}
export async function mapRepository(
  db: Store,
  key: string,
  gh: Gateway,
  i: Installation,
  token: string,
  selected?: string,
  resolveArchive: typeof publicArchive = publicArchive,
  batch?: string,
) {
  const api = '/repos/' + i.repo
  let archived: Archive | undefined
  const saved = current(db, key)
  // Keep a large public project on its pinned tree for subsequent file picks.
  // Never send app credentials to a user-selected anonymous repository.
  const expand = batch !== undefined
  if (expand && (!saved?.suggested?.length || selected || batch !== saved.updated))
    throw Error('Refresh the test suggestions.')
  const previous = selected || expand ? saved?.sha : undefined
  if (!token && !((selected || expand) && saved?.treeOnly)) {
    try {
      archived = await resolveArchive(i.repo, previous)
    } catch (error) {
      if (!(error instanceof ArchiveCapacity)) throw error
    }
  }
  const treeOnly = !token && !archived
  const metadata = archived ? undefined : await gh.api(token, api)
  if (
    treeOnly &&
    (metadata?.private !== false || metadata?.full_name?.toLowerCase() !== i.repo.toLowerCase())
  )
    throw Error('Expected the selected public repository.')
  const branch = archived ? 'default branch' : metadata.default_branch
  if (typeof branch !== 'string' || !branch) throw Error('Missing default branch.')
  const sha =
    archived?.sha ??
    (treeOnly ? previous : undefined) ??
    (await gh.api(token, api + '/commits/' + encodeURIComponent(branch))).sha
  if (!/^[0-9a-f]{40}$/.test(sha)) throw Error('Missing default revision.')
  const tree = archived ? undefined : await readTree(gh, token, api, sha)
  const all: string[] = archived
    ? [...archived.files.keys()]
    : tree!.tree
        .filter((f: any) => f.type === 'blob' && (f.mode === '100644' || f.mode === '100755'))
        .map((f: any) => f.path)
  const paths = all.filter(
    (p) => /\.[cm]?tsx?$/.test(p) && !/\.d\.ts$/.test(p) && !p.includes('node_modules/'),
  )
  const first = paths.filter((p) => !/(?:test|spec|stories|fixture|mock)/i.test(p))
  const configPath = '.parallax/typescript.json'
  const configured = new Map<string, Options>()
  const fetched = new Map<string, Promise<string>>()
  const eligible = new Set(all)
  const read = async (path: string) => {
    if (!archived) {
      if (token) return gh.source(i, token, sha, path)
      // Source blobs are capped by the gateway. A tree lookup can only use
      // regular files listed at the revision selected for this map.
      if (!eligible.has(path)) throw Error('No regular source at the selected path.')
      if (!fetched.has(path)) {
        if (fetched.size >= 24) throw Error('Public file budget reached.')
        fetched.set(path, gh.source(i, token, sha, path))
      }
      return fetched.get(path)!
    }
    const text = archived.files.get(path)
    if (!text) throw Error('Source unavailable or over 240 KB.')
    return text
  }
  const priority = (path: string) => {
    if (treeOnly) return pathPriority(path)
    const s = archived?.files.get(path) ?? ''
    return (
      score(path) +
      // Reserve the first look for business calculations ahead of lexically
      // earlier UI and configuration files. Names only influence discovery.
      (/\b(?:calc|calculate|calculations?|calculator|pricing|approval|permissions)\b/i.test(
        path.replace(/[_.-]/g, ' '),
      ) && path.endsWith('.ts')
        ? 8
        : 0) +
      (/\b(?:function|const)\s+(?:canApprove|calculate(?:Tax|Interest|Payment|Fee|EMI|Mortgage)|(?:compute|calc)\w*Tax)/i.test(
        s.slice(0, 48000),
      )
        ? 7
        : 0) +
      (/export (?:function|const) .{0,90}\w+: (?:number|boolean|string|readonly number\[\])/.test(s)
        ? 4
        : 0) +
      (!s.includes('import ') && s.length > 20 && s.length <= 8000 ? 2 : 0)
    )
  }
  const ranked = new Map(first.map((p) => [p, priority(p)]))
  const rank = (p: string) => ranked.get(p) ?? 0
  const gaps: string[] = []
  if (archived?.invalidEncoding)
    gaps.push(
      archived.invalidEncoding +
        ' source ' +
        (archived.invalidEncoding === 1 ? 'file was' : 'files were') +
        ' unreadable as UTF-8. Those contents could not be checked.',
    )
  if (treeOnly)
    gaps.push(
      'This public archive exceeds the size limit. The map reads selected files from its GitHub tree. Pick a file for a deeper dependency check.',
    )
  if (tree?.partial)
    gaps.push('Only selected source subtrees fit the metadata budget. Other paths remain unchecked.')
  if (tree?.truncated) gaps.push('GitHub truncated the repository tree. Some paths are missing.')
  if (!paths.length) gaps.push('No supported TypeScript paths found on this branch.')
  if (paths.length > 5000)
    gaps.push('Showing the first 5,000 TypeScript files. Narrow the repository for broader indexing.')
  if (all.includes(configPath)) {
    try {
      const config = JSON.parse(await read(configPath))
      if (config.version !== 1) throw Error()
      for (const op of config.operations.slice(0, 6))
        if (paths.includes(op.path)) configured.set(op.path, op)
    } catch {
      gaps.push('Could not read the protected selection. Using automatic scope.')
    }
  }
  if (selected && (!paths.includes(selected) || saved?.sha !== sha))
    throw Error('File or branch changed. Refresh the map.')
  if (expand && saved?.sha !== sha) throw Error('Refresh before checking a different revision.')
  const reuse = (selected || expand) && saved?.sha === sha ? saved : undefined
  const items = reuse?.items.filter((x) => x.path !== selected) ?? []
  const scanned = new Set(reuse?.scanned ?? [])
  // Expand only suggestions attested by the saved revision. No user-supplied
  // paths or test programs become part of a batch request.
  const active = db.load(key, i.repo).rules.filter((r) => r.active)
  const watched = [...new Set(active.map((r) => r.path))]
  const chosen = expand
    ? saved!.suggested!.map((x) => x.path)
    : selected
      ? [selected]
      : [
          ...new Set([
            ...watched.filter((p) => paths.includes(p)),
            ...configured.keys(),
            ...first.sort((a, b) => rank(b) - rank(a)),
            ...paths,
          ]),
        ].slice(0, 6)
  const missing = watched.filter((p) => !scanned.has(p) && !chosen.includes(p))
  if (missing.length)
    gaps.push(
      missing.length +
        ' paths with active rules are missing or beyond the map budget. Check Rulebook for gaps.',
    )
  for (const path of chosen) {
    scanned.add(path)
    try {
      const source = await read(path)
      const data = { path, files: { [path]: source } }
      // Prefer the stored scenario over a changed repository test. Only
      // the program being checked should change, never the reviewed setup.
      const fixed = active.flatMap((r) => (r.path === path && r.fixture ? [r.fixture] : []))
      const scenarios = [...new Map(fixed.map((f) => [JSON.stringify(f), f])).values()].slice(0, 8)
      // Keep user-requested cases outside discovery totals. Re-run up to
      // eight single expectations per file before reporting a saved match.
      const points = active
        .filter(
          (r) =>
            r.path === path && !r.limit && (!r.fixture || r.fixture.recipe) && r.points.length === 1,
        )
        .slice(0, 8)
        .map((r) => ({ name: r.operation, input: r.points[0].input }))
      const tests = await inspectFile(data, configured.get(path), scenarios, points)
      if (tests.some((t) => t.gap) && (selected || archived || expand || scenarios.length > 0)) {
        try {
          const preferred = saved?.suggested?.find((x) => x.path === path)?.tests ?? []
          const linked = await collect(
            await snapshot(path, read),
            all,
            i.repo.split('/')[1],
            read,
            preferred,
          )
          const rich = await inspectFile(linked, configured.get(path), scenarios, points)
          items.push(
            ...tests.map((t) => (t.gap ? (rich.find((r) => r.name === t.name && !r.gap) ?? t) : t)),
          )
        } catch {
          items.push(...tests)
          gaps.push(path + ' · dependency replay unavailable. Kept only the first observations.')
        }
      } else items.push(...tests)
    } catch {
      items.push(
        unknown(path, path.split('/').at(-1)!, 'Source unavailable or beyond the analysis budget.'),
      )
    }
  }
  // The same assertion can enter an outer method and its implementation.
  // Keep both locations discoverable without presenting independent support.
  const sites = new Map<string, Set<string>>()
  for (const item of items)
    if (item.fixture?.steps) {
      for (const x of item.examples) {
        const step = testStep(item, x)
        if (!step) continue
        const id = JSON.stringify([step.path, step.line, step.expression])
        const group = sites.get(id) ?? new Set<string>()
        group.add(item.path + ' · ' + item.name)
        sites.set(id, group)
      }
    }
  for (const item of items)
    if (item.fixture?.steps) {
      const shared = new Set<string>()
      for (const x of item.examples) {
        const step = testStep(item, x)
        if (step)
          for (const link of sites.get(JSON.stringify([step.path, step.line, step.expression])) ?? [])
            if (link !== item.path + ' · ' + item.name) shared.add(link)
      }
      item.sharedCases = [...shared]
    }
  const catalog = {
    sha,
    branch,
    items,
    treeOnly,
    suggested: suggest(archived?.files, paths.slice(0, 5000), scanned),
    extra: expand ? chosen : reuse?.extra,
    assisted: reuse?.assisted?.filter((i) => !chosen.includes(i.path)),
    paths: paths.slice(0, 5000),
    // Show a bounded list of excluded implementation files as navigation
    // hints. Never offer them as executable targets or count them as tested.
    otherPaths: all
      .filter((p) => /\.[cm]?jsx?$/.test(p) && !p.includes('node_modules/') && p.length <= 512)
      .slice(0, 500),
    scanned: [...scanned],
    gaps,
    updated: new Date().toISOString(),
  }
  if (JSON.stringify(catalog).length > 12000000)
    throw Error('Map is too large. Select fewer operations.')
  if ((selected || expand) && current(db, key)?.updated !== saved?.updated)
    throw Error('Refresh the newer map before continuing.')
  saveMap(db, key, catalog)
  return catalog
}
function score(path: string) {
  return /fee|price|amount|rate|tax|refund|shipping|charge|total|discount|quota/i.test(path)
    ? 2
    : /util|math/i.test(path)
      ? 1
      : 0
}

export function createRule(
  space: Space,
  map: Catalog,
  body: any,
  actor: string,
  local: boolean,
  trial?: Example,
) {
  if (!map || body.sha !== map.sha) throw Error('The map changed. Review this operation again.')
  const item = map.items[body.index]
  if (!item || item.gap || !Number.isInteger(body.index)) throw Error('Choose a checked operation.')
  if (trial && (!item.editable || body.field !== undefined))
    throw Error('An extra input can only protect one example.')
  const example = trial ?? item.examples[body.example]
  const field = body.field
  if (
    !example ||
    !Number.isInteger(body.example) ||
    typeof body.reason !== 'string' ||
    !body.reason.trim() ||
    body.reason.length > 320
  )
    throw Error('Choose an example and give a reason.')
  const fact = item.facts.find(
    (f) => f.field === field && (f.direction ?? 'upper') === (body.direction ?? 'upper') && f.proof,
  )
  if (field !== undefined && !fact) throw Error('This limit has no supporting proof.')
  const expected = body.expected ?? example.value
  if (
    typeof expected !== typeof example.value ||
    (typeof expected === 'number' && (!Number.isFinite(expected) || Object.is(expected, -0))) ||
    (typeof expected === 'object' && body.expected !== undefined) ||
    (typeof expected === 'string' && expected.length > 128)
  )
    throw Error('Choose a result of the same type.')
  const rule: Rule = {
    id: randomUUID(),
    path: item.path,
    defaultExport: item.defaultExport,
    fixture: item.fixture,
    operation: item.name,
    decision: 'Intended',
    reason: body.reason.trim(),
    scope: field
      ? 'Return value must be ' + relation(fact?.direction) + ' ' + field
      : JSON.stringify(example.input),
    owner: actor,
    created: new Date().toISOString(),
    points: fact
      ? [{ input: fact.example.input, expected: fact.example.value }]
      : [{ input: example.input, expected }],
    unit: item.unit,
    active: local,
    pending: !local,
    source: map.sha,
    lang: item.language ?? 'typescript',
    limit: fact
      ? {
          field: fact.field,
          direction: fact.direction,
          domains: fact.domains ?? item.domains,
          isolated: fact.isolated,
        }
      : undefined,
  }
  const previous = conflict(space.rules, rule)
  if (previous) throw Error('Conflicts with “' + previous.reason + '”. Review the current rule first.')
  if (space.rules.length >= 500) throw Error('Rulebook limit reached.')
  if (trial) {
    // Indexing a saved example does not add a proof or increase the
    // automatic sample count. Keep older rule and catalog formats valid.
    const previous = (item.additional ?? []).filter(
      (x) => JSON.stringify(x.input) !== JSON.stringify(trial.input),
    )
    item.additional = [trial, ...previous].slice(0, 8)
  }
  space.rules.unshift(rule)
  space.events.unshift({
    at: rule.created,
    actor,
    action: local ? 'Created' : 'Proposed',
    detail: rule.reason,
    number: 0,
    head: map.sha,
    rule: rule.id,
  })
}
export function approveRule(space: Space, map: Catalog, body: any, actor: string) {
  const rule = space.rules.find((r) => r.id === body.id && r.pending && !r.pr)
  if (!rule || rule.source !== map?.sha || rule.owner === actor || conflict(space.rules, rule))
    throw Error('Requires a current, conflict-free proposal and a second maintainer.')
  rule.pending = false
  rule.active = true
  space.events.unshift({
    at: new Date().toISOString(),
    actor,
    action: 'Approved',
    detail: rule.reason,
    number: 0,
    head: map.sha,
    rule: rule.id,
  })
}
