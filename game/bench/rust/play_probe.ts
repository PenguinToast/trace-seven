/**
 * Exercise one real hand play per operation/event on validated Open decks.
 * The setup uses legal openings, actions and manual timing. The trace includes
 * the first normal action after resolution (or the terminal state). For
 * lockdowns and In the Groove it also follows one relevant later action.
 * A matched prefix is evidence only for the particular branch exercised.
 *
 * From game/:
 * node --experimental-strip-types bench/rust/play_probe.ts --card myoshu --tensors
 * node --experimental-strip-types bench/rust/play_probe.ts --verify bench/rust/target/release/trace7-sim.exe --tensors
 * Default stdout is privileged oracle JSONL with a coverage summary on stderr.
 * --verify instead emits one JSON report and exits 1 on gaps or differences.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, decks, cardLegality, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { Side, View } from '../../types.ts'
import { trace } from './oracle.ts'

export const playable = Object.values(cards)
  .filter(c => c.type === 'event' || c.type === 'operation').map(c => c.id).sort()

type Pair = [Deck, Deck]
function registration(id: string): Pair {
  if (!playable.includes(id)) throw Error('Expected an event or operation ID: ' + id)
  // Keep the starter identities, agenda total and deck sizes. Reserve influence
  // for the target, and include enough ways to meet its play restrictions.
  const corp: Deck = { ...decks.built, format: 'open', cards: { ...decks.built.cards, afshar: 3, kessleroid: 3 } }
  delete corp.cards.ping
  delete corp.cards.seamless_launch
  const runner: Deck = { ...decks.docklands, format: 'open', cards: {
    ...decks.docklands.cards, transfer_of_wealth: 3, mayfly: 3, docklands_pass: 3, t400_memory_diamond: 3,
  } }
  delete runner.cards.red_team
  delete runner.cards.verbal_plasticity
  delete runner.cards.unity
  const owner = cards[id].side === 'corp' ? corp : runner
  if (!owner.cards[id]) {
    owner.cards[id] = Math.min(cards[id].copies, 3)
    while (owner.cards[id] > 1 && validate(owner).length) owner.cards[id]--
  }
  const errors = [...validate(corp), ...validate(runner)]
  if (!canPair(corp, runner) || errors.length) throw Error('Invalid registration for ' + id + ': ' + errors.join(', '))
  return [corp, runner]
}

type Task = { kind: 'play' | 'run' | 'advance' | 'draw'; card?: string; server?: string; turn?: number }
type Setup = {
  corp?: Task[]; runner?: Task[]
  keep?: string; discard?: string; minTurn?: number
  score?: boolean; rez?: boolean; follow?: Task
}
const put = (card: string, server?: string): Task => ({ kind: 'play', card, server })
const run = (server: string): Task => ({ kind: 'run', server })
const advance: Task = { kind: 'advance' }, draw: Task = { kind: 'draw' }
const tag = put('transfer_of_wealth'), hardware = put('t400_memory_diamond'), job = put('telework_contract')
const asset = put('regolith_mining_license', 'new'), office = put('offworld_office', 'new')
const ice = put('ice', 'hq'), steal = run('remote1')
const centrals = [run('hq'), run('rd'), run('archives')]

// Prepare targets even for effects the rules legally allow to do nothing.
function setup(id: string): Setup {
  switch (id) {
    case 'argus_crackdown': return { corp: [ice], follow: run('hq') }
    case 'next_activation_command': return { corp: [put('palisade', 'hq')], follow: run('hq'), rez: true }
    case 'hyoubu_precog_manifold': return { follow: run('hq') }
    case 'napd_cordon': return { corp: [office], follow: steal }
    case 'sync_rerouting': return { follow: run('archives') }
    case 'in_the_groove': return { follow: job }
    case 'backroom_machinations': case 'bigger_picture': case 'hypoxia': case 'end_of_the_line':
      return { runner: [tag] }
    case 'retribution': return { runner: [hardware, tag] }
    case 'unleash': return { corp: [ice], runner: [tag] }
    case 'trust_operation': return { runner: [job, tag], discard: 'ice' }
    case 'shipment_from_vladisibirsk': return { corp: [office], runner: [tag, tag] }
    case 'ip_enforcement': return { corp: [put('superconducting_hub', 'new')], runner: [steal, tag] }
    case 'active_policing': case 'bring_them_home': case 'distributed_tracing': case 'oppo_research':
      return { corp: [office], runner: [steal] }
    case 'game_over': return { corp: [office], runner: [hardware, steal] }
    case 'complete_image': return { corp: [put('send_a_message', 'new')], runner: [steal] }
    case 'measured_response': return { corp: [office, put('orbital_superiority', 'new')], runner: [steal, run('remote2')] }
    case 'reprise': return { corp: [office, ice], runner: [steal] }
    case 'scapenet': return { runner: [hardware, run('archives')] }
    case 'focus_group': case 'public_trail': case 'mutual_favor': return { runner: [run('archives')] }
    case 'deep_dive': return { runner: centrals }
    case 'chain_reaction': return { corp: [asset, ice], runner: [job, { ...centrals[0], turn: 2 }, ...centrals.slice(1)] }
    case 'myoshu': case 'neurospike':
      return { corp: [office, advance, advance, advance, advance], score: true }
    case 'big_deal': case 'business_as_usual': case 'touch_ups': return { corp: [office] }
    case 'seamless_launch': return { corp: [office], minTurn: 2 }
    case 'flood_the_market': case 'fully_operational': return { corp: [office, put('ice', 'remote1')] }
    case 'digital_rights_management': return { minTurn: 2 }
    case 'realloc': return { corp: [put('palisade', 'hq'), put('whitespace', 'rd')], runner: centrals.slice(0, 2), rez: true }
    case 'mutually_assured_destruction': return { corp: [asset], rez: true }
    case 'reanimation_protocol': case 'retirement_plan': return { discard: 'ice', minTurn: 2 }
    case 'corporate_hospitality': case 'armed_asset_protection': return { corp: [put('hedge_fund')] }
    case 'scapegoat': return { runner: [hardware] }
    case 'extract': case 'pinhole_threading': return { corp: [asset] }
    case 'charm_offensive': return { corp: [asset, draw], discard: 'regolith_mining_license', rez: true }
    case 'isolation': case 'sell_out': return { runner: [job] }
    case 'spec_work': case 'rejig': return { runner: [put('marjanah')] }
    case 'scrounge': return { runner: [draw], discard: 'program', minTurn: 2 }
    case 'privileged_access': return { runner: [draw], discard: 'resource', minTurn: 2 }
    case 'harmony_ar_therapy': case 'katorga_breakout': return { runner: [put('sure_gamble')] }
    case 'rigging_up': case 'illumination': case 'window_of_opportunity': return { keep: 'marjanah' }
    case 'bravado': case 'into_the_depths': case 'kompromat': case 'tailgate': case 'tread_lightly':
      return { corp: [ice] }
    case 'shred': case 's_dobrado': return { corp: [put('palisade', 'hq')], rez: true }
    case 'take_a_dive': case 'raindrops_cut_stone': return { corp: [put('tithe', 'hq')], rez: true }
    case 'spree': return { corp: [asset] }
    default: return {}
  }
}

function matches(id: string | null | undefined, card: string) {
  return !!id && (id === card || cards[id].type === card)
}

// Referee data is used solely to pick a reproducible legal fixture. The
// action policy below sees only the projection available to the acting side.
function opening(pair: Pair, id: string, plan: Setup) {
  const needs = (side: Side) => {
    const ids = (plan[side] ?? []).flatMap(t => t.card ? [t.card] : [])
    if (cards[id].side === side) ids.push(id)
    if (side === 'runner' && plan.keep) ids.push(plan.keep)
    if (side === 'runner' && plan.follow?.card) ids.push(plan.follow.card)
    if (side === discardSide(id) && plan.discard) ids.push(plan.discard)
    return (hand: (string | null)[]) => {
      const left = hand.slice()
      for (const card of ids) {
        const i = left.findIndex(k => matches(k, card))
        if (i < 0) return false
        left.splice(i, 1)
      }
      return true
    }
  }
  const corp = needs('corp'), runner = needs('runner')
  for (let index = 0; index < 4096; index++) {
    const options = { seed: 'play/' + id, index, mode: 'economy' as const }
    for (const row of trace(pair, { ...options, limit: 1 })) {
      if (row.type !== 'step') continue
      if (corp(row.state.corp.hand) && runner(row.state.runner.hand)) return options
      break
    }
  }
}

function discardSide(id: string) {
  return id === 'charm_offensive' ? 'corp' : cards[id].side
}

function script(id: string, plan: Setup) {
  let step = -1
  const pending = { corp: [...plan.corp ?? []], runner: [...plan.runner ?? []] }
  const stats = { play: -1, after: -1, follow: -1, boundary: -1, score: -1, discard: -1, blocked: '' }
  const ready = (turn: number) => !pending.corp.length && !pending.runner.length &&
    (!plan.discard || stats.discard >= 0) && (!plan.score || stats.score >= 0) && turn >= (plan.minTurn ?? 1)
  function choose(v: View) {
    step++
    const { actions, phase, side, turn } = v
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const locate = (task: Task) => actions.findIndex(a => a.kind === task.kind &&
      (!task.server || a.server === task.server) && (!task.card || matches(a.id, task.card)))
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action' && !v.run) {
      if (stats.play >= 0) {
        if (stats.after < 0) stats.after = step
        if (!plan.follow) stats.boundary = step
        else if (stats.follow < 0 && side === 'runner' && v.runner.clicks) {
          const i = locate(plan.follow)
          if (i < 0) stats.blocked = 'missing follow-up ' + JSON.stringify(plan.follow)
          else {
            stats.follow = step
            return i
          }
        } else if (stats.follow >= 0 && side === cards[id].side) {
          // The Corp's first normal action after the other side's run also
          // tests the lockdown's expiry at the start of the next Corp turn.
          stats.boundary = step
        }
      } else if (v[side].clicks > 0) {
        const task = pending[side][0]
        if (task && turn >= (task.turn ?? 1)) {
          const i = locate(task)
          if (i >= 0) {
            pending[side].shift()
            return i
          }
          stats.blocked = 'missing setup action ' + JSON.stringify(task)
        } else if (side === cards[id].side && ready(turn)) {
          const i = actions.findIndex(a => a.kind === 'play' && a.id === id)
          if (i >= 0) {
            stats.play = step
            return i
          }
          if (!v[side].hand.some(f => f.id === id)) stats.blocked = 'target left hand during setup'
          else if (v[side].credits >= (cards[id].cost ?? 0) && v[side].clicks >= 3)
            stats.blocked = 'play not offered after setup'
        }
      }
      if (find('credit') >= 0) return find('credit')
      if (find('end-turn') >= 0) return find('end-turn')
    }
    if (plan.rez && find('rez') >= 0) return find('rez')
    if (stats.play < 0) {
      if (plan.score && find('score') >= 0) {
        stats.score = step
        return find('score')
      }
      if (actions[0].pickPurpose === 'discard') {
        if (plan.discard && stats.discard < 0 && side === discardSide(id)) {
          const pick = actions.findIndex(a => matches(a.id, plan.discard!))
          if (pick >= 0) {
            stats.discard = step
            return pick
          }
          stats.blocked = 'required discard absent'
        }
        const other = actions.findIndex(a => a.id !== id && !pending[side].some(t => t.card && matches(a.id, t.card)))
        if (other >= 0) return other
      }
    }
    for (const kind of ['continue', 'pass', 'end-turn']) {
      const i = find(kind)
      if (i >= 0) return i
    }
    if (phase === 'access') {
      const choice = actions.findIndex(a => a.access === 'steal' || a.access === 'leave')
      if (choice >= 0) return choice
    }
    if (stats.play >= 0) {
      if (id === 'ip_enforcement') {
        const one = actions.findIndex(a => a.mode === 1)
        if (one >= 0) return one
      }
      if (id === 'game_over') {
        const target = actions.findIndex(a => a.mode === 'hardware')
        if (target >= 0) return target
      }
      // Choose the installed-card branch over removing zero bad publicity.
      if (id === 'scapegoat' && side === 'runner' && actions.length === 2) return 1
      // Favor a real install or run over passing an optional offer.
      const hq = actions.findIndex(a => a.mode === 'hq' || a.server === 'hq')
      if (hq >= 0) return hq
      const select = actions.findIndex(a => a.kind === 'select')
      if (select >= 0) return select
      const use = actions.findIndex(a => a.answer === true)
      if (use >= 0) return use
      const pick = actions.findIndex(a => a.kind === 'choice' && a.id)
      if (pick >= 0) return pick
    }
    const decline = actions.findIndex(a => a.mode === 'decline' || a.answer === false)
    return decline < 0 ? 0 : decline
  }
  return { stats, choose }
}

export function probe(id: string, tensors = false) {
  const pair = registration(id), plan = setup(id)
  const openingSeed = opening(pair, id, plan)
  const meta = { id, type: cards[id].type, banned: cardLegality(cards[id], 'standard') === 'banned' }
  const { stats, choose } = script(id, plan)
  if (!openingSeed) return { ...meta, ...stats, blocked: 'opening search exhausted', rows: [], steps: 0 }
  // Re-run the exact prefix to include the chance tape and final state after
  // the last selection. Hitting a search/step bound is never proof of illegality.
  let limit = 260
  for (const row of trace(pair, { ...openingSeed, limit }, choose)) {
    if (row.type === 'step' && (stats.boundary >= 0 || stats.blocked)) {
      limit = row.step + 1
      break
    }
  }
  const replay = script(id, plan)
  const rows = Array.from(trace(pair, { ...openingSeed, limit, tensors }, replay.choose), row =>
    row.type === 'game' ? { ...row, mode: 'play', target: id, playStep: stats.play,
      afterStep: stats.after, followStep: stats.follow, boundaryStep: stats.boundary } : row)
  if (JSON.stringify(stats) !== JSON.stringify(replay.stats)) throw Error('Unstable probe for ' + id)
  const end = rows.at(-1)!
  if (end.type !== 'end') throw Error('Missing final state for ' + id)
  if (!stats.blocked && stats.play < 0) stats.blocked = end.truncated ? 'setup limit' : 'ended before play'
  if (stats.boundary < 0 && !stats.blocked && end.truncated) stats.blocked = 'resolution limit'
  return { ...meta, ...stats, rows, steps: end.step }
}

type Probe = ReturnType<typeof probe>
type Stop = {step: number; reason?: string; field?: string}
type Check = {
  games: number; steps: number; truncated: number; complete: number; unsupported: number; mismatched: number
  prefixSteps: number; checkedTensors: number; differentTensors: number
  first: Record<string, Stop>; firstUnsupported: Stop | null; tensorFailures: Stop[]
  cardActions: Record<string, {play?: {matched: number; oracle: number}}>
}

function verify(executable: string, item: Probe, input: string) {
  const result = spawnSync(executable, ['verify', '-'], { input, windowsHide: true, encoding: 'utf8' })
  if (result.error) throw result.error
  if (!result.stdout || (result.status !== 0 && result.status !== 1))
    throw Error('Verifier error for ' + item.id + ': ' + result.stderr)
  const r: Check = JSON.parse(result.stdout)
  const stop = r.firstUnsupported ?? Object.values(r.first)[0]
  const tensor = r.tensorFailures[0]
  const play = r.cardActions[item.id]?.play
  const header = item.rows[0]
  if (r.games !== 1 || r.steps !== item.steps || header?.type !== 'game' ||
      r.truncated + r.complete + r.unsupported + r.mismatched !== 1 ||
      !!stop !== !!(r.unsupported + r.mismatched) || !!tensor !== !!r.differentTensors ||
      (!stop && r.prefixSteps !== item.steps) || (header.tensors && !stop && r.checkedTensors !== item.steps) ||
      (item.play >= 0 && play?.oracle !== 1)) {
    throw Error('Malformed verifier report for ' + item.id)
  }
  function position(found: Stop) {
    const step = found.step, row = item.rows[step + 1]
    if (!row || row.type === 'game' || row.step !== step) throw Error('Invalid stop for ' + item.id)
    const phase = row.type === 'end' ? 'end' : row.phase
    const stage = item.play < 0 || step < item.play ? 'setup' : step === item.play ? 'play' :
      item.boundary >= 0 && step >= item.boundary ? 'after' :
      item.follow >= 0 && step >= item.follow ? 'follow' :
      item.after >= 0 && step >= item.after ? 'after' : 'resolution'
    return { step, stage, phase }
  }
  return {
    prefix: r.prefixSteps, checkedTensors: r.checkedTensors, differentTensors: r.differentTensors,
    playMatched: play?.matched === 1,
    stop: stop && { ...position(stop), unsupported: !!r.unsupported,
      reason: stop.reason ?? Object.keys(r.first).join(', ') },
    tensor: tensor && { ...position(tensor), field: tensor.field },
  }
}

async function main() {
  const { values } = parseArgs({ options: {
    card: { type: 'string', multiple: true }, verify: { type: 'string' },
    tensors: { type: 'boolean', default: false },
  } })
  const targets = values.card ?? playable
  if (new Set(targets).size !== targets.length) throw Error('Duplicate target')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  type Report = Omit<Probe, 'rows'> & { seed?: string; replay?: ReturnType<typeof verify> }
  const reports: Report[] = []
  for (const id of targets) {
    const item = probe(id, values.tensors)
    const { rows, ...meta } = item
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    const header = rows[0]
    const replay = values.verify && input ? verify(values.verify, item, input) : undefined
    if (!values.verify && input && !process.stdout.write(input)) await once(process.stdout, 'drain')
    reports.push({ ...meta, seed: header?.type === 'game' ? header.seed : undefined, replay })
  }
  if (values.verify && verifier !== digest(values.verify)) throw Error('Verifier changed during this sweep')
  const ids = (f: (r: Report) => unknown) => reports.filter(f).map(r => r.id)
  const unreached = ids(r => r.play < 0), unresolved = ids(r => r.play >= 0 && r.blocked)
  const matched = ids(r => r.replay && !r.blocked && !r.replay.stop && !r.replay.tensor)
  const summary = {
    targets: targets.length, events: ids(r => r.type === 'event').length,
    operations: ids(r => r.type === 'operation').length, banned: ids(r => r.banned),
    exercised: targets.length - unreached.length, unreached, unresolved,
    steps: reports.reduce((s, r) => s + r.steps, 0),
    ...values.verify && { verifier, matchedPrefixes: matched.length,
      matchedPlays: ids(r => r.replay?.playMatched).length,
      unsupported: ids(r => r.replay?.stop?.unsupported).length,
      mismatched: ids(r => r.replay?.stop && !r.replay.stop.unsupported).length,
      prefix: reports.reduce((s, r) => s + (r.replay?.prefix ?? 0), 0),
      checkedTensors: reports.reduce((s, r) => s + (r.replay?.checkedTensors ?? 0), 0),
      differentTensors: reports.reduce((s, r) => s + (r.replay?.differentTensors ?? 0), 0),
    },
    reports,
  }
  if (values.verify) console.log(JSON.stringify(summary))
  else console.error(JSON.stringify(summary))
  if (unreached.length || unresolved.length || (values.verify && matched.length !== targets.length))
    process.exitCode = 1
}

if (import.meta.main) await main()
