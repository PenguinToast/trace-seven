import { start, act, release, shutdown } from './engine.ts'
import { library } from './lists.ts'
import { fixedList } from './catalog.ts'
import { choose, type Memory, type Difficulty } from './ai.ts'
import type { Side } from './types.ts'

// Every difficulty pairing sees the same decks and opening shuffles. Later
// randomness can diverge when policies cause different sequences of effects.
const advanced = !!process.env.CHALLENGE
const constructed = (side: Side) =>
  Object.keys(library).filter((k) => library[k].side === side && !fixedList(library[k].format))
const decksToTest = process.env.WIDE
  ? constructed('corp').flatMap((c) => constructed('runner').map((r) => [c, r]))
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
const levels: Difficulty[] = advanced ? ['hard'] : ['easy', 'medium', 'hard']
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
try {
  console.log(`Deck pairs | ${pairs.length}`)
  console.log('Corp | Runner | Corp wins | Runner wins | Games')
  for (const c of levels)
    for (const r of levels) {
      let corp = 0,
        runner = 0
      for (const [cd, rd] of pairs)
        for (let n = 0; n < samples; n++) {
          const seed = [prefix, n, cd, rd].join('-')
          const id = seed + '-' + c + '-' + r
          const memories: Record<Side, Memory> = { corp: {}, runner: {} }
          let frame = await start(id, seed, library[cd], library[rd])
          let decisions = 0
          try {
            while (!frame.corp.winner) {
              if (++decisions > 1800) throw Error('Possible stall')
              const side = frame.corp.decision
              frame[side].decklist = library[side === 'corp' ? cd : rd].cards
              const before = performance.now()
              const key = choose(frame[side], side === 'corp' ? c : r, memories[side])
              latency += performance.now() - before
              if (process.env.AI_TRACE === id)
                console.log(
                  side,
                  frame[side].phase,
                  frame[side].actions.find((a) => a.key === key),
                )
              frame = await act(id, side, key)
            }
          } catch (e) {
            console.error(id, frame.corp.decision, frame.corp.phase, frame.corp.log.slice(-10))
            throw e
          } finally {
            await release(id)
          }
          if (frame.corp.winner === 'corp') corp++
          else runner++
          if (advanced && n === samples - 1) {
            console.log([cd, rd, corp, runner, corp + runner].join(' | '))
            corp = runner = 0
          }
          steps += decisions
          games++
          longest = Math.max(longest, decisions)
        }
      if (!advanced) console.log([c, r, corp, runner, corp + runner].join(' | '))
    }
  const elapsed = performance.now() - since
  console.log({
    games,
    steps,
    longest,
    seconds: elapsed / 1000,
    meanAiMs: latency / steps,
    decisionsPerSecond: (1000 * steps) / elapsed,
  })
} finally {
  shutdown()
}
