import { createHash } from 'node:crypto'
import { Match } from './engine.ts'
import { policyRoll } from './policyRoll.ts'
import { constructedPairs, library, sparringPool } from './lists.ts'
import { levels as difficulties } from './protocol.ts'
import { choose, type Memory, type Difficulty } from './ai.ts'
import type { Side } from './types.ts'

// Every difficulty pairing sees the same decks and opening shuffles. Later
// randomness can diverge when policies cause different sequences of effects.
// Keep hashing and replay bookkeeping out of timed throughput runs.
const verify = process.env.AI_DIGEST === '1'
const advanced = !!process.env.CHALLENGE
const practice = difficulties.find((level) => level === process.env.SPARRING)
// Repeated multi-card breaches and Archives checks can exceed the usual cap.
const maxDecisions = process.env.SPARRING_SET === 'advanced' ? 4000 : 1800
if (process.env.SPARRING && !practice && process.env.SPARRING !== 'all')
  throw Error('Set SPARRING to easy, medium, hard or all.')
const decksToTest =
  process.env.SPARRING || process.env.WIDE
    ? constructedPairs(process.env.SPARRING ? sparringPool(process.env.SPARRING_SET) : library)
    : advanced
    ? ['built', 'mirror', 'switchyard'].flatMap((c) =>
        ['docklands', 'conduit', 'nightshift'].map((r) => [c, r]),
      )
    : [
        ['starter-corp', 'starter-runner'],
        ['boosted-corp', 'boosted-runner'],
        ['built', 'docklands'],
        ['mirror', 'conduit'],
        ['built', 'conduit'],
        ['mirror', 'docklands'],
      ]
const levels: readonly Difficulty[] = practice ? [practice] : advanced ? ['hard'] : difficulties
const samples = Number(process.argv[2] ?? 4)
if (!Number.isInteger(samples) || samples < 1) throw Error('Expected a positive seed count')
const prefix = process.argv[3] ?? 'evaluate'
const pairs = decksToTest.filter(
  ([a, b]) =>
    (!process.env.CORP || a === process.env.CORP) && (!process.env.RUNNER || b === process.env.RUNNER),
)
if (!pairs.length) throw Error('No matching deck pairs')
let steps = 0,
  games = 0,
  longest = 0,
  latency = 0
const since = performance.now()
console.log(`Deck pairs | ${pairs.length}`)
console.log(
  'Corp | Runner | Corp wins | Runner wins | Games' +
    (practice ? ' | Flatlines | R&D exhausted | Turns' : ''),
)
for (const c of levels)
  for (const r of levels) {
    let corp = 0,
      runner = 0,
      flatlines = 0,
      exhausted = 0,
      turns = 0
    for (const [cd, rd] of pairs)
      for (let n = 0; n < samples; n++) {
        const seed = [prefix, n, cd, rd].join('-')
        const id = seed + '-' + c + '-' + r
        const memories: Record<Side, Memory> = { corp: {}, runner: {} }
        const game = new Match(seed, library[cd], library[rd])
        const digest = verify ? createHash('sha256') : undefined
        let decisions = 0
        try {
          while (!game.winner) {
            if (++decisions > maxDecisions) throw Error('Possible stall')
            const side = game.actingSeat
            const view = game.project(side)
            const level = side === 'corp' ? c : r
            const list = level === 'hard' ? library[side === 'corp' ? rd : cd].cards : undefined
            const before = performance.now()
            const key = choose(view, level, memories[side], list, true, policyRoll(seed, view, game.decisionNumber, process.env.AI_SALT))
            latency += performance.now() - before
            if (process.env.AI_TRACE === id)
              console.log(
                side,
                view.phase,
                view.actions.find((a) => a.key === key),
              )
            digest?.update(JSON.stringify([side, key, view.actions.find(a => a.key === key)]) + '\n')
            game.apply(side, key)
          }
        } catch (e) {
          const view = game.project(game.actingSeat)
          console.error(id, view.side, view.phase, view.log.slice(-10))
          throw e
        }
        if (digest) {
          digest.update(JSON.stringify(game.frame()))
          console.log(id + ' | ' + digest.digest('hex'))
        }
        if (game.winner === 'corp') corp++
        else runner++
        if (practice) {
          if (game.winCondition === 'flatline') flatlines++
          else if (game.winCondition === 'exhaustion') exhausted++
          else if (game.winCondition !== 'points') throw Error('Unexpected sparring result: ' + game.reason)
          turns += game.turn
        }
        if ((advanced || practice) && n === samples - 1) {
          const stats = practice ? [flatlines, exhausted, turns] : []
          console.log([cd, rd, corp, runner, corp + runner, ...stats].join(' | '))
          corp = runner = flatlines = exhausted = turns = 0
        }
        steps += decisions
        games++
        longest = Math.max(longest, decisions)
      }
    if (!advanced && !practice) console.log([c, r, corp, runner, corp + runner].join(' | '))
  }
const elapsed = performance.now() - since
const stats = {
  games,
  steps,
  longest,
  seconds: elapsed / 1000,
  meanAiMs: latency / steps,
  decisionsPerSecond: (1000 * steps) / elapsed,
}
console.log(process.env.AI_STATS === 'json' ? JSON.stringify(stats) : stats)
