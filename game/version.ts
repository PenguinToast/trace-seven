import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { cards } from './catalog.ts'

const rulesHash = createHash('sha256').update(JSON.stringify(cards))
for (const name of [
  'engine.ts',
  'registry.ts',
  'story/setup.ts',
  'heist/rules.ts',
  'heist/kits.ts',
  'heist/timing.ts',
  'heist/model.ts',
  'heist/roster.ts',
  'heist/routes.ts',
  'heist/physical.ts',
  'heist/contacts.ts',
  'heist/response.ts',
  'heist/reinforcement.ts',
  'heist/setup.ts',
  'heist/corp.ts',
  'heist/effects.ts',
  'heist/systems.ts',
  'heist/plans.ts',
  // A changed rules fingerprint requires checking every historical board
  // on recovery, including after edits to a nested cycle or timing hook.
  ...readdirSync('engine', { recursive: true, encoding: 'utf8' })
    .map((x) => x.replaceAll('\\', '/'))
    .filter((x) => x.endsWith('.ts') && !x.endsWith('.test.ts'))
    .sort()
    .map((x) => 'engine/' + x),
])
  rulesHash.update(readFileSync(name))
export const replaySchema = 2
export const version = 'last-address/' + replaySchema + '-' + rulesHash.digest('hex').slice(0, 16)

export const releaseNumber = Number(process.env.GAME_RELEASE_NUMBER ?? 0)
if (!Number.isSafeInteger(releaseNumber) || releaseNumber < 0) throw Error('Invalid GAME_RELEASE_NUMBER')
