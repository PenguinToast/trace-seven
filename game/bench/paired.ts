// From game/: BASELINE=/path/to/old/game/ai.ts OPPONENTS='medium hard' ./with-bun bun bench/paired.ts 4 holdout
// Optional CORP, RUNNER and SEATS filters take comma- or space-separated keys.
// CARD restricts play to pairings containing that card or identity.
// EXTRA_DISCOUNTS=1 adds validated Endurance and Poison Vial variants.
// EXTRA_ENGINES=1 changes the agenda or asset mix in four more Corp lists.
// EXTRA_SCORING=1 adds alternative scoring operations and income-only remote payoffs.
// EXTRA_ASSETS=1 swaps one playset in each of four Corp lists.
// OPPONENT_POLICY can keep a historical opponent fixed when comparing two newer pilots.
// CORP_REVIEW=1 replays changed Corp results with just the first change reverted.
// Each JSON line compares Hard against the same opponent on the same deals.
import { resolve } from 'node:path'
import { choose, type Context, type Difficulty, type Memory } from '../ai.ts'
import { exposedIncome } from '../ai/corp/install.ts'
import { defaultServer } from '../ai/corp/scoring.ts'
import { breakPool } from '../ai/breakDiscounts.ts'
import { cardHints } from '../registry.ts'
import { planBreak } from '../ai/encounters.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { isAgenda, remote } from '../ai/shared.ts'
import { rank } from '../ai/policy.ts'
import { policyRoll } from '../policyRoll.ts'
import { cards } from '../catalog.ts'
import { scoringLists, substitutePlaysets } from './scoringLists.ts'
import { Match } from '../engine.ts'
import { constructedPairs, library as presets } from '../lists.ts'
import { levels, sides } from '../protocol.ts'
import type { Action, Side, Winner } from '../types.ts'

const samples = Number(process.argv[2] ?? 1), prefix = process.argv[3] ?? 'paired'
if (!Number.isSafeInteger(samples) || samples < 1) throw Error('Expected positive samples per pairing')
if (!process.env.BASELINE) throw Error('Set BASELINE to the earlier ai.ts')
const baseline: typeof choose = (await import(resolve(process.env.BASELINE))).choose
const fixed: typeof choose = process.env.OPPONENT_POLICY
  ? (await import(resolve(process.env.OPPONENT_POLICY))).choose : baseline
if (typeof baseline !== 'function' || typeof fixed !== 'function') throw Error('Expected a policy exporting choose')

function select<T extends string>(name: string, choices: readonly T[], fallback = choices) {
  if (!process.env[name]) return fallback
  const keys = new Set(process.env[name].trim().split(/[\s,]+/))
  const selected = choices.filter(k => keys.has(k))
  if (selected.length !== keys.size) throw Error('Unknown ' + name + ' filter: ' + process.env[name])
  return selected
}
const opponents = select<Difficulty>('OPPONENTS', levels, ['hard'])
const seats = select('SEATS', sides)
// Include scarce effects without changing the historical sample or any playable preset.
const library = { ...presets, ...(process.env.EXTRA_SCORING === '1' ? scoringLists() : {}) }
function substitute(base: string, replace: string, add: string, format = presets[base].format) {
  library['bench-' + add] = substitutePlaysets(base, { [replace]: add }, format)
}
if (process.env.EXTRA_DISCOUNTS === '1') {
  substitute('adv-shaper', 'pantograph', 'endurance', 'open')
  substitute('nrdb99237', 'pinhole_threading', 'poison_vial', 'standard')
}
if (process.env.EXTRA_ASSETS === '1') {
  substitute('nrdb92415', 'virtual_service_agent', 'palisade')
  substitute('nrdb92328', 'phat_gioan_baotixita', 'b_1001')
  substitute('adv-nbn', 'funhouse', 'virtual_service_agent')
  substitute('blackout', 'regolith_mining_license', 'federal_fundraising')
}
if (process.env.EXTRA_ENGINES === '1') {
  substitute('nrdb92328', 'false_lead', 'sting')
  substitute('nrdb92328', 'cohort_guidance_program', 'reaper_function')
  substitute('nrdb99046', 'tiered_subscription', 'nico_campaign')
  substitute('nrdb99046', 'spin_doctor', 'regolith_mining_license')
}
const decks = (s: Side) => select(s.toUpperCase(), Object.keys(library).filter(k => library[k].side === s))
const corps = decks('corp'), runners = decks('runner')
const card = process.env.CARD
const includesCard = (k: string) => !card || library[k].identity === card || library[k].cards[card] > 0
const pairs = [
  ['starter-corp', 'starter-runner'], ['boosted-corp', 'boosted-runner'], ...constructedPairs(library),
].filter(([c, r]) => corps.includes(c) && runners.includes(r) && (includesCard(c) || includesCard(r)))
if (!pairs.length) throw Error('No compatible deck pairs')

