// BASELINE=bench/previous.ts node --experimental-strip-types policyEval.ts 60 release
// Modes list Corp first, Runner second. b = baseline, n = current policy.
// "wins" counts Corp wins. Subtract wins and any stalls from samples for Runner wins.
// OUTCOMES=1 includes each deal in order for paired comparisons.
// RECORD_BASELINE_STALLS=1 records a historical bb timeout as S in OUTCOMES.
// Current pilots and mixed comparisons always fail on a timeout.
// Compare against a saved policy module through identical engine rules, decks
// and shuffles. Hard also receives the other seat's starting card counts.
import { resolve } from 'node:path'
import { readFileSync } from 'node:fs'
import { Match } from './engine.ts'
import { policyRoll } from './policyRoll.ts'
import { constructedPairs, library, sparringPool } from './lists.ts'
import worlds from './data/worlds.json' with { type: 'json' }
import { choose, type Memory, type Difficulty } from './ai.ts'
import type { Side } from './types.ts'

const reference = process.env.BASELINE
  ? ((await import(resolve(process.env.BASELINE))).choose as typeof choose)
  : choose
// Use archived lists with the same pairing keys to isolate policy changes.
const lists: typeof library = process.env.LISTS
  ? JSON.parse(readFileSync(process.env.LISTS, 'utf8'))
  : library
const levels = (process.env.LEVEL ?? 'easy medium hard').split(' ') as Difficulty[]
const modes = (process.env.MODES ?? (reference === choose ? 'nn' : 'bb nb bn nn')).split(' ')
const samples = Number(process.argv[2] ?? 6),
  prefix = process.argv[3] ?? 'holdout'
const maxDecisions = process.env.WORLDS || process.env.SPARRING_SET === 'advanced' ? 4000 : 1600
if (!Number.isSafeInteger(samples) || samples < 1) throw Error('expected positive samples per pairing')
const pairs = process.env.WORLDS ? constructedPairs(worlds as typeof library) : process.env.SPARRING
  ? constructedPairs(sparringPool(process.env.SPARRING_SET))
  : [
      ['starter-corp', 'starter-runner'],
      ['boosted-corp', 'boosted-runner'],
      ...['mirror', 'built', 'switchyard'].flatMap((c) =>
        ['docklands', 'conduit', 'nightshift'].map((r) => [c, r]),
      ),
    ]
for (const level of levels)
  for (const mode of modes) {
    for (const [c, r] of pairs) {
      if (process.env.CORP && process.env.CORP !== c) continue
      if (process.env.RUNNER && process.env.RUNNER !== r) continue
      const agent = {
        corp: mode[0] === 'n' ? choose : reference,
        runner: mode[1] === 'n' ? choose : reference,
      }
      const outcomes: string[] | undefined = process.env.OUTCOMES === '1' ? [] : undefined
      const steals = { hq: 0, rd: 0, archives: 0, remote: 0 }
      let wins = 0,
        stalls = 0,
        flatlines = 0,
        loserAtFive = 0,
        turns = 0,
        exposed = 0,
        naked = 0,
        undefended = 0,
        steps = 0,
        ms = 0
      for (let i = 0; i < samples; i++) {
        const seed = [prefix, c, r, i].join('-')
        const m = new Match(seed, lists[c], lists[r])
        const mem: Record<Side, Memory> = { corp: {}, runner: {} }
        let decisions = 0
        while (!m.winner) {
          if (++decisions > maxDecisions) {
            if (mode === 'bb' && reference !== choose && outcomes && process.env.RECORD_BASELINE_STALLS === '1') {
              console.error('Baseline stall ' + seed + ' ' + level)
              break
            }
            throw Error('Possible stall ' + seed + ' ' + mode)
          }
          const seat = m.actingSeat
          const v = m.project(seat)
          const list = level === 'hard' ? lists[seat === 'corp' ? r : c].cards : undefined
          const t = performance.now(),
            key = agent[seat](v, level, mem[seat], list, true, policyRoll(seed, v, m.decisionNumber, process.env.AI_SALT))
          ms += performance.now() - t
          const a = v.actions.find((a) => a.key === key)!
          if (seed === process.env.TRACE)
            console.error(v.turn, seat, v[seat].clicks, v[seat].credits, v.phase, v.run?.server ?? '', a.label)
          m.apply(seat, key)
          // In the sparring lists a card added to the Runner's score area
          // during a breach is a steal, including the one that ends play.
          const server = v.run?.server
          const added = m.runner.scored.length - v.runner.scored.length
          if (server && added > 0)
            steals[server === 'hq' || server === 'rd' || server === 'archives' ? server : 'remote'] += added
          if (v.active === 'corp' && m.active === 'runner') {
            turns++
            const pending = m.servers.filter((s) => s.root.some((t) => t.card.type === 'agenda'))
            if (pending.length) exposed++
            if (pending.some((s) => !s.ice.length)) naked++
            // Count a turn as undefended if any agenda has no rezzed or
            // affordable ice or Manegarm. Printed costs suffice for these decks.
            if (
              pending.some(
                (s) =>
                  ![...s.ice, ...s.root.filter((q) => q.id === 'manegarm_skunkworks')].some(
                    (t) => t.rezzed || (t.card.cost ?? 0) <= m.corp.credits,
                  ),
              )
            )
              undefended++
          }
        }
        if (!m.winner) {
          stalls++
          outcomes!.push('S')
          continue
        }
        wins += +(m.winner === 'corp')
        if (m.winCondition === 'flatline') flatlines++
        if (m[m.winner === 'corp' ? 'runner' : 'corp'].points >= 5) loserAtFive++
        outcomes?.push(
          m.winCondition === 'flatline' ? 'F' : m.winCondition === 'exhaustion' ? 'E' : m.winner === 'corp' ? 'C' : 'R',
        )
        steps += decisions
      }
      console.log(
        JSON.stringify({
          level,
          mode,
          prefix,
          c,
          r,
          samples,
          ...(stalls ? { stalls } : {}),
          outcomes: outcomes?.join(''),
          wins,
          flatlines,
          loserAtFive,
          turns,
          exposed,
          naked,
          undefended,
          remoteSteals: steals.remote,
          steals,
          steps,
          ms,
        }),
      )
    }
  }
