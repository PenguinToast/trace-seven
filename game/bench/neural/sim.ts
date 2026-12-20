/** Headless training only. No saves, user accounts, network or game server. */
import { createHash } from 'node:crypto'
import { join } from 'node:path'
import { closeSync, openSync, readFileSync, writeFileSync } from 'node:fs'
import { createInterface } from 'node:readline'
import { cards, decks as library, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { Match } from '../../engine.ts'
import { choose, type Memory, type Difficulty } from '../../ai.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { policyRoll } from '../../policyRoll.ts'
import type { Side } from '../../types.ts'
import { choose as historical } from '../guarded.ts'
import * as first from './encode.ts'
import * as second from './encode2.ts'
import { COMPACT_PROFILE, LIVE_PROFILE, SUB_PROFILE, TEXT_PROFILE, HISTORY_PROFILE, CORP_PROFILE, ACCESS_PROFILE,
  CURRENT_PROFILE, STRUCTURED_PROFILE, CHOICE_PROFILE, RunHistory, observation, inspectLinks } from '../rust/tensor.ts'
import { matchups, type Pool } from './decks.ts'
import { attack, counters, plan, type Search } from './planning.ts'
import { breakerLesson, curriculum, openingHandicap } from './curriculum.ts'
import { options } from './options.ts'
import { observeStack, type StackMemory } from './stackMemory.ts'
import { writeReply } from './wire.ts'
import { describe, hypothesis, truth, updateAges } from './hypotheses.ts'
import { seatEvidence, worlds } from './worlds.ts'
import { drawWorlds } from './resample.ts'
import { leaves, type Leaf } from './refine.ts'
import { loadModel, score } from './generative.ts'
import { AuditedMatch } from './runAudit.ts'
import { MilestoneMatch } from './milestones.ts'

const cardIds = Object.keys(cards).sort()
function encoder(version = 1) {
  if (![1, 2].includes(version)) throw Error('Unknown neural schema')
  const { dimensions, encode } = version === 2 ? second : first
  const hash = createHash('sha256')
  for (const name of version === 2 ? ['encode.ts', 'encode2.ts'] : ['encode.ts'])
    hash.update(readFileSync(new URL(name, import.meta.url), 'utf8').replaceAll('\r\n', '\n'))
  return { schema: { version, dimensions, cardIds, encoder: hash.digest('hex') }, encode }
}

type BreakerVariant = 'open' | 'grip' | 'installed' | 'committed'
type Probe = { compact: boolean; forcedPasses: boolean; liveIce?: boolean; subroutines?: boolean;
  captions?: boolean; runHistory?: boolean; corpText?: boolean; accessLinks?: boolean }
type Base = typeof COMPACT_PROFILE | typeof LIVE_PROFILE | typeof SUB_PROFILE | typeof TEXT_PROFILE
  | typeof HISTORY_PROFILE | typeof CORP_PROFILE | typeof ACCESS_PROFILE | typeof CURRENT_PROFILE
type Profile = Base | `${Base | typeof STRUCTURED_PROFILE | typeof CHOICE_PROFILE}-pass`
type Pilots<T> = Partial<Record<'net' | 'past', T>>
type Options = {
  breakerProbe?: BreakerVariant
  breakerOffset?: number
  eventProbe?: boolean
  breakerPractice?: 'installed' | 'grip'
  milestones?: boolean
  runAudit?: boolean
  timingProbe?: Probe
  profiles?: Pilots<Profile>
  fastContinues?: boolean
  passFacts?: boolean
  runnerDestinations?: boolean
  currentLinks?: boolean
  refinement?: { count: number; proposals: number; limit: number; model?: string }
  hiddenFolder?: string; proposals?: number
  training?: boolean; persistent?: boolean; handicap?: number
  pool: Pool; seed: string; games: number; shard: number; workers: number; maxSteps: number
  file?: string; parallel: number; manual?: boolean; decks?: [Deck, Deck]; version?: number; search?: number
  selective?: boolean; supervise?: boolean; routes?: boolean; binary?: boolean; headless?: boolean
  registrationPrefix?: boolean
}
type Observation = ReturnType<typeof first.encode>

// The checked-in v2 encoder defines the checkpoint hash. Run it unchanged
// on the first projection. Subsequent calls omit just the constant list rows,
// so restore each non-null board pointer to its original one-based address.
const emptyList = Object.freeze({})
function suffix(menu: ReturnType<typeof options>, memory: Memory, previous: number[] | undefined, offset: number) {
  if (!menu.decklist) throw Error('Missing acting seat registration')
  const obs = second.encode({ ...menu, decklist: emptyList }, emptyList, memory, previous)
  for (const row of obs.board) {
    if (row[20]) row[20] += offset
    if (row[21]) row[21] += offset
  }
  for (const row of obs.actions) {
    if (row[2]) row[2] += offset
    if (row[3]) row[3] += offset
  }
  return obs
}

// Fixed little-endian int16 columns and variable counts, with no global cap on
// the number of cards or legal actions. Inference never receives hidden labels.
function pack(dimensions: typeof first.dimensions, row: Observation, answer = -1, game?: Match,
  prefix?: number[][]) {
  const { state, board, actions } = row
  const b = board.length + (prefix?.length ?? 0), a = actions.length
  if (!a || a > 32767 || b > 32767 || state.length !== dimensions.state)
    throw Error('Invalid observation size')
  const words = new Int16Array(4 + state.length + board.length * dimensions.board + b + a * dimensions.actions)
  words.set([b, a, answer, 0])
  words.set(state, 4)
  let at = 4 + state.length
  for (const item of board) {
    if (item.length !== dimensions.board) throw Error('Invalid board width')
    words.set(item, at)
    at += item.length
  }
  for (const item of actions) {
    if (item.length !== dimensions.actions) throw Error('Invalid action width')
    words.set(item, at)
    at += item.length
  }
  words.fill(-1, at)
  if (game) {
    // Only the offline collector can label examples, after encoding. For
    // each rival deck entry predict presence in hand. For each unknown
    // installed root or ice predict agenda or end-the-run ice respectively.
    const runner = state[0] === 1
    const hand = new Set((runner ? game.corp : game.runner).hand.map(p => p.id))
    // Only the registrations are constant. Hand-presence targets are
    // recomputed for each step, even when their input rows aren't sent.
    if (prefix) for (const [id, zone] of prefix) {
      if (zone === (runner ? 1 : 2)) words[at] = +hand.has(cardIds[id - 1])
      at++
    }
    for (const [id, zone, site, position] of board) {
      if (zone === (runner ? 1 : 2)) words[at] = +hand.has(cardIds[id - 1])
      if (runner && !id && (zone === 16 || zone === 15)) {
        const server = game.servers[site - 1]
        const card = (zone === 16 ? server.root : server.ice)[position - 1].card
        words[at] = zone === 16 ? +(card.type === 'agenda') : +/end the run/i.test(card.text)
      }
      at++
    }
  }
  return Buffer.from(words.buffer)
}

// Only the Gateway diagnostic deliberately overrides a full checkpoint's
// observation. For ordinary evaluation choose by pilot, independently of seat.
function pilotProfiles(config: Options) {
  const { profiles, timingProbe: probe } = config
  if (probe !== undefined && (!probe || typeof probe.compact !== 'boolean' || typeof probe.forcedPasses !== 'boolean' ||
      (probe.liveIce !== undefined && typeof probe.liveIce !== 'boolean') || (probe.liveIce && !probe.compact) ||
      (probe.subroutines !== undefined && typeof probe.subroutines !== 'boolean') || (probe.subroutines && !probe.liveIce) ||
      (probe.captions !== undefined && typeof probe.captions !== 'boolean') || (probe.captions && !probe.subroutines) ||
      (probe.runHistory !== undefined && typeof probe.runHistory !== 'boolean') || (probe.runHistory && !probe.captions) ||
      (probe.corpText !== undefined && typeof probe.corpText !== 'boolean') || (probe.corpText && !probe.runHistory) ||
      (probe.accessLinks !== undefined && typeof probe.accessLinks !== 'boolean') ||
      (probe.accessLinks && (!probe.runHistory || probe.corpText))))
    throw Error('Invalid timing probe')
  if (profiles === undefined) return
  if (!profiles || typeof profiles !== 'object' || Array.isArray(profiles)) throw Error('Invalid pilot profiles')
  const modes: Pilots<Probe & { currentLinks: boolean; structuredRuns: boolean; linkedChoices: boolean }> = {}
  for (const [pilot, profile] of Object.entries(profiles)) {
    if ((pilot !== 'net' && pilot !== 'past') || typeof profile !== 'string') throw Error('Invalid pilot profile')
    const forcedPasses = profile.endsWith('-pass')
    const base = forcedPasses ? profile.slice(0, -5) : profile
    const structuredRuns = base === STRUCTURED_PROFILE && forcedPasses
    const linkedChoices = base === CHOICE_PROFILE && forcedPasses
    if (base !== COMPACT_PROFILE && base !== LIVE_PROFILE && base !== SUB_PROFILE && base !== TEXT_PROFILE &&
        base !== HISTORY_PROFILE && base !== CORP_PROFILE && base !== ACCESS_PROFILE && base !== CURRENT_PROFILE &&
        !structuredRuns && !linkedChoices)
      throw Error('Unknown compact profile')
    const currentLinks = base === CURRENT_PROFILE || structuredRuns || linkedChoices
    const corpText = base === CORP_PROFILE, accessLinks = base === ACCESS_PROFILE || currentLinks
    const runHistory = base === HISTORY_PROFILE || corpText || accessLinks
    const captions = base === TEXT_PROFILE || runHistory
    const subroutines = base === SUB_PROFILE || captions, liveIce = base === LIVE_PROFILE || subroutines
    if (probe && (currentLinks || !probe.compact || probe.forcedPasses !== forcedPasses || !!probe.liveIce !== liveIce ||
        !!probe.subroutines !== subroutines || !!probe.captions !== captions || !!probe.runHistory !== runHistory ||
        !!probe.corpText !== corpText || !!probe.accessLinks !== accessLinks))
      throw Error('Timing probe disagrees with compact profile')
    modes[pilot] = { compact: true, forcedPasses, liveIce, subroutines, captions, runHistory, corpText, accessLinks,
      currentLinks, structuredRuns, linkedChoices }
  }
  if (!modes.net && !modes.past) return
  if (config.refinement && (profiles.net !== 'manual-compact-9-pass' || profiles.past ||
      config.fastContinues || config.decks || config.runAudit || config.timingProbe))
    throw Error('Compact refinement needs an isolated 9-pass challenger')
  if (config.version !== 2 || config.manual !== true || config.selective || config.file || config.training ||
      config.registrationPrefix || config.search || config.routes || config.hiddenFolder ||
      config.supervise || config.handicap || config.breakerPractice)
    throw Error('Compact pilots require manual evaluation without extra moves or training labels')
  return modes
}

export function setup(config: Options) {
  const profiles = pilotProfiles(config)
  if (config.fastContinues !== undefined && (config.fastContinues !== true || config.pool !== 'dev' ||
    config.headless !== true || !profiles?.net?.forcedPasses || profiles.past || config.passFacts ||
    config.runAudit || config.timingProbe || config.decks || config.runnerDestinations || config.currentLinks))
    throw Error('Fast Continues require an isolated headless compact-pass challenger on development deals')
  if (config.passFacts !== undefined && (config.passFacts !== true || config.pool !== 'dev' ||
    config.profiles?.net !== 'manual-compact-8-pass' || profiles?.past || config.timingProbe || config.decks))
    throw Error('Pass facts require compact 8-pass challenger on development deals')
  if (config.runnerDestinations !== undefined && (config.runnerDestinations !== true || config.pool !== 'dev' ||
    (config.profiles?.net !== ACCESS_PROFILE && config.profiles?.net !== `${ACCESS_PROFILE}-pass`) ||
    profiles?.past || config.passFacts || config.timingProbe || config.decks))
    throw Error('Runner destinations require an isolated compact 8 challenger on development deals')
  if (config.currentLinks !== undefined && (config.currentLinks !== true || config.pool !== 'dev' ||
    !profiles?.net?.accessLinks || profiles.net.currentLinks || profiles.past || config.passFacts || config.runnerDestinations ||
    config.runAudit || config.timingProbe || config.decks))
    throw Error('Current links require an isolated compact 8 challenger on development deals')
  if (config.eventProbe && (!config.runAudit || config.version !== 2 || config.binary || config.manual ||
      profiles || config.registrationPrefix || config.routes))
    throw Error('Run-event probes require ordinary development JSON with run audit')
  if (config.breakerOffset !== undefined && (config.breakerProbe !== 'installed' ||
      ![-1, 0, 1].includes(config.breakerOffset) || config.supervise || config.manual || profiles))
    throw Error('Expected a frozen installed-breaker diagnostic')
  if (config.breakerPractice !== undefined && (!['installed', 'grip'].includes(config.breakerPractice) ||
      config.version !== 2 || !config.training || config.file || config.decks || config.handicap || config.supervise ||
      config.search || config.refinement || config.milestones || config.hiddenFolder || config.runAudit ||
      !['varied', 'standard'].includes(config.pool))) throw Error('Expected isolated breaker training')
  if (config.breakerProbe !== undefined && (!['open', 'grip', 'installed', 'committed'].includes(config.breakerProbe) ||
      config.version !== 2 || config.file || config.training || config.decks || config.handicap || config.timingProbe ||
      config.search || config.refinement || config.milestones || config.hiddenFolder || config.runAudit ||
      !['varied', 'standard'].includes(config.pool))) throw Error('Expected an isolated breaker exercise')
  if (config.registrationPrefix && (config.version !== 2 || !config.binary || config.file ||
      config.search || config.refinement || config.timingProbe))
    throw Error('Registration prefix transport requires full v2 binary observations')
  if (config.milestones && (!config.training || config.version !== 2 || !config.selective || config.file ||
      config.search || config.hiddenFolder || config.refinement || config.timingProbe || config.runAudit ||
      ['dev', 'confirm', 'swiss'].includes(config.pool)))
    throw Error('Milestone supervision requires ordinary v2 self-play')
  if (config.runAudit && (config.pool !== 'dev' || config.training || config.file || config.decks ||
      config.search || config.hiddenFolder || config.refinement || config.timingProbe || config.supervise))
    throw Error('Run measurement is for ordinary development evaluation only')
  const refinement = config.refinement
  if (refinement && (config.training || config.hiddenFolder || config.search || config.binary ||
      config.pool !== 'dev' || config.version !== 2 || refinement.proposals < refinement.count ||
      ![refinement.count, refinement.proposals, refinement.limit].every(i => Number.isSafeInteger(i) && i > 0)))
    throw Error('Expected isolated development search')
  const sampler = refinement?.model ? loadModel(refinement.model) : undefined
  const { decks, pool, seed, manual, headless } = config
  const probe = config.timingProbe
  if (probe && (config.version !== 2 || pool !== 'starter' || config.file || config.training ||
    config.routes || refinement || config.search || config.hiddenFolder || decks ||
    (probe.compact || probe.forcedPasses) && (!manual || config.selective)))
    throw Error('Expected an isolated Gateway timing evaluation')
  const gateway = probe && ['built', 'mirror'].flatMap(c =>
    ['conduit', 'docklands'].map<[Deck, Deck]>(r => [library[c], library[r]]))
  const { encode, schema } = encoder(config.version)
  if (decks) {
    const [corp, runner] = decks
    if (corp.side !== 'corp' || runner.side !== 'runner' || !canPair(corp, runner) ||
        validate(corp).length || validate(runner).length) throw Error('Invalid custom matchup')
  }
  const width = decks ? 1 : matchups(pool).length
  return (index: number, practice = false) => {
    const deal = seed + '/' + index
    if (practice && (profiles || decks || (pool !== 'varied' && pool !== 'standard'))) throw Error('Invalid curriculum pool')
    const exercise = config.breakerProbe && (pool === 'varied' || pool === 'standard')
      ? breakerLesson(deal, index, pool, config.breakerProbe, manual, headless, false, config.breakerOffset) : undefined
    const tutorial = config.breakerPractice && (pool === 'varied' || pool === 'standard')
      ? breakerLesson(deal, index, pool, config.breakerPractice, manual, headless, true) : undefined
    const lesson = exercise ?? tutorial ?? (practice && !config.handicap && (pool === 'varied' || pool === 'standard')
      ? curriculum(deal, index, pool, manual, headless) : undefined)
    const [corp, runner] = lesson ? [lesson.corp, lesson.runner] :
      decks ?? (gateway ? gateway[index % gateway.length] : matchups(pool, Math.floor(index / width))[index % width])
    const timing = manual ? { corp: { manualWindows: true }, runner: { manualWindows: true } } : undefined
    const Simulator = config.runAudit ? AuditedMatch : config.milestones && !practice ? MilestoneMatch : Match
    const game = lesson?.game ?? new Simulator(deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined, timing, headless ? 'headless' : 'full')
    if (practice && config.handicap) {
      if (!config.training) throw Error('Opening handicaps are training-only')
      openingHandicap(game, config.handicap)
    }
    const previous: Partial<Record<Side, number[]>> = {}
    const schedule = !decks && (pool === 'dev' || pool === 'confirm') ? [corp.name, runner.name] : undefined
    return { game, deal, lists: { corp: runner.cards, runner: corp.cards }, corp, runner,
      previous, encode, schema, schedule, selective: config.selective, routes: !!config.routes,
      tutorial: !!tutorial, training: config.training, eventProbe: config.eventProbe,
      hiddenFolder: config.hiddenFolder, proposals: config.proposals ?? 8,
      refinement, sampler, probe, profiles, passFacts: config.passFacts, runnerDestinations: config.runnerDestinations,
      currentLinks: config.currentLinks, fastContinues: config.fastContinues, registrationPrefix: config.registrationPrefix,
      exercise: exercise && { variant: config.breakerProbe!, guard: exercise.guard, breaker: exercise.breaker,
        ...(exercise.required !== undefined && { required: exercise.required }),
        turn: game.turn, offered: false, played: false, attacked: false, ready: false, broke: false, stole: false,
        wonFirstTurn: false } }
  }
}
const memories = (): Record<Side, Memory> => ({ corp: {}, runner: {} })

function collect(config: Options) {
  const start = setup(config)
  const { file, pool, maxSteps, shard, workers, games } = config
  if (!file || ['dev', 'confirm', 'swiss'].includes(pool)) throw Error('Expected a training file and training decks')
  const { schema } = encoder(config.version)
  const out = openSync(file, 'wx')
  const designs = new Set<string>(), offered = new Set<string>(), selected = new Set<string>()
  let steps = 0, choices = 0, complete = 0
  try {
    writeFileSync(out, JSON.stringify({ schema, pool, games, seed: config.seed, shard, workers,
      manual: !!config.manual, selective: !!config.selective }) + '\n')
    for (let i = shard; i < games; i += workers) {
      const { game, deal, lists, corp, runner, previous, encode } = start(i)
      const teacher = memories(), observed = memories()
      const rows: Record<Side, Buffer[]> = { corp: [], runner: [] }
      for (const d of [corp, runner]) {
        designs.add(d.identity)
        for (const key of Object.keys(d.cards)) designs.add(key)
      }
      let n = 0
      while (!game.winner) {
        if (++n > maxSteps) throw Error('Possible teacher stall at ' + deal)
        const side = game.actingSeat, display = game.project(side), list = lists[side]
        const v = seatEvidence(game, display)
        const x = observeDecision(v, 'hard', observed[side], list)
        const row = encode(config.selective ? options(v) : v, list, observed[side], previous[side])
        const key = choose(display, 'hard', teacher[side], list, true, policyRoll(deal, display, game.decisionNumber))
        const answer = v.actions.findIndex(a => a.key === key)
        if (answer < 0) throw Error('Missing teacher action')
        rows[side].push(pack(schema.dimensions, row, answer, game))
        previous[side] = row.actions[answer]
        rememberAction(x, v.actions[answer], observed[side])
        for (const a of v.actions) if (a.kind === 'play' && a.id) offered.add(a.id)
        const action = v.actions[answer]
        if (action.kind === 'play' && action.id) selected.add(action.id)
        if (row.actions.length > 1) choices++
        steps++
        game.apply(side, key)
      }
      // Each seat is a separate contiguous trajectory. Only its last
      // observation carries a signed terminal reward.
      for (const side of ['corp', 'runner'] as const) {
        const records = rows[side]
        if (!records.length) continue
        records.at(-1)!.writeInt16LE(game.winner === side ? 1 : -1, 6)
        const index = new Int32Array(records.length + 2)
        index[0] = records.length
        records.forEach((record, j) => { index[j + 2] = index[j + 1] + record.length / 2 })
        writeFileSync(out, Buffer.concat([Buffer.from(index.buffer), ...records]))
      }
      complete++
      if (complete % 100 === 0) console.error('Shard', shard, 'games', complete, 'choices', choices)
    }
  } finally { closeSync(out) }
  console.log(JSON.stringify({ steps, choices, complete, designs: [...designs], offered: [...offered], selected: [...selected] }))
}

type Pilot = Difficulty | 'net' | 'past' | 'guarded'
type Job = { index: number; corp: Pilot; runner: Pilot; practice?: boolean }
type End = { winner?: Side; reason?: string; steps: number; corp: string; runner: string; lists: string[]; points?: number[];
  exercise?: ReturnType<ReturnType<typeof setup>>['exercise']
  runAudit?: ReturnType<AuditedMatch['runSummary']>
  milestones?: ReturnType<MilestoneMatch['outcomes']>
  step_cap?: number; turns?: number
  timing?: { prompts: number; choices: number; passes: number }
  collection?: { observations: number; inconsistent: number; unavailable: number }
  refinement?: ReturnType<typeof refinementStats>
  schedule?: string[]; planning?: ReturnType<typeof counters>; targets?: Record<Side, Buffer> }
type Comparison = { moves: number[]; pairs: [Leaf, Leaf][] }
// Only projected fields, in exactly the same order as the policy scores.
// Leave the full menu (including multi-server targets) outside the tensor.
function eventMenu(v: ReturnType<typeof options>, step: number) {
  return { step, turn: v.turn, phase: v.phase, run: v.run?.server, focus: v.focus?.id,
    actions: v.actions.map(a => ({ kind: a.kind, id: a.id, card: a.card, server: a.server,
      runTargets: a.runTargets, pickPurpose: a.pickPurpose, mode: a.mode, warning: !!a.playWarning })) }
}
type Request = { side: Side; pilot: 'net' | 'past' } &
  ({ row: Buffer; eventMenu?: ReturnType<typeof eventMenu> } | { search: Search | Comparison })
const refinementStats = () => ({ windows: 0, searched: 0, changed: 0, proposals: 0, pairs: 0, rejected: 0,
  kinds: {} as Record<string, number[]>, zones: {} as Record<string, number[]> })

export function* play(start: ReturnType<typeof setup>, job: Job, limit: number, count = 0, supervise = false): Generator<Request, End, number | number[]> {
  const { game, deal, lists, corp, runner, previous, encode, schema, schedule, selective, routes, training,
    hiddenFolder, proposals, refinement, sampler, probe, profiles, passFacts, runnerDestinations,
    currentLinks, fastContinues, registrationPrefix, exercise, tutorial, eventProbe } =
    start(job.index, job.practice)
  if (fastContinues && (count || supervise || (job.corp === 'net') === (job.runner === 'net')))
    throw Error('Fast Continues require one unsupervised challenger without search')
  if (currentLinks && (count || supervise || (job.corp === 'net') === (job.runner === 'net')))
    throw Error('Current links require one unsupervised challenger without search')
  if (tutorial && (!job.practice || job.corp !== 'net' || job.runner !== 'net'))
    throw Error('Breaker training requires self-play on practice jobs')
  if (exercise && (job.practice || job.corp !== 'net' || job.runner !== 'net'))
    throw Error('Breaker diagnostics require one frozen network in both seats')
  if (hiddenFolder && (!training || job.corp !== 'net' || job.runner !== 'net' || count || schedule || job.practice ||
      schema.version !== 2 || !Number.isSafeInteger(job.index) || proposals < 2 || !Number.isSafeInteger(proposals)))
    throw Error('Expected frozen self-play on ordinary training deals')
  const ages = { corp: new Map<string, number>(), runner: new Map<string, number>() }
  const labels: string[] = []
  const collection = hiddenFolder ? { observations: 0, inconsistent: 0, unavailable: 0 } : undefined
  const memory = memories()
  const archive = memories()
  const tried = { corp: new Set<number>(), runner: new Set<number>() }
  const stacks: Partial<Record<Side, StackMemory>> = {}
  const planning = count && (job.corp === 'net' || job.runner === 'net') ? counters() : undefined
  const stats = refinement && (job.corp === 'net' || job.runner === 'net') ? refinementStats() : undefined
  if (refinement && profiles && (job.corp === 'net') === (job.runner === 'net'))
    throw Error('Expected one compact search seat')
  const targets: Record<Side, Buffer[]> = { corp: [], runner: [] }
  let prefix: number[][] | undefined
  const timing = probe && { prompts: 0, choices: 0, passes: 0 }
  // Only the Runner's profile determines its server facts. A compact 10
  // Corp playing a frozen compact 9 Runner must leave its memory unchanged.
  const runnerMode = job.runner === 'net' || job.runner === 'past' ? profiles?.[job.runner] : undefined
  const history = (profiles ? profiles.net?.runHistory || profiles.past?.runHistory : probe?.runHistory)
    ? new RunHistory(runnerMode?.structuredRuns) : undefined
  const audit = game instanceof AuditedMatch ? game : undefined
  const events = game instanceof MilestoneMatch ? game : undefined
  if (events && [job.corp, job.runner].some(p => p !== 'net' && p !== 'past'))
    throw Error('Expected only neural pilots with milestone labels')
  let steps = 0
  while (!game.winner && steps < limit) {
    const side = game.actingSeat, pilot = job[side]
    // The compact-pass challenger already skips GRU and previous action
    // on a sole Continue. Only omit its unused projection. Full Past and scripted
    // opponents still observe every prompt, including compulsory passes.
    if (fastContinues && pilot === 'net') {
      const key = game.soleContinueKey(side)
      if (key !== undefined) {
        game.apply(side, key)
        history?.afterStep(game)
        steps++
        continue
      }
    }
    const projected = game.project(side), list = lists[side]
    const neural = pilot === 'net' || pilot === 'past'
    const mode = neural ? (profiles ? profiles[pilot] : probe) : undefined
    const evidence = neural && (!mode?.compact || (pilot === 'net' && !!refinement))
    const v = evidence ? seatEvidence(game, projected) : projected
    if (audit && side === 'runner') audit.observeRunner(v)
    if (neural) {
      if (timing) {
        timing.prompts++
        timing.choices += +(v.actions.length > 1)
      }
      // A sole Continue costs a referee step but no GRU update. Only the
      // development ablation records it as this pilot's last action.
      if (mode?.forcedPasses && v.actions.length === 1 && v.actions[0].kind === 'continue') {
        if (timing) timing.passes++
        if (passFacts && pilot === 'net') {
          const observed = observation(v, list, previous[side], true, true, true, history, false, true)
          previous[side] = observed.actions[0]
        }
        game.apply(side, v.actions[0].key)
        history?.afterStep(game)
        steps++
        continue
      }
      const x = evidence ? observeDecision(v, 'hard', memory[side], list) : undefined
      if (x && (planning || collection || stats) && pilot === 'net') {
        stacks[side] = observeStack(v, stacks[side])
        if (collection || stats) updateAges(x, ages[side])
      }
      const menu: ReturnType<typeof options> = selective ? options(v) : v
      // One projection and one RunHistory update. Keep the original compact
      // choice for zone 22 even when a linked current action is selected.
      const linked = profiles?.[pilot]?.currentLinks || (currentLinks && pilot === 'net')
        ? inspectLinks(v, list, previous[side], history, profiles?.[pilot]?.linkedChoices) : undefined
      const obs: ReturnType<typeof observation> = linked ? { ...linked.row, historyActions: linked.base.actions }
        : prefix ? suffix(menu, memory[side], previous[side], prefix.length)
        : mode?.compact ? observation(menu, list, previous[side], mode.liveIce, mode.subroutines, mode.captions,
          mode.runHistory ? history : undefined, mode.corpText, mode.accessLinks,
          runnerDestinations && pilot === 'net' && side === 'runner') : encode(menu, list, memory[side], previous[side])
      const data = pack(schema.dimensions, obs, -1, supervise && pilot === 'net' ? game : undefined, prefix)
      const end = data.length - 2 * (obs.board.length + (prefix?.length ?? 0))
      if (supervise && pilot === 'net') {
        // Return labels only with a completed game, after the final action.
        const tail = data.subarray(end)
        targets[side].push(Buffer.from(tail))
        tail.fill(255)
      }
      if (registrationPrefix && !prefix) {
        const n = obs.board.findIndex(row => row[1] === 3)
        if (n <= 0) throw Error('Missing registration prefix')
        prefix = obs.board.slice(0, n)
      }
      const answer = yield { side, pilot, row: registrationPrefix ? data.subarray(0, end) : data,
        ...(eventProbe && side === 'runner' && pilot === 'net' && { eventMenu: eventMenu(menu, steps) }) }
      let index = Array.isArray(answer) ? answer[0] : answer
      // Freeze the acting player's view and the chosen action before any
      // offline labels are read. Keep each group local until game end.
      if (x && collection && v.phase === 'action' && v.active === side && !v.run && v.actions.length > 1 &&
          !tried[side].has(v.turn)) {
        tried[side].add(v.turn)
        const d = describe(x, list, ages[side], stacks[side])
        const samples = worlds(x, list, proposals, proposals * job.index, stacks[side])
        if (d.slots.length && samples.length === proposals) {
          const alternatives = samples.map(w => hypothesis(x, w, d))
          const actual = truth(x, game, d)
          if (actual) {
            const action = v.actions[index]
            const decision = attack(action) ? 'run' : action.kind
            labels.push(JSON.stringify({ game: deal, decision, ...d, truth: actual, alternatives }) + '\n')
            collection.observations++
          } else collection.inconsistent++
        } else collection.unavailable++
      }
      if (x && planning && pilot === 'net' && !menu.actions[index]?.plan) {
        const { preferred, search } = plan(x, memory[side], list, v.actions[index], policyRoll(deal, v, game.decisionNumber),
          count, routes, tried[side], planning, stacks[side]!, (view, opponent, m, last) => {
            const leaf = encode(view, opponent, m, last)
            return { actions: leaf.actions, pack: () => pack(schema.dimensions, leaf).toString('base64') }
          })
        const reply = search ? yield { side, pilot, search } : v.actions.findIndex(a => a.key === preferred.key)
        if (typeof reply !== 'number') throw Error('Invalid tactical reply')
        index = reply
        if (v.actions[index]?.key !== preferred.key) {
          planning.changed++
          if (attack(preferred) && attack(v.actions[index])) planning.switched++
        }
      }
      if (x && refinement && stats && pilot === 'net' && Array.isArray(answer) && stats.windows < refinement.limit &&
          v.phase === 'action' && v.active === side && !v.run && !tried[side].has(v.turn)) {
        const other = answer[1]
        if (other === index || !v.actions[index] || !v.actions[other]) throw Error('Invalid root candidates')
        tried[side].add(v.turn)
        stats.windows++
        const d = describe(x, list, ages[side], stacks[side])
        const pool = worlds(x, list, refinement.proposals, refinement.proposals * job.index, stacks[side])
        stats.proposals += pool.length
        if (pool.length >= refinement.count && d.slots.length) {
          const weights = sampler ? score(sampler, d, pool.map(w => hypothesis(x, w, d))) : pool.map(() => 0)
          const samples = drawWorlds(weights, refinement.count, job.index + '/' + side + '/' + v.turn).map(i => pool[i])
          const { pairs, rejected } = leaves(x, samples, [v.actions[index], v.actions[other]], (view, opp, m, last) => {
            const leaf = encode(selective ? options(view) : view, opp, m, last)
            return { actions: leaf.actions, pack: () => pack(schema.dimensions, leaf).toString('base64') }
          }, mode?.compact ? history : undefined)
          stats.rejected += rejected
          stats.pairs += pairs.length
          if (pairs.length === refinement.count) {
            const chosen = yield { side, pilot, search: { moves: [index, other], pairs } }
            if (chosen !== index && chosen !== other) throw Error('Unexpected search reply')
            stats.searched++
            stats.changed += +(chosen !== index)
            const a = v.actions[index]
            const n = stats.kinds[attack(a) ? 'run' : a.kind] ??= [0, 0]
            n[0]++
            n[1] += +(chosen !== index)
            // Non-exclusive evidence at decision time. Never use future reveal times.
            for (const zone of new Set(d.slots.map(s => s[0] <= 2
              ? (s[0] === 1 ? 'ice' : s[8] ? 'remote' : 'central') + (s[5] ? '-older' : '-new')
              : s[0] === 3 ? (side === 'corp' ? 'grip' : 'hq') : s[0] === 4 ? 'rd' : 'stack'))) {
              const z = stats.zones[zone] ??= [0, 0]
              z[0]++
              z[1] += +(chosen !== index)
            }
            index = chosen
          }
        }
      }
      const action = menu.actions[index]
      if (!action) throw Error('Illegal neural action at ' + deal)
      // Record only post-selection diagnostics. An exercise never changes a
      // menu or adds its guard, breaker or outcome to an observation.
      if (exercise && side === 'runner' && v.active === side && v.turn === exercise.turn) {
        const install = (a: typeof action) => a.kind === 'play' && a.id === exercise.breaker
        if (menu.actions.some(install)) exercise.offered = true
        if (install(action)) exercise.played = true
        if (action.kind === 'run' && action.server === 'remote1') {
          exercise.attacked = true
          if (v.rig.some(p => p.id === exercise.breaker)) exercise.ready = true
        }
        if (v.run?.server === 'remote1') {
          if (action.breakCount || action.dynamic === 'auto-pump-and-break') exercise.broke = true
          if (action.access === 'steal') exercise.stole = true
        }
      }
      previous[side] = (obs.historyActions ?? obs.actions)[index]
      if (x) rememberAction(x, action, memory[side])
      events?.selected(side, action, pilot === 'net' && menu.actions.length > 1,
        v.phase === 'action' && v.active === side && !v.run)
      game.apply(side, action.key, action.plan)
    } else if (pilot === 'guarded') {
      game.apply(side, historical(v, 'hard', archive[side]))
    } else {
      game.apply(side, choose(v, pilot, memory[side], pilot === 'hard' ? list : undefined, true, policyRoll(deal, v, game.decisionNumber)))
    }
    history?.afterStep(game)
    steps++
  }
  const hashes = [corp, runner].map(d => createHash('sha256')
    .update(JSON.stringify([d.identity, Object.entries(d.cards).sort()])).digest('hex').slice(0, 16))
  if (hiddenFolder && game.winner)
    writeFileSync(join(hiddenFolder, job.index + '.jsonl'), labels.join(''), { flag: 'wx' })
  if (exercise) exercise.wonFirstTurn = game.winner === 'runner' && game.turn === exercise.turn
  return { winner: game.winner, reason: game.winCondition, steps, corp: corp.identity, runner: runner.identity, collection, exercise,
    ...(!game.winner && steps === limit && !training ? { step_cap: limit, turns: game.turn } : {}),
    refinement: stats, timing, runAudit: audit?.runSummary(), milestones: events?.outcomes(),
    points: training && game.winner ? [game.corp.points, game.runner.points] : undefined,
    lists: hashes, schedule, planning, targets: supervise && game.winner ? {
      corp: Buffer.concat(targets.corp), runner: Buffer.concat(targets.runner),
    } : undefined }
}

async function serve(config: Options, jobs: Job[], lines: AsyncIterator<string>) {
  const start = setup(config)
  const running = new Map<number, ReturnType<typeof play>>()
  let next = 0, answers: number[] = []
  while (next < jobs.length || running.size) {
    while (next < jobs.length && running.size < config.parallel) {
      running.set(next, play(start, jobs[next], config.maxSteps, config.search, config.supervise))
      next++
    }
    const batch = [], results = []
    let n = 0
    for (const [i, g] of running) {
      const result = g.next(answers[n++])
      if (result.done) {
        results.push({ i, ...result.value })
        running.delete(i)
      } else batch.push({ i, ...result.value })
    }
    writeReply(!!config.binary, batch, results, config.registrationPrefix)
    if (batch.length) {
      const line = await lines.next()
      if (line.done) throw Error('Inference stopped')
      answers = JSON.parse(line.value)
      if (answers.length !== batch.length) throw Error('Wrong inference batch')
    } else answers = []
  }
}

async function main() {
  if (process.argv[2] === 'schema') {
    console.log(JSON.stringify(encoder(Number(process.argv[3] ?? 1)).schema))
    return
  }
  const lines = createInterface({ input: process.stdin })
  try {
    const input = lines[Symbol.asyncIterator]()
    for (;;) {
      const line = await input.next()
      if (line.done) break
      const config = JSON.parse(line.value)
      if (config.file) collect(config)
      else await serve(config, config.jobs, input)
      if (!config.persistent) break
    }
  } finally { lines.close() }
}

if (import.meta.main) await main()
