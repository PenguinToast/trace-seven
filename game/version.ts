import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// An identifier change asks recovery to verify the branch. Only the saved
// decisions and their state checks determine whether play can continue.
export const replaySchema = 4
const commit = process.env.GAME_COMMIT_SHA
if (commit && !/^[0-9a-f]{40}$/.test(commit)) throw Error('Invalid GAME_COMMIT_SHA')
export const version = 'last-address/' + replaySchema + '-' + (commit || checkoutId())

// Local edits have no immutable build stamp. Cover whole source trees so a
// new rule, puzzle or setup file needs no registration. Use relative paths
// and raw bytes so Node and Bun produce the same identifier.
function checkoutId() {
  const root = import.meta.dirname
  const files = readdirSync(root).filter(name => name.endsWith('.ts'))
  for (const dir of ['ai', 'data', 'engine', 'heist', 'puzzles', 'server', 'story']) {
    for (const file of readdirSync(join(root, dir), { recursive: true, encoding: 'utf8' })) {
      if (file.endsWith('.ts') || ((dir === 'data' || dir === 'puzzles') && file.endsWith('.json')) ||
          (dir === 'server' && (file === 'progressContracts.json' || file === 'releaseNotes.json')))
        files.push(dir + '/' + file.replaceAll('\\', '/'))
    }
  }
  const hash = createHash('sha256')
  for (const file of files.sort()) {
    const bytes = readFileSync(join(root, file))
    hash.update(file + '\0' + bytes.length + '\0').update(bytes)
  }
  return hash.digest('hex').slice(0, 32)
}

export const releaseNumber = Number(process.env.GAME_RELEASE_NUMBER ?? 0)
if (!Number.isSafeInteger(releaseNumber) || releaseNumber < 0) throw Error('Invalid GAME_RELEASE_NUMBER')
