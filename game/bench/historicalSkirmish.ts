// ./with-bun bun bench/historicalSkirmish.ts 2 historical
// Set BASELINE to an earlier game/ai.ts for paired play against a fixed opponent.
// Select CORP, RUNNER or LEVEL to narrow the run. TRACE=<seed> prints every decision.
// Historical lists use today's Unlimited rules and errata. REBOOT=1 selects
// the published Reboot preconstructed decks and four archived test decks.
// Use DECKS for an external keyed set of lists. PLAYS records voluntary plays.
import { readFileSync } from 'node:fs'
import { loadPilot, skirmish, type Pilots } from './skirmish.ts'
import { validate, type Deck } from '../catalog.ts'
import { constructedPairs, library } from '../lists.ts'
import worlds from './historicalWorlds.json' with { type: 'json' }
import classics from './classicArchetypes.json' with { type: 'json' }
import rebootFixtures from './rebootFixtures.json' with { type: 'json' }

const rounds = Number(process.argv[2] ?? 1)
if (!Number.isSafeInteger(rounds) || rounds < 1) throw Error('Expected positive rounds per pairing')
const prefix = process.argv[3] ?? 'historical'
const { BASELINE, TRACE, CORP, RUNNER, LEVEL = 'hard', CROSS_ERA, CLASSICS, REBOOT, CORP_PILOT, RUNNER_PILOT, DECKS, PLAYS } = process.env
if (LEVEL !== 'easy' && LEVEL !== 'medium' && LEVEL !== 'hard') throw Error('Unknown difficulty')
if (REBOOT && (CROSS_ERA || CLASSICS)) throw Error('Choose Reboot or historical decks')
const earlier = await loadPilot(BASELINE)
const pilots = { corp: await loadPilot(CORP_PILOT), runner: await loadPilot(RUNNER_PILOT) }
const opponents = CROSS_ERA ? /^worlds26-(02|03|06)-/ : /^original-/
const decks: Record<string, Deck> = DECKS ? JSON.parse(readFileSync(DECKS, 'utf8')) : REBOOT
  ? Object.assign(
    Object.fromEntries(Object.entries(library).filter(([key]) => key.startsWith('reboot-precon-'))), rebootFixtures,
  )
  : Object.assign(
    Object.fromEntries(Object.entries(library).filter(([key]) => opponents.test(key))), worlds, CLASSICS ? classics : {},
  )
for (const [key, deck] of Object.entries(decks)) {
  if (REBOOT && !deck.format.startsWith('history:reboot-')) throw Error('Wrong format for ' + key)
  const errors = validate(deck)
  if (errors.length) throw Error(key + ': ' + errors.join(', '))
}
const summary = { deals: 0, decisions: 0, longest: 0, corp: 0, runner: 0, exhausted: 0 }
const netWins = { corp: 0, runner: 0 }

for (let round = 0; round < rounds; round++) {
  for (const [corp, runner] of constructedPairs(decks)) {
    if (CLASSICS === 'only' && (!Object.hasOwn(classics, corp) || !Object.hasOwn(classics, runner))) continue
    if (CROSS_ERA && opponents.test(corp) === opponents.test(runner)) continue
    if ((CORP && !CORP.split(',').includes(corp)) || (RUNNER && !RUNNER.split(',').includes(runner))) continue
    const seed = [prefix, corp, runner, round].join('-')
    if (TRACE && TRACE !== seed) continue
    const play = (pilots: Pilots) => {
      const plays: Record<string, number> = {}
      const result = skirmish(seed, { corp: decks[corp], runner: decks[runner] }, pilots, LEVEL, !!TRACE,
        PLAYS ? { observe(_match, _view, { action }) {
          if (action.kind === 'play' && action.id) plays[action.id] = (plays[action.id] ?? 0) + 1
        } } : undefined)
      summary.decisions += result.decisions
      summary.longest = Math.max(summary.longest, result.decisions)
      return PLAYS ? { ...result, plays } : result
    }

    const both = play(pilots)
    summary.deals++
    if (both.winner === 'corp' || both.winner === 'runner') summary[both.winner]++
    if (both.condition === 'exhaustion') summary.exhausted++
    if (BASELINE) {
      const old = play({ corp: earlier, runner: earlier })
      const newCorp = play({ corp: pilots.corp, runner: earlier })
      const newRunner = play({ corp: earlier, runner: pilots.runner })
      netWins.corp += Number(newCorp.winner === 'corp') - Number(old.winner === 'corp')
      netWins.runner += Number(newRunner.winner === 'runner') - Number(old.winner === 'runner')
      console.log(JSON.stringify({ seed, corp, runner, both, old, newCorp, newRunner }))
    } else console.log(JSON.stringify({ seed, corp, runner, both }))
  }
}
if (!summary.deals) throw Error('No matching deals')
console.log(JSON.stringify({ ...summary, ...(BASELINE && { netWins }) }))
