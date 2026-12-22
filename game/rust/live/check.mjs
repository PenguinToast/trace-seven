// Drive the real standalone executable without the HTTP server, training
// policy, HMAC credentials, database connection or a JS process in its path.
// Keep both the input and the normalized private boards in local pipes.
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { trace } from '../../bench/rust/oracle.ts'
import { matchups } from '../../bench/neural/decks.ts'

const binary = resolve(process.env.CARGO_TARGET_DIR || 'rust/target', 'release',
  process.platform === 'win32' ? 'trace7-manual.exe' : 'trace7-manual')
const lists = JSON.parse(readFileSync('data/decks.json', 'utf8'))
const pairs = [
  ['starter-corp', 'starter-runner'], ['boosted-corp', 'boosted-runner'],
  ['built', 'docklands'], ['built', 'conduit'], ['mirror', 'docklands'], ['mirror', 'conduit'],
]

// Every field the controller emits must agree. The normalized projection
// deliberately omits details such as the display prompt and option text.
// The reference omits absent fields and Rust represents them as JSON null.
function compare(native, expected, path) {
  if (native === expected || (native === null && expected === undefined)) return
  if (native && expected && typeof native === 'object' && typeof expected === 'object' &&
      Array.isArray(native) === Array.isArray(expected) && (!Array.isArray(native) || native.length === expected.length)) {
    for (const key of Object.keys(native)) compare(native[key], expected[key], path + '.' + key)
    return
  }
  throw Error('Native mismatch at ' + path)
}

let prompts = 0, offers = 0
const pool = process.argv[3]
if (pool && !['standard', 'varied', 'swiss', 'starter'].includes(pool)) throw Error('Unknown pool')
const constructed = pool && matchups(pool)
const games = Number(process.argv[2] ?? pairs.length)
if (!Number.isSafeInteger(games) || games < 1) throw Error('Expected a positive game count')
for (let index = 0; index < games; index++) {
  const [corp, runner] = pairs[index % pairs.length]
  const pair = constructed ? constructed[index % constructed.length] : [lists[corp], lists[runner]]
  const options = { mode: 'random', waiting: true, index, seed: process.argv[4] || 'controller-v1', limit: 6000 }
  const [header, ...steps] = trace(pair, options)
  const end = steps.pop()
  if (end.type !== 'end' || !end.winner) throw Error('Unfinished reference game ' + index)
  const input = (constructed ? JSON.stringify(pair) + '\n' : '') +
    steps.map(({ side, step, choice }) => side + ' ' + step + '.' + choice + '\n').join('')
  const args = constructed ? ['--decks', header.seed] : [corp, runner, header.seed]
  // The default referee verifies the private final chance counter. Each
  // restricted driver then receives its own frame, even while waiting.
  for (const viewer of [undefined, 'corp', 'runner']) {
    const result = spawnSync(binary, viewer ? ['--seat', viewer, ...args] : args, {
      input, maxBuffer: 128 * 1024 * 1024, encoding: 'utf8', env: {},
    })
    if (result.error) throw result.error
    if (result.status !== 0) throw Error('Native game failed at ' + index + ': ' + result.stderr.trim())
    const views = result.stdout.trim().split('\n').map(x => JSON.parse(x))
    const final = views.pop()
    if (views.length !== steps.length || final.revision !== end.step || final.winner !== end.winner ||
        final.winCondition !== end.winCondition || final.turn !== end.state.turn ||
        final.randomIndex !== (viewer ? undefined : end.state.randomIndex))
      throw Error('Terminal mismatch at ' + index)
    for (const [i, v] of views.entries()) {
      const row = steps[i]
      const waiting = viewer && viewer !== row.side
      const expected = waiting ? row.waiting : { ...row.view, side: row.side, phase: row.phase,
        window: row.window, actions: row.actions }
      const path = [index, i, viewer ?? 'acting'].join('.')
      if (waiting && ('actions' in v || 'focus' in v || 'accessing' in v)) throw Error('Private offer at ' + path)
      if (v.side !== expected.side || v.revision !== i) throw Error('Seat mismatch at ' + path)
      compare(v, { ...expected, revision: i }, path)
      if (!viewer) offers += v.actions.length
    }
  }
  prompts += steps.length
}
console.log({ games, prompts, offers })
