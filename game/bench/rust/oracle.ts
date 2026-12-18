/**
 * Offline differential traces. The seed, chance tape and referee state are
 * privileged test data. Only view and actions describe the acting seat.
 *
 * node --experimental-strip-types bench/rust/oracle.ts --mode economy --pool starter --games 4
 * node --experimental-strip-types bench/rust/oracle.ts --mode runs --pool starter --games 2
 * node --experimental-strip-types bench/rust/oracle.ts --mode random --pool gateway --seed gateway-a --games 32
 * node --experimental-strip-types bench/rust/oracle.ts --mode random --pool varied --seed audit --limit 6000
 * --tensors includes every acting seat's compact int16 policy input, even on forced passes.
 * --decks PATH (or - for stdin) accepts [corp,runner] or {corp,runner} registered deck objects.
 */
import { createHmac } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, decks, validate, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { resolveReactions } from '../../engine/reactions.ts'
import { canPair } from '../../lists.ts'
import type { Action, Face, Player, Side, View } from '../../types.ts'
import { matchups } from '../neural/decks.ts'
import { listenerTape, ListenerTape } from './listener_trace.ts'
import { COMPACT_PROFILE, LIVE_PROFILE, SUB_PROFILE, TEXT_PROFILE, HISTORY_PROFILE, CORP_PROFILE, ACCESS_PROFILE,
  CURRENT_PROFILE, RunHistory, policyObservation, validProfile, words } from './tensor.ts'

type Pair = [Deck, Deck]
type Mode = 'economy' | 'runs' | 'random' | 'policy'
type Options = { seed: string; index: number; mode: Mode; limit: number; tensors?: boolean; listeners?: boolean;
  liveIce?: boolean; subroutines?: boolean; captions?: boolean; runHistory?: boolean; corpText?: boolean;
  accessLinks?: boolean; currentLinks?: boolean }
const id = (f: Face) => f.id ?? null

// Both Runner lists share an identity. Cycle through registrations by name
// and absolute game index so a shard keeps the same pair and seed.
const gateway = ['built', 'mirror'].flatMap(corp =>
  ['conduit', 'docklands'].map<Pair>(runner => [decks[corp], decks[runner]]))

export function gatewayPair(index: number) {
  return gateway[index % gateway.length]
}

function catalog(corp: Deck, runner: Deck) {
  const ids = new Set([corp.identity, runner.identity, ...Object.keys(corp.cards), ...Object.keys(runner.cards)])
  return Object.fromEntries([...ids].sort().map(key => {
    const { side, type, subtypes, faction, cost, strength, advancement, points, memory, trash, link, unique } = cards[key]
    return [key, { side, type, subtypes, faction, cost, strength, advancement, points, memory, trash, link, unique }]
  }))
}

function player(p: Player) {
  return {
    identity: id(p.identity), credits: p.credits, clicks: p.clicks, points: p.points, goal: p.goal,
    handSize: p.handSize, tags: p.tags ?? 0, badPub: p.badPub ?? 0, memory: p.memory, maxMemory: p.maxMemory,
    hand: p.hand.map(id), deck: p.deckOrder ?? p.deck, discard: p.discard.map(id),
    scored: p.scored.map(id), other: p.other.map(id),
  }
}

function piece(f: Face): object {
  return {
    id: id(f), seenId: f.seenId, rezzed: f.rezzed, facedown: f.facedown, counters: f.counters,
    strength: f.strength, advancement: f.advancement, face: f.face, hosted: f.hosted?.map(piece),
    subs: f.subs?.map(s => [Number(s.broken), Number(s.fired)]),
  }
}

function board(v: View) {
  return {
    turn: v.turn, active: v.active, corp: player(v.corp), runner: player(v.runner),
    servers: v.servers.map(s => ({ id: s.id, ice: s.ice.map(piece), root: s.root.map(piece) })),
    rig: v.rig.map(piece),
    run: v.run && { server: v.run.server, phase: v.run.phase, position: v.run.position, credits: v.run.credits },
  }
}