const tally = () => ({ deals: 0, decisions: 0, changedDeals: 0, changedDecisions: 0, firstChanges: 0 })
const counters = () => ({
  all: tally(), agendaHeavyHQ: tally(), uncheckedRemote: tally(),
  charged: tally(), discount: tally(), leechEncounter: tally(),
  discountAvailable: tally(), discountPlanned: tally(), discountEncounter: tally(),
  exposedAsset: tally(), exposedIncome: tally(),
  recovery: tally(), fundedRecovery: tally(),
})
type Category = keyof ReturnType<typeof counters>

// These groups can overlap. A cheaper break is an opportunity, not proof
// that Leech caused a change or that the rest of the server is passable.
function opportunities(x: Context, played: Action) {
  const { v } = x
  const groups: Category[] = ['all']
  if (v.side === 'corp' && v.actions.filter(a => a.pickPurpose === 'recover').length >= 2) {
    groups.push('recovery')
    if (v.corp.credits >= 10) groups.push('fundedRecovery')
  }
  if (v.side === 'runner' && v.phase === 'encounter-ice') {
    if (v.actions.some(a => a.id === 'leech')) groups.push('leechEncounter')
    if (v.actions.some(a => cardHints[a.id ?? '']?.discount)) groups.push('discountEncounter')
  }
  // Optional encounter triggers arrive as yes/no choices before paid abilities.
  if (v.side === 'runner' && v.phase === 'choice' && v.run?.ice &&
      cardHints[v.focus?.id ?? '']?.discount?.onEncounter && v.actions.some(a => a.answer))
    groups.push('discountEncounter')
  if (v.phase !== 'action' || !v[v.side].clicks || v.active !== v.side) return groups
  if (v.side === 'corp' && v.corp.hand.length && v.corp.hand.filter(isAgenda).length * 2 >= v.corp.hand.length)
    groups.push('agendaHeavyHQ')
  if (v.side === 'runner' && v.servers.some(s => remote(s) && x.m.reached?.[s.id] && x.m.runs?.[s.id] === 1 &&
      s.root.length === 1 && !s.root[0].id && !x.m.checked?.includes(s.root[0].uid))) groups.push('uncheckedRemote')
  if (v.side === 'corp' && played.kind === 'play' && played.server && played.id &&
      cards[played.id]?.type === 'asset' && !x.server(played.server)?.ice.length) {
    groups.push('exposedAsset')
    const card = x.face(played.card)
    if (card && exposedIncome(x, x.server(played.server) ?? defaultServer, card)) groups.push('exposedIncome')
  }
  const pool = breakPool(x)
  if (pool.tools.length) {
    groups.push('discountAvailable')
    const charged = v.rig.filter(f => f.id === 'leech' && f.counters?.virus)
    if (charged.length) groups.push('charged')
    const used = new Set<string>()
    for (const s of v.servers) for (const f of s.ice) {
      if (!f.id) continue
      for (const uid of Object.keys(planBreak(x, f, s, '', pool).used)) used.add(uid)
    }
    if (used.size) groups.push('discountPlanned')
    if (charged.some(t => used.has(t.uid))) groups.push('discount')
  }
  return groups
}

