/** Headless training only. No saves, user accounts, network or game server. */
import { createHash } from 'node:crypto'
import { closeSync, openSync, readFileSync, writeFileSync } from 'node:fs'
import { createInterface } from 'node:readline'
import { cards, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { Match } from '../../engine.ts'
import { choose, type Memory, type Difficulty } from '../../ai.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { policyRoll } from '../../policyRoll.ts'
import type { Side } from '../../types.ts'
import { choose as historical } from '../guarded.ts'
import * as first from './encode.ts'
import * as second from './encode2.ts'
import { matchups, type Pool } from './decks.ts'
import { attack, counters, plan, type Search } from './planning.ts'
import { curriculum, openingHandicap } from './curriculum.ts'
import { options } from './options.ts'
import { observeStack, type StackMemory } from './stackMemory.ts'
import { writeReply } from './wire.ts'

const cardIds = Object.keys(cards).sort()
function encoder(version = 1) {
  if (![1, 2].includes(version)) throw Error('Unknown neural schema')
  const { dimensions, encode } = version === 2 ? second : first
  const hash = createHash('sha256')
  for (const name of version === 2 ? ['encode.ts', 'encode2.ts'] : ['encode.ts'])
    hash.update(readFileSync(new URL(name, import.meta.url), 'utf8').replaceAll('\r\n', '\n'))
  return { schema: { version, dimensions, cardIds, encoder: hash.digest('hex') }, encode }
}

type Options = {
  training?: boolean; persistent?: boolean; handicap?: number
  pool: Pool; seed: string; games: number; shard: number; workers: number; maxSteps: number
  file?: string; parallel: number; manual?: boolean; decks?: [Deck, Deck]; version?: number; search?: number
  selective?: boolean; supervise?: boolean; routes?: boolean; binary?: boolean; headless?: boolean
}
type Observation = ReturnType<typeof first.encode>

// Fixed little-endian int16 columns and variable counts, with no global cap on
// the number of cards or legal actions. Inference never receives hidden labels.
function pack(dimensions: typeof first.dimensions, row: Observation, answer = -1, game?: Match) {
  const { state, board, actions } = row
  const b = board.length, a = actions.length
  if (!a || a > 32767 || b > 32767 || state.length !== dimensions.state)
    throw Error('Invalid observation size')
  const words = new Int16Array(4 + state.length + b * (dimensions.board + 1) + a * dimensions.actions)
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

function setup(config: Options) {
  const { decks, pool, seed, manual, headless } = config
  const { encode, schema } = encoder(config.version)
  if (decks) {
    const [corp, runner] = decks
    if (corp.side !== 'corp' || runner.side !== 'runner' || !canPair(corp, runner) ||
        validate(corp).length || validate(runner).length) throw Error('Invalid custom matchup')
  }
  const width = decks ? 1 : matchups(pool).length
  return (index: number, practice = false) => {
    const deal = seed + '/' + index
    if (practice && (decks || (pool !== 'varied' && pool !== 'standard'))) throw Error('Invalid curriculum pool')
    const lesson = practice && !config.handicap && (pool === 'varied' || pool === 'standard')
      ? curriculum(deal, index, pool, manual, headless) : undefined
    const [corp, runner] = lesson ? [lesson.corp, lesson.runner] :
      decks ?? matchups(pool, Math.floor(index / width))[index % width]
    const timing = manual ? { corp: { manualWindows: true }, runner: { manualWindows: true } } : undefined
    const game = lesson?.game ?? new Match(deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined, timing, headless ? 'headless' : 'full')
    if (practice && config.handicap) {
      if (!config.training) throw Error('Opening handicaps are training-only')
      openingHandicap(game, config.handicap)
    }
    const previous: Partial<Record<Side, number[]>> = {}
    const schedule = !decks && (pool === 'dev' || pool === 'confirm') ? [corp.name, runner.name] : undefined
    return { game, deal, lists: { corp: runner.cards, runner: corp.cards }, corp, runner,
      previous, encode, schema, schedule, selective: config.selective, routes: !!config.routes,
      training: config.training }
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
        const side = game.actingSeat, v = game.project(side), list = lists[side]
        const x = observeDecision(v, 'hard', observed[side], list)
        const row = encode(config.selective ? options(v) : v, list, observed[side], previous[side])
        const key = choose(v, 'hard', teacher[side], list, true, policyRoll(deal, v))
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
  schedule?: string[]; planning?: ReturnType<typeof counters>; targets?: Record<Side, Buffer> }
type Request = { side: Side; pilot: 'net' | 'past' } & ({ row: Buffer } | { search: Search })

function* play(start: ReturnType<typeof setup>, job: Job, limit: number, count = 0, supervise = false): Generator<Request, End, number> {
  const { game, deal, lists, corp, runner, previous, encode, schema, schedule, selective, routes, training } =
    start(job.index, job.practice)
  const memory = memories()
  const archive = memories()
  const tried = { corp: new Set<number>(), runner: new Set<number>() }
  const stacks: Partial<Record<Side, StackMemory>> = {}
  const planning = count && (job.corp === 'net' || job.runner === 'net') ? counters() : undefined
  const targets: Record<Side, Buffer[]> = { corp: [], runner: [] }
  let steps = 0
  while (!game.winner && steps < limit) {
    const side = game.actingSeat, pilot = job[side], v = game.project(side), list = lists[side]
    if (pilot === 'net' || pilot === 'past') {
      const x = observeDecision(v, 'hard', memory[side], list)
      if (planning && pilot === 'net') stacks[side] = observeStack(v, stacks[side])
      const menu: ReturnType<typeof options> = selective ? options(v) : v
      const obs = encode(menu, list, memory[side], previous[side])
      const data = pack(schema.dimensions, obs, -1, supervise && pilot === 'net' ? game : undefined)
      if (supervise && pilot === 'net') {
        // Return labels only with a completed game, after the final action.
        const tail = data.subarray(data.length - 2 * obs.board.length)
        targets[side].push(Buffer.from(tail))
        tail.fill(255)
      }
      let index = yield { side, pilot, row: data }
      if (planning && pilot === 'net' && !menu.actions[index]?.plan) {
        const { preferred, search } = plan(x, memory[side], list, v.actions[index], policyRoll(deal, v),
          count, routes, tried[side], planning, stacks[side]!, (view, opponent, m, last) => {
            const leaf = encode(view, opponent, m, last)
            return { actions: leaf.actions, pack: () => pack(schema.dimensions, leaf).toString('base64') }
          })
        index = search ? yield { side, pilot, search } : v.actions.findIndex(a => a.key === preferred.key)
        if (v.actions[index]?.key !== preferred.key) {
          planning.changed++
          if (attack(preferred) && attack(v.actions[index])) planning.switched++
        }
      }
      const action = menu.actions[index]
      if (!action) throw Error('Illegal neural action at ' + deal)
      previous[side] = obs.actions[index]
      rememberAction(x, action, memory[side])
      game.apply(side, action.key, action.plan)
    } else if (pilot === 'guarded') {
      game.apply(side, historical(v, 'hard', archive[side]))
    } else {
      game.apply(side, choose(v, pilot, memory[side], pilot === 'hard' ? list : undefined, true, policyRoll(deal, v)))
    }
    steps++
  }
  const hashes = [corp, runner].map(d => createHash('sha256')
    .update(JSON.stringify([d.identity, Object.entries(d.cards).sort()])).digest('hex').slice(0, 16))
  return { winner: game.winner, reason: game.winCondition, steps, corp: corp.identity, runner: runner.identity,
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
    writeReply(!!config.binary, batch, results)
    if (batch.length) {
      const line = await lines.next()
      if (line.done) throw Error('Inference stopped')
      answers = JSON.parse(line.value)
      if (answers.length !== batch.length) throw Error('Wrong inference batch')
    } else answers = []
  }
}

if (process.argv[2] === 'schema') console.log(JSON.stringify(encoder(Number(process.argv[3] ?? 1)).schema))
else {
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