function referee(g: Match) {
  const state = board(g.project('omni', false, false))
  return { ...state, corp: { ...state.corp, core: g.corp.core }, runner: { ...state.runner, core: g.runner.core },
    serial: g.serial, goal: g.goal, randomIndex: g['randomIndex'] }
}

// Resolve references only inside the projection. Pile and board indices
// are zero-based. An unseen copy has no address outside its current menu.
function legal(v: View) {
  const paths = new Map<string, string>()
  function visit(list: Face[], path: string) {
    list.forEach((f, i) => {
      const address = path + '.' + i
      paths.set(f.uid, address)
      if (f.hosted) visit(f.hosted, address + '.hosted')
    })
  }
  for (const side of ['corp', 'runner'] as const) {
    paths.set(v[side].identity.uid, side + '.identity')
    for (const zone of ['hand', 'discard', 'other', 'scored'] as const)
      visit(v[side][zone], side + '.' + zone)
  }
  for (const s of v.servers) {
    visit(s.ice, s.id + '.ice')
    visit(s.root, s.id + '.root')
  }
  visit(v.rig, 'rig')
  const ref = (uid?: string) => uid ? paths.get(uid) : undefined
  return v.actions.map(a => {
    const hand = a.card ? v[v.side].hand.findIndex(f => f.uid === a.card) : -1
    return {
      kind: a.kind, id: a.id, hand: hand < 0 ? undefined : hand, card: ref(a.card), target: ref(a.target),
      server: a.server, fixedServer: a.fixedServer, abilityIndex: a.abilityIndex, abilityMode: a.abilityMode,
      mode: a.mode, answer: a.answer, access: a.access, accessSource: a.accessSource, accessCard: ref(a.accessUid),
      pickPurpose: a.pickPurpose, deckPosition: a.deckPosition, subIndex: a.subIndex, dynamic: a.dynamic,
      creditCost: a.creditCost, clickCost: a.clickCost, installCost: a.installCost, discardCount: a.discardCount,
      breakCount: a.breakCount, boostCredits: a.boostCredits, trigger: a.trigger, triggerSubject: ref(a.triggerSubject),
      label: a.label,
    }
  })
}

export function economy(v: View, index: number) {
  const find = (kind: string) => v.actions.findIndex(a => a.kind === kind)
  if (v.phase === 'mulligan') {
    // Repeat all four combinations across consecutive deals.
    const redraw = index % 4 === 1 || index % 4 === (v.side === 'corp' ? 2 : 3)
    return find(redraw ? 'mulligan' : 'keep')
  }
  if (v.phase === 'action') {
    const basic = find(v[v.side].clicks % 2 === 0 ? 'draw' : 'credit')
    if (basic >= 0) return basic
  }
  // Play through ordinary response, discard and end-of-turn prompts.
  for (const kind of ['continue', 'pass', 'end-turn', 'credit', 'draw']) {
    const i = find(kind)
    if (i >= 0) return i
  }
  const decline = v.actions.findIndex(a => a.answer === false || a.mode === 'decline')
  return decline < 0 ? 0 : decline
}

const centrals = ['hq', 'rd', 'archives']
export function runs(v: View, index: number, lastRunnerAction: number) {
  if (v.side === 'runner' && v.phase === 'action' && v.turn !== lastRunnerAction) {
    const server = centrals[(v.turn - 1) % centrals.length]
    const run = v.actions.findIndex(a => a.kind === 'run' && a.server === server)
    if (run >= 0) return run
  }
  // Breach Archives in offered order. Keep the rest of the board empty.
  for (const access of ['steal', 'leave']) {
    const pick = v.actions.findIndex(a => a.access === access)
    if (pick >= 0) return pick
  }
  const first = v.actions.findIndex(a => a.pickPurpose === 'access')
  return first >= 0 ? first : economy(v, index)
}

export function randomChoice(seed: string, step: number, actions: Action[]) {
  // Independent of the game random stream, including at forced prompts.
  const word = createHmac('sha256', seed).update('oracle-choice/' + step).digest().readUInt32LE(0)
  return Math.floor(word / 2 ** 32 * actions.length)
}

/** Branch at a specific legal index, then resume the seeded policy. Keep
 * earlier menus unchanged, including all chance calls and timing choices. */
