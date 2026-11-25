import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { cards } from './catalog.ts'

const rulesHash = createHash('sha256').update(JSON.stringify(cards))
for (const name of [
  'engine.ts',
  'registry.ts',
  'story/setup.ts',
  // Include nested card programs and timing policies. Their choices affect
  // input keys and therefore the engine needed to replay an existing game.
  ...readdirSync('engine', { recursive: true, encoding: 'utf8' })
    .map((x) => x.replaceAll('\\', '/'))
    .filter((x) => x.endsWith('.ts') && !x.endsWith('.test.ts'))
    .sort()
    .map((x) => 'engine/' + x),
])
  rulesHash.update(readFileSync(name))
export const version = 'last-address/1-' + rulesHash.digest('hex').slice(0, 16)
