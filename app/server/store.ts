import { DatabaseSync } from 'node:sqlite'
import type { Space } from '../engine/review.ts'
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
export class Store {
  db: DatabaseSync
  constructor(directory: string) {
    if (directory !== ':memory:') mkdirSync(directory, { recursive: true, mode: 0o700 })
    this.db = new DatabaseSync(directory === ':memory:' ? directory : join(directory, 'rulebook.sqlite'))
    this.db.exec(`PRAGMA journal_mode=WAL;
 CREATE TABLE IF NOT EXISTS catalogs(id TEXT PRIMARY KEY,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS projects(id TEXT PRIMARY KEY,version INTEGER NOT NULL,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS auth(id TEXT PRIMARY KEY,expires INTEGER NOT NULL,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS jobs(id TEXT PRIMARY KEY,body TEXT,attempts INTEGER DEFAULT 0,ready INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS installs(id TEXT PRIMARY KEY,installation INTEGER NOT NULL,repo TEXT NOT NULL);`)
  }
  load(id: string, name: string): Space {
    const row = this.db.prepare('SELECT data FROM projects WHERE id=?').get(id)
    return row ? JSON.parse(String(row.data)) : { name, version: 0, rules: [], reviews: [], events: [] }
  }
  save(id: string, space: Space) {
    // Optimistic revision prevents a click on a stale snapshot from replacing a
    // newer review or accepting a changed commit after a slow comparison.
    const old = space.version
    space.version++
    const data = JSON.stringify(space)
    if (data.length > 24000000)
      throw Error('Project storage limit reached. Export the current rules before continuing.')
    const result =
      old === 0
        ? this.db.prepare('INSERT OR IGNORE INTO projects VALUES(?,?,?)').run(id, space.version, data)
        : this.db
            .prepare('UPDATE projects SET version=?,data=? WHERE id=? AND version=?')
            .run(space.version, data, id, old)
    if (!result.changes) throw Error('Workspace updated elsewhere. Refresh this page.')
  }
  put(id: string, data: unknown, ttl: number) {
    this.db.prepare('DELETE FROM auth WHERE expires<?').run(Date.now())
    this.db
      .prepare('INSERT OR REPLACE INTO auth VALUES(?,?,?)')
      .run(id, Date.now() + ttl, JSON.stringify(data))
  }
  get(id: string, consume = false) {
    const record = this.db.prepare('SELECT data FROM auth WHERE id=? AND expires>?').get(id, Date.now())
    if (consume) this.db.prepare('DELETE FROM auth WHERE id=?').run(id)
    return record ? JSON.parse(String(record.data)) : undefined
  }
}