function compare(c: string, r: string, seat: Side, opponent: Difficulty) {
  const coverage = counters()
  const reads = { imports: 0, belowFour: 0, exhausted: 0, tagPlan: 0, centralEvents: 0 }
  const changes = []
  const offers: Record<string, ReturnType<typeof tally>> = {}
  let improved = 0, worsened = 0, bothWon = 0, bothLost = 0
  for (let i = 0; i < samples; i++) {
    const seed = [prefix, c, r, i].join('-')
    const seen = new Set<Category>(), changed = new Set<Category>()
    const signals = new Set<keyof typeof reads>()
    const offered = new Set<string>(), reconsidered = new Set<string>()
    let first: { seed: string; step: number; turn: number; groups: Category[]; before: string; after: string } | undefined
    let original: Action | undefined
    // Measure the candidate on every baseline menu. Update its separate
    // memory with the action actually played, even after a disagreement.
    const play = (candidate: boolean, revertFirst = false): Winner => {
      const game = new Match(seed, library[c], library[r])
      const memory: Record<Side, Memory> = { corp: {}, runner: {} }, shadow: Memory = {}
      for (let step = 1; !game.winner; step++) {
        if (step > 4000) throw Error(`Stall ${seed} ${seat} vs ${opponent} candidate=${candidate}`)
        const side = game.actingSeat, v = game.project(side)
        const policy = side !== seat ? fixed : candidate ? choose : baseline
        const list = library[side === 'corp' ? r : c].cards
        const level = side === seat ? 'hard' : opponent
        // Use the same decision history on both branches. In particular,
        // do not let choose record an action we are about to override.
        if (revertFirst && step === first?.step) {
          const actual = v.actions.find(a => a.key === original?.key)
          if (!actual || side !== seat) throw Error('Diverged before intervention on ' + seed)
          const x = observeDecision(v, 'hard', memory[side], list)
          rememberAction(x, actual, memory[side])
          game.apply(side, actual.key)
          continue
        }
        const roll = policyRoll(seed, v, game.decisionNumber, process.env.AI_SALT)
        const key = policy(v, level, memory[side], level === 'hard' ? list : undefined, true, roll)
        if (!candidate && side === seat) {
          const x = observeDecision(v, 'hard', shadow, list)
          const actual = v.actions.find(a => a.key === key)!
          const proposed = rank(x, undefined, roll)!.action
          const groups = opportunities(x, actual)
          // Seeing the list must not count as observing copies in play.
          if (x.opponent) {
            const { seen, spent, remaining, tagPlan, expectedExtraAccesses } = x.opponent
            for (const id in seen) if (seen[id] > (list[id] ?? 0))
              throw Error('Counted too many copies of ' + id + ' on ' + seed + ' at ' + step)
            if (spent) signals.add('imports')
            if (remaining < 4) signals.add('belowFour')
            if (!remaining) signals.add('exhausted')
            if (tagPlan) signals.add('tagPlan')
            if (side === 'corp' && (expectedExtraAccesses('rd') || expectedExtraAccesses('hq'))) signals.add('centralEvents')
          }
          if (groups.includes('discountEncounter')) {
            const ids = new Set(v.actions.map(a => a.id))
            if (v.focus?.id && cardHints[v.focus.id]?.discount?.onEncounter) ids.add(v.focus.id)
            for (const id of ids) if (id && cardHints[id]?.discount) {
              const t = offers[id] ??= tally()
              offered.add(id)
              t.decisions++
              if (key !== proposed.key) {
                reconsidered.add(id)
                t.changedDecisions++
                if (!first) t.firstChanges++
              }
            }
          }
          for (const k of groups) {
            const t = coverage[k]
            seen.add(k)
            t.decisions++
            if (key !== proposed.key) {
              changed.add(k)
              t.changedDecisions++
              if (!first) t.firstChanges++
            }
          }
          if (!first && key !== proposed.key) {
            original = actual
            first = { seed, step, turn: v.turn, groups, before: actual.label, after: proposed.label }
          }
          rememberAction(x, actual, shadow)
        }
        game.apply(side, key)
      }
      return game.winner
    }
    const before = play(false) === seat
    // If every action matched, deterministic play follows the same line.
    const after = first ? play(true) === seat : before
    if (first) {
      const revertedWin = seat === 'corp' && process.env.CORP_REVIEW === '1' && before !== after
        ? play(true, true) === seat : undefined
      changes.push({ ...first, beforeWin: before, afterWin: after, revertedWin })
    }
    for (const signal of signals) reads[signal]++
    for (const id of offered) offers[id].deals++
    for (const id of reconsidered) offers[id].changedDeals++
    for (const k of seen) coverage[k].deals++
    for (const k of changed) coverage[k].changedDeals++
    if (before && after) bothWon++
    else if (before) worsened++
    else if (after) improved++
    else bothLost++
  }
  return { c, r, seat, opponent, prefix, samples, bothWon, bothLost, improved, worsened,
    net: improved - worsened, coverage, reads, offers, changes }
}

// Keep detailed JSONL on stdout and a compact per-seat report on stderr.
for (const opponent of opponents) {
  for (const seat of seats) {
    let changed = 0, gained = 0, lost = 0
    for (const [c, r] of pairs) {
      const row = compare(c, r, seat, opponent)
      changed += row.coverage.all.changedDeals
      gained += row.improved
      lost += row.worsened
      console.log(JSON.stringify(row))
    }
    console.error(`${seat} vs ${opponent}: ${changed}/${pairs.length * samples} deals changed, ` +
      `${gained} wins gained, ${lost} lost, net ${gained - lost}`)
  }
}
