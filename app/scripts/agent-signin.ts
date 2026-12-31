import { Store } from '../server/store.ts'
import { issueLink } from '../server/agent/routes.ts'
// Used as a local preview sign-in command. Hand this short-lived path to
// the trusted browser only. Never log it, send it in chat or commit it.
const db = new Store(process.env.DATA_DIR ?? 'data')
try {
  process.stdout.write(issueLink(db) + '\n')
} finally {
  db.db.close()
}
