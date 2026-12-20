/**
 * Paired legal prefixes for Direct Access on the unmodified training lists.
 * Start both branches on the same deal and compare a basic R&D run with
 * blanking both identities for just that run. Exercise the next live trigger.
 *
 * node --experimental-strip-types bench/rust/identity_probe.ts --tensors
 * Defaults to both pools and rounds 0 through 7. Use --pool standard or
 * --pool varied and repeated --round N options to focus a replay.
 * --reactions selects two additional varied deals for Âu Cơ and Reality Plus.
 * --corps pairs every Open Corp identity with the same Zahya registration.
 * Pipe stdout to trace7-sim verify -. These prefixes intentionally truncate
 * at the following Corp action. Inspect unsupported, mismatches and tensors.
 */
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { cards, validate, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'

type Pool = 'standard' | 'varied'
type Pair = [Deck, Deck]
type Ice = 'anemone' | 'ping'
const event = 'direct_access'
const tao = 'tao_salonga_telepresence_magician'
const hoshiko = 'hoshiko_shiro_untold_protagonist'

// Inspect the initial deal only to select a fixture. No reordering, edits
// to a match, or referee state in the policy. The first card is drawn by
// the Corp, leaving a stealable agenda on top for each planned Tao offer.
function opening(pair: Pair, seed: string, ice?: Ice) {
  const swap = pair[1].identity === tao
  for (let index = 0; index < 8192; index++) {
    const g = new Match(seed + '/' + index, ...pair, undefined, undefined, false, pair[0].format,
      { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
    if (!g.runner.hand.some(p => p.id === event)) continue
    if (ice && !g.corp.hand.some(p => p.id === ice)) continue
    // The tag from the first steal precedes a second tag at HQ. For damage
    // isolate Anemone from unrelated agenda triggers on subsequent accesses.
    if (ice === 'ping' && g.corp.deck[1].id !== 'tomorrows_headline') continue
    if (ice === 'anemone' && (g.corp.deck[1].id === 'fujii_asset_retrieval' || g.corp.deck[2].card.type === 'agenda')) continue
    if (swap && g.corp.hand.filter(p => p.card.type === 'ice').length < 2) continue
    if (g.corp.deck.slice(1, swap ? 3 : 2).every(p =>
      p.card.type === 'agenda' && p.id !== 'sds_drone_deployment')) return { seed, index, mode: 'policy' as const }
  }
  throw Error('No suitable opening for ' + seed)
}

function branch(pair: Pair, deal: ReturnType<typeof opening>, direct: boolean, tensors: boolean, ice?: Ice) {
  const runner = pair[1].identity
  // For Hoshiko, the single access must still count when the turn ends.
  const runs = runner === hoshiko && !ice ? 1 : 2
  const stats = { starts: [] as number[], steals: [] as number[], offers: [] as number[],
    accesses: [0, 0], power: 0, flipped: false, shuffle: -1, boundary: -1 }
  let installed = 0, step = -1
  function choose(v: View) {
    step++
    const { actions, phase, side } = v
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    if (phase === 'mulligan') return find('keep')
    if (ice && side === 'corp') {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id === ice)
      if (rez >= 0) return rez
      if (phase === 'choice' && v.focus?.id === 'anemone') return find('select')
    }
    if (phase === 'action' && side === 'corp') {
      if (v.turn > 1) {
        stats.boundary = step
        stats.power = v.corp.identity.counters?.power ?? 0
        stats.flipped = !!v.runner.identity.face
      } else if (ice && !installed) {
        installed++
        const server = ice === 'ping' ? 'hq' : 'rd'
        return actions.findIndex(a => a.kind === 'play' && a.server === server && a.id === ice)
      } else if (runner === tao && installed < 2) {
        const server = installed++ ? 'archives' : 'hq'
        return actions.findIndex(a => a.kind === 'play' && a.server === server && a.id && cards[a.id].type === 'ice')
      }
    }
    if (phase === 'action' && side === 'runner' && stats.starts.length < runs) {
      const play = direct && !stats.starts.length
      const server = ice === 'ping' && stats.starts.length ? 'hq' : 'rd'
      stats.starts.push(step)
      return actions.findIndex(a => play ? a.kind === 'play' && a.id === event : a.kind === 'run' && a.server === server)
    }
    if (phase === 'choice' && v.focus?.id === event) {
      const rd = actions.findIndex(a => a.mode === 'rd')
      if (rd >= 0) return rd
      stats.shuffle = step
      return actions.findIndex(a => a.answer === false)
    }
    if (phase === 'choice' && v.focus?.id === runner) {
      // Record the run on which the identity requests a decision, including
      // both of Tao's ice targets. Spend once-per-turn bonuses when offered.
      stats.offers.push(stats.starts.length)
      return actions.findIndex(a => a.answer === true || a.kind === 'select')
    }
    if (phase === 'access') {
      stats.accesses[stats.starts.length - 1]++
      const steal = actions.findIndex(a => a.access === 'steal')
      if (steal >= 0) {
        stats.steals.push(step)
        return steal
      }
      return actions.findIndex(a => a.access === 'leave')
    }
    for (const kind of ['continue', 'pass', 'credit', 'end-turn']) if (find(kind) >= 0) return find(kind)
    const decline = actions.findIndex(a => a.answer === false || a.mode === 'decline')
    return decline >= 0 ? decline : 0
  }
  const picks: number[] = []
  for (const row of trace(pair, { ...deal, limit: 150 }, choose)) {
    if (row.type === 'step') picks.push(row.choice)
    if (stats.boundary >= 0) break
  }
  if (stats.boundary < 0 || stats.starts.length !== runs || stats.steals.length < (runner === tao ? 2 : 1) ||
      direct !== (stats.shuffle >= 0)) throw Error('Incomplete identity probe for ' + deal.seed)
  let i = 0
  const rows = Array.from(trace(pair, { ...deal, limit: picks.length, tensors, liveIce: tensors,
    subroutines: tensors, captions: tensors }, () => picks[i++]))
  if (i !== picks.length || rows.at(-1)?.type !== 'end') throw Error('Incomplete replay for ' + deal.seed)
  return { direct, ...stats, rows }
}

export function* probe(pool: Pool, round: number, tensors = false, reactions = false) {
  const pairs = matchups(pool, round).filter(([, runner]) => runner.cards[event])
  if (!pairs.length) throw Error('Missing Direct Access registration in ' + pool + ' round ' + round)
  // Opponent rotation can visit a registration twice within one pass.
  for (const [i, pair] of pairs.entries()) {
    if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid registration')
    let ice: Ice | undefined
    if (reactions) {
      if (pair[0].identity === 'au_co_the_gold_standard_in_clones') ice = 'anemone'
      else if (pair[0].identity === 'nbn_reality_plus') ice = 'ping'
      else throw Error('Use --reactions with varied rounds 6 and 7')
    }
    const seed = 'blank/' + pool + '/' + round + (i ? '/pair-' + i : '') + (ice ? '/ice' : '')
    const deal = opening(pair, seed, ice)
    yield branch(pair, deal, false, tensors, ice)
    yield branch(pair, deal, true, tensors, ice)
  }
}

// Freeze the Runner and visit every Open Corp identity exactly once. The
// starter-only Corporation cannot legally face this Direct Access list.
const corpRound = 2
function* corps(tensors = false) {
  const pairs = matchups('varied', corpRound)
  const runner = pairs.find(([, r]) => r.identity === 'zahya_sadeghi_versatile_smuggler' && r.cards[event])?.[1]
  if (!runner || validate(runner).length) throw Error('Missing legal Zahya registration')
  for (const card of Object.values(cards)) {
    if (card.type !== 'identity' || card.side !== 'corp' || !card.formats.includes('open')) continue
    const corp = pairs.find(([c]) => c.identity === card.id)?.[0]
    if (!corp || !canPair(corp, runner) || validate(corp).length) throw Error('No legal pair for ' + card.id)
    const pair: Pair = [corp, runner]
    const deal = opening(pair, 'blank/corp/' + card.id)
    yield branch(pair, deal, false, tensors)
    yield branch(pair, deal, true, tensors)
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    pool: { type: 'string' }, round: { type: 'string', multiple: true }, tensors: { type: 'boolean' },
    reactions: { type: 'boolean' }, corps: { type: 'boolean' },
  } })
  if (values.corps && (values.pool || values.round || values.reactions)) throw Error('Use --corps on its own or with --tensors')
  const defaults = values.reactions ? [6, 7] : Array.from({ length: 8 }, (_, i) => i)
  const rounds = values.corps ? [corpRound] : values.round?.map(Number) ?? defaults
  const filter = values.pool ?? (values.reactions || values.corps ? 'varied' : undefined)
  if (new Set(rounds).size !== rounds.length) throw Error('Duplicate round')
  if (values.pool && !['standard', 'varied'].includes(values.pool)) throw Error('Expected standard or varied')
  for (const round of rounds) for (const pool of ['standard', 'varied'] as const) {
    if (filter && filter !== pool) continue
    const cases = values.corps ? corps(values.tensors) : probe(pool, round, values.tensors, values.reactions)
    for (const { rows, ...stats } of cases) {
      const header = rows[0]
      if (header.type !== 'game') throw Error('Missing game')
      console.error(JSON.stringify({ pool, round, seed: header.seed, corp: header.corp.identity,
        runner: header.runner.identity, ...stats }))
      for (const row of rows) if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  }
}