export function interventions(seed: string, entries: string[]) {
  const picks = new Map<number, number>()
  for (const entry of entries) {
    const [step, i] = entry.split('=').map(Number)
    if (!/^\d+=\d+$/.test(entry) || !Number.isSafeInteger(step) || !Number.isSafeInteger(i) || picks.has(step))
      throw Error('Expected one --pick step=index for each intervened step')
    picks.set(step, i)
  }
  let step = 0
  return {
    policy(v: View) {
      const i = picks.get(step) ?? randomChoice(seed, step, v.actions)
      if (!v.actions[i]) throw Error('Invalid choice at step ' + step)
      picks.delete(step++)
      return i
    },
    finish() {
      if (picks.size) throw Error('Intervention beyond the trace')
    },
  }
}

// Existing synchronous probes use trace() internally, including a replay of
// the chosen prefix. Scope the opt-in to the probe and restore it on failure.
let probingListeners = false
export function withListeners<T>(probe: () => T): T {
  const previous = probingListeners
  probingListeners = true
  try { return probe() }
  finally { probingListeners = previous }
}

export function* trace([corp, runner]: Pair, options: Options, policy?: (v: View) => number) {
  const { index, mode, limit } = options
  if (mode === 'policy' && !policy) throw Error('Missing policy for replay')
  const listeners = options.listeners || probingListeners
  if (listeners && (!Object.hasOwn(resolveReactions, listenerTape) || !Object.hasOwn(Match, listenerTape)))
    throw Error('--listeners requires --preload ./bench/rust/listener_preload.ts (Node: --import)')
  const tape = listeners ? new ListenerTape() : undefined
  const seed = options.seed + '/' + index
  const chance: [number, number][] = []
  // Opening shuffles happen inside the base constructor, before subclass
  // fields could initialize. Capture real engine draws in a per-game closure.
  class RecordedMatch extends Match {
    get [listenerTape]() { return tape }
    override random(n: number, visible = true) {
      const value = super.random(n, visible)
      chance.push([n, value])
      return value
    }
  }
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  const game = new RecordedMatch(seed, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, timing, 'headless')
  const previous: Partial<Record<Side, number[]>> = {}
  if (options.runHistory && !options.captions) throw Error('Run history requires captions')
  if (options.corpText && !options.runHistory) throw Error('Corp text requires run history')
  if (options.accessLinks && (!options.runHistory || options.corpText))
    throw Error('Access links require run history without Corp text')
  const profile = { live_ice: options.liveIce, subroutines: options.subroutines, captions: options.captions,
    run_history: options.runHistory, corp_text: options.corpText, access_links: options.accessLinks,
    current_links: options.currentLinks }
  if (options.currentLinks !== undefined && !validProfile(profile)) throw Error('Current links require compact 8')
  const history = options.runHistory ? new RunHistory() : undefined
  const tensorProfile = options.currentLinks ? CURRENT_PROFILE : options.accessLinks ? ACCESS_PROFILE
    : options.corpText ? CORP_PROFILE : history ? HISTORY_PROFILE
    : options.captions ? TEXT_PROFILE : options.subroutines ? SUB_PROFILE : options.liveIce ? LIVE_PROFILE : COMPACT_PROFILE
  yield { type: 'game' as const, version: listeners ? 2 : 1, index, seed, mode, corp, runner, catalog: catalog(corp, runner),
    ...(tape && { listeners: true as const }),
    ...(options.tensors && { tensors: true, tensorProfile }) }
  let step = 0, lastRunnerAction = -1
  while (!game.winner && step < limit) {
    const side = game.actingSeat, v = game.project(side)
    // Encode before policy selection, from the seat projection and the other
    // registration. Never construct features from the referee trace.
    const row = options.tensors ? policyObservation(v, side === 'corp' ? runner.cards : corp.cards,
      previous[side], profile, history) : undefined
    const choice = policy ? policy(v) : mode === 'random' ? randomChoice(seed, step, v.actions) :
      mode === 'runs' ? runs(v, index, lastRunnerAction) : economy(v, index)
    if (side === 'runner' && v.phase === 'action') lastRunnerAction = v.turn
    const action = v.actions[choice]
    if (!action) throw Error('No legal selection for ' + seed + ' at step ' + step)
    const view = { ...board(v), side, focus: v.focus && piece(v.focus), accessing: v.accessing, prompt: v.prompt }
    yield { type: 'step' as const, step, side, phase: v.phase, window: v.window ?? null,
      state: referee(game), view, actions: legal(v), choice, chance: chance.splice(0),
      ...(tape && { listeners: tape.drain() }),
      ...(row && { tensor: Array.from(words(row)) }) }
    if (row) previous[side] = (row.historyActions ?? row.actions)[choice]
    game.apply(side, action.key)
    step++
  }
  yield { type: 'end' as const, step, winner: game.winner ?? null, reason: game.reason ?? null,
    winCondition: game.winCondition ?? null, truncated: !game.winner, state: referee(game), chance: chance.splice(0),
    ...(tape && { listeners: tape.drain() }) }
}

function custom(path: string): Pair {
  const data = JSON.parse(readFileSync(path === '-' ? 0 : path, 'utf8'))
  const [corp, runner] = Array.isArray(data) ? data : [data.corp, data.runner]
  if (corp?.side !== 'corp' || runner?.side !== 'runner' || !canPair(corp, runner) ||
      validate(corp).length || validate(runner).length) throw Error('Expected two compatible registered decklists')
  return [corp, runner]
}

async function main() {
  const { values } = parseArgs({ options: {
    games: { type: 'string', default: '1' }, seed: { type: 'string', default: 'oracle' },
    pool: { type: 'string', default: 'starter' }, mode: { type: 'string', default: 'economy' },
    limit: { type: 'string', default: '6000' }, start: { type: 'string', default: '0' },
    decks: { type: 'string' },
    tensors: { type: 'boolean', default: false },
    listeners: { type: 'boolean', default: false },
    'live-ice': { type: 'boolean', default: false },
    subroutines: { type: 'boolean', default: false },
    captions: { type: 'boolean', default: false },
    'run-history': { type: 'boolean', default: false },
    'corp-text': { type: 'boolean', default: false },
    'access-links': { type: 'boolean', default: false },
    'current-links': { type: 'boolean', default: false },
    pick: { type: 'string', multiple: true },
  } })
  const { pool, mode, seed } = values
  const start = Number(values.start), games = Number(values.games), limit = Number(values.limit)
  if (![start, games, limit, start + games].every(Number.isSafeInteger) || start < 0 || games < 1 || limit < 1)
    throw Error('Expected nonnegative --start and positive --games and --limit')
  if (mode !== 'economy' && mode !== 'runs' && mode !== 'random') throw Error('Expected --mode economy, runs or random')
  if (pool !== 'starter' && pool !== 'varied' && pool !== 'standard' && pool !== 'gateway') throw Error('Unknown pool')
  if (values.pick && (mode !== 'random' || games !== 1)) throw Error('Use --pick on one random game')
  const fixed = values.decks ? custom(values.decks) : undefined
  const width = fixed || pool === 'gateway' ? 1 : matchups(pool).length
  for (let index = start; index < start + games; index++) {
    const pair = fixed ?? (pool === 'gateway' ? gatewayPair(index) : matchups(pool, Math.floor(index / width))[index % width])
    const branch = values.pick && interventions(seed + '/' + index, values.pick)
    const corpText = values['corp-text'], currentLinks = values['current-links']
    const accessLinks = values['access-links'] || currentLinks
    const runHistory = values['run-history'] || corpText || accessLinks, captions = values.captions || runHistory
    const subroutines = values.subroutines || captions, liveIce = values['live-ice'] || subroutines
    for (const event of trace(pair, { seed, index, mode, limit, tensors: values.tensors || liveIce,
      liveIce, subroutines, captions, runHistory, corpText, accessLinks, currentLinks, listeners: values.listeners }, branch?.policy))
      if (!process.stdout.write(JSON.stringify(event) + '\n')) await once(process.stdout, 'drain')
    branch?.finish()
  }
}

if (import.meta.main) await main()
