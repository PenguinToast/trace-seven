/** E1064. Run from the research game directory, CPU only.
 * bun --no-env-file --no-install bench/neural/offline/catalog_preflight.ts --candidate ../../netrunner/game
 * --survey continues at the next independent deal on error, still exits nonzero.
 * --legacy is diagnostic only. It sets main's last unversioned pool *after*
 * opening, before applying the mulligan. The normal check uses current rules.
 * --tapes instead emits verified current-engine compact-9 JSONL (one per game).
 * Print a divergent prefix for Rust with --start 4 --games 1 --repro.
 * This is a migration check, never a replacement for the sealed training referee.
 */
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync, realpathSync } from 'node:fs'
import { endianness } from 'node:os'
import { resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { cards, validate, type Card, type Deck } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import { canPair } from '../../../lists.ts'
import type { Face, Side, View } from '../../../types.ts'
import { randomChoice } from '../../rust/oracle.ts'
import { auditPacker, forcedPasses, POLICY_LIMIT, RunHistory, policyObservation, words } from '../../rust/tensor.ts'
import { diverseRotation } from './diverse_rotation.ts'

const vocabulary = 'd7ec0519c4cc51215a9e5ba04fbdf186beaeba5b48c6d27e5567986e912c3ae1'
const table = '9bdb455821cf30d41f0533e0a0e4c26e3b823ee79b76c007273353c6d670f89e'
const research = fileURLToPath(new URL('../../../', import.meta.url))
const hash = (text: string) => createHash('sha256').update(text).digest('hex')
const sides = ['corp', 'runner'] as const
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const current = { forced_passes: true, live_ice: true, subroutines: true, captions: true,
  run_history: true, access_links: true, current_links: true }
type Pair = [Deck, Deck]

// The Rust catalog sorts data/cards.json, numbering from one. Compact 9/10
// use the research copy of this order, including all banned prints. Never
// expand a checkpoint's vocabulary by enumerating the candidate registry.
export function trainingMap(primary: string[], catalog: Record<string, Card>) {
  const ids = primary.slice().sort()
  if (ids.length !== 613 || hash(JSON.stringify(ids)) !== vocabulary) throw Error('Changed primary print order')
  if (hash(JSON.stringify(Object.keys(cards).sort())) !== vocabulary) throw Error('Changed frozen encoder catalog')
  const indices = new Map(ids.map((id, i) => [id, i + 1]))
  const index = (id: string) => {
    const n = indices.get(id)
    if (!n) throw Error('Unregistered training print ' + id)
    return n
  }
  for (const id of ids) {
    const a = cards[id], b = catalog[id]
    if (b?.id !== id || b.code !== a.code || b.side !== a.side || b.type !== a.type)
      throw Error('Changed or missing design ' + id)
  }
  const all = Object.keys(catalog).sort()
  let aliases = 0, overflow = 0
  all.forEach((id, i) => {
    const n = indices.get(id)
    if (!n) {
      if (catalog[id].formats.some(f => f === 'standard' || f === 'open')) index(id)
    } else if (n !== i + 1) {
      if (i >= ids.length) overflow++
      else aliases++
    }
  })
  function registration(d: Deck) {
    return { identity: index(d.identity), cards: Object.keys(d.cards).sort().map(id => [index(id), d.cards[id]]) }
  }
  return { index, registration, prints: all.length, aliases, overflow }
}

type TrainingMap = ReturnType<typeof trainingMap>

export function readMap(root: string, catalog: Record<string, Card>) {
  const primary: Card[] = JSON.parse(readFileSync(resolve(root, 'data/cards.json'), 'utf8'))
  return trainingMap(primary.map(c => c.id), catalog)
}

// The frozen encoders assign zero to an absent face. An unfamiliar *visible*
// print must never masquerade as a card back or fall back to a linked row.
export function checkVisible(v: View, map: TrainingMap) {
  if (!v.decklist) throw Error('Missing acting registration')
  for (const id in v.decklist) map.index(id)
  const print = (id?: string) => { if (id !== undefined) map.index(id) }
  function face(f: Face) {
    print(f.id)
    print(f.seenId)
    f.hosted?.forEach(face)
  }
  for (const p of [v.corp, v.runner]) {
    face(p.identity)
    for (const pile of [p.hand, p.discard, p.scored, p.other]) pile.forEach(face)
  }
  v.rig.forEach(face)
  for (const s of v.servers) {
    s.ice.forEach(face)
    s.root.forEach(face)
  }
  if (v.focus) face(v.focus)
  print(v.accessing?.id)
  print(v.runSource?.id)
  print(v.run?.replacement?.source.id)
  print(v.psiBid?.id)
  v.pickProgress?.orderedPrints?.forEach(print)
  v.choices?.forEach(a => print(a.id))
  for (const a of v.actions) {
    print(a.id)
    print(a.accessSource)
  }
}

// Normal new games have no version argument. Follow the historical rules
// fixtures on an isolated match only. The opening itself remains current.
function legacyEngine(Engine: typeof Match) {
  return class extends Engine {
    constructor(...args: ConstructorParameters<typeof Match>) {
      super(...args)
      if (this.serial !== 0 || this.project(this.actingSeat).phase !== 'mulligan')
        throw Error('Expected an untouched opening')
      Object.assign(this, { cardPoolVersion: 1 })
      if (Reflect.get(this, 'cardPoolVersion') !== 1) throw Error('Cannot select legacy pool')
    }
  }
}

function opening(Engine: typeof Match, [corp, runner]: Pair, seed: string) {
  return new Engine(seed, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, timing, 'headless')
}

function lane(Engine: typeof Match, pair: Pair, seed: string) {
  const [corp, runner] = pair
  const game = opening(Engine, pair, seed)
  // The production engine lacks the headless shortcut. Read only the seat's
  // typed event window. Keep the cursor current even across sole Continues.
  const transcript = game.transcript
  const stream = typeof transcript.eventWindow === 'function' ? transcript : {
    eventWindow(side: Side) {
      const { events, eventCount } = transcript.project(side)
      return { eventCount, events: events ?? [] }
    },
  }
  const profiles = [false, true].map(structured_runs => {
    const history = new RunHistory(structured_runs)
    const previous: Partial<Record<Side, number[]>> = {}
    return {
      history,
      read(v: View, choice: number) {
        const opponent = v.side === 'corp' ? runner : corp
        const row = policyObservation(v, opponent.cards, previous[v.side], { ...current, structured_runs }, history)
        const selected = (row.historyActions ?? row.actions)[choice]
        previous[v.side] = selected
        return { ...row, selected, wire: Buffer.from(words(row).buffer) }
      },
    }
  })
  return { game, profiles, apply(v: View, choice: number) {
    game.apply(v.side, v.actions[choice].key)
    profiles[1].history.afterStep({ transcript: stream })
  } }
}

type Row = ReturnType<ReturnType<typeof lane>['profiles'][number]['read']>

function compare(a: Row, b: Row) {
  if (!a.wire.equals(b.wire)) {
    const check = (label: string, x: number[], y: number[]) => {
      if (x.length !== y.length) throw Error(label + ' width changed')
      const i = x.findIndex((n, i) => n !== y[i])
      if (i >= 0) throw Error(label + '[' + i + '] ' + x[i] + ' vs ' + y[i])
    }
    check('state', a.state, b.state)
    for (const key of ['board', 'actions'] as const) {
      if (a[key].length !== b[key].length) throw Error(key + ' row count changed')
      a[key].forEach((r, i) => check(key + '[' + i + ']', r, b[key][i]))
    }
    throw Error('Wire bytes changed')
  }
  if (a.selected.length !== b.selected.length || a.selected.some((n, i) => n !== b.selected[i]))
    throw Error('Selected history row changed')
}

function menu(v: View) {
  return [v.phase, v.focus?.id, v.actions.length, v.actions.slice(0, 6).map(a => [a.kind, a.mode ?? a.access ?? a.pickPurpose ?? a.id])]
}

function stats() {
  return { steps: 0, passes: 0, decisions: { corp: 0, runner: 0 }, wins: { corp: 0, runner: 0 },
    promptChanges: 0, labelChanges: 0, runs: 0 }
}

function play(Engine: typeof Match, pair: Pair, seed: string, map: TrainingMap,
  totals: ReturnType<typeof stats>, digest: ReturnType<typeof createHash>, repro = false) {
  const left = lane(Match, pair, seed), right = lane(Engine, pair, seed)
  digest.update(seed)
  const choices: number[] = []
  let step = 0, where = 'initial'
  try {
    for (; step < POLICY_LIMIT; step++) {
      const side = left.game.actingSeat
      where = side
      if (right.game.actingSeat !== side) throw Error('Changed acting seat')
      const a = left.game.project(side), b = right.game.project(side)
      if (a.side !== side || b.side !== side || a.decision !== side || b.decision !== side ||
          a.phase !== b.phase || !a.actions.length || a.actions.length !== b.actions.length)
        throw Error('Changed decision ' + JSON.stringify(menu(a)) + ' vs ' + JSON.stringify(menu(b)))
      where += '/' + a.phase
      const choice = randomChoice(seed, step, a.actions)
      if (a.actions.length === 1 && a.actions[0].kind === 'continue' && b.actions[0].kind === 'continue') {
        totals.passes++
      } else {
        checkVisible(a, map)
        checkVisible(b, map)
        for (const [i, x] of a.actions.entries()) {
          const y = b.actions[i]
          if (x.kind !== y.kind || x.pickPurpose !== y.pickPurpose || x.access !== y.access || x.mode !== y.mode ||
              x.abilityMode !== y.abilityMode || x.trigger !== y.trigger || x.dynamic !== y.dynamic || x.answer !== y.answer)
            throw Error('Changed legal option ' + i + ' (' + x.kind + ' vs ' + y.kind + ')')
          totals.labelChanges += Number(x.label !== y.label)
        }
        totals.promptChanges += Number(a.prompt !== b.prompt)
        totals.decisions[side]++
        totals.runs += Number(a.actions[choice].kind === 'run')
        for (const [i, profile] of left.profiles.entries()) {
          where = side + '/' + a.phase + '/compact-' + (9 + i)
          const row = profile.read(a, choice)
          compare(row, right.profiles[i].read(b, choice))
          digest.update(row.wire)
        }
      }
      if (repro && !(a.actions.length === 1 && a.actions[0].kind === 'continue')) choices.push(choice)
      digest.update(JSON.stringify([side, step, choice]))
      left.apply(a, choice)
      right.apply(b, choice)
      totals.steps++
      if (left.game.winner !== right.game.winner || left.game.winCondition !== right.game.winCondition)
        throw Error('Changed terminal outcome')
      if (left.game.winner) {
        totals.wins[left.game.winner]++
        digest.update(left.game.winner)
        return
      }
    }
    throw Error('Incomplete game')
  } catch (error) {
    // replay-policy accepts the original seed separately. The prefix contains
    // only agreed compact-9 decisions, excluding compulsory Continue windows.
    if (repro) console.log(JSON.stringify({ seed, pair, step, where, choices, profile: current,
      candidatePool: Reflect.get(right.game, 'cardPoolVersion'), failure: String(error) }))
    throw Error(seed + ' step ' + step + ' ' + where + ' ' + String(error), { cause: error })
  }
}

// Mirror audit.ts framing, including the byte length and the unsigned move.
// Use an independent current-engine game and worker packer for the second
// pass. The first game projects every window and never caches registrations.
export function currentTape(Engine: typeof Match, pair: Pair, seed: string, map: TrainingMap, deal: number,
                            prescribed?: readonly number[]) {
  const choices: number[] = []
  function run(replay: boolean) {
    const game = opening(Engine, pair, seed)
    const history = new RunHistory()
    const previous: Partial<Record<Side, number[]>> = {}
    const pack = { corp: auditPacker(pair[1].cards, current, history), runner: auditPacker(pair[0].cards, current, history) }
    const digest = createHash('sha256'), word = Buffer.allocUnsafe(4)
    let steps = 0, passes = 0
    while (!game.winner) {
      if (steps >= POLICY_LIMIT) throw Error('Incomplete game ' + seed)
      const side = game.actingSeat, v = game.project(side)
      if (!replay && v.actions.length === 1 && v.actions[0].kind === 'continue') {
        game.apply(side, v.actions[0].key)
        passes++
        steps++
        continue
      }
      checkVisible(v, map)
      const choice = replay ? choices[steps - passes] :
        prescribed ? prescribed[choices.length] : randomChoice(seed, steps, v.actions)
      if (!Number.isSafeInteger(choice) || !v.actions[choice]) throw Error('Invalid replay choice ' + seed + ' step ' + steps)
      let packed: Int16Array
      if (replay) {
        const row = pack[side](v, previous[side], choice)
        packed = row.packed
        previous[side] = row.selected
      } else {
        const opponent = pair[side === 'corp' ? 1 : 0]
        const row = policyObservation(v, opponent.cards, previous[side], current, history)
        packed = words(row)
        previous[side] = (row.historyActions ?? row.actions)[choice]
        choices.push(choice)
      }
      const [board, menu, pick, reward, seat] = packed
      if (board < 1 || menu !== v.actions.length || pick !== -1 || reward !== 0 || seat !== Number(side === 'runner') ||
          packed.length !== 52 + 33 * board + 36 * menu || !packed.subarray(-board).every(n => n === -1))
        throw Error('Unmasked or malformed compact-9 frame ' + seed + ' step ' + steps)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      word.writeUInt32LE(bytes.length)
      digest.update(word)
      digest.update(endianness() === 'BE' ? bytes.swap16() : bytes)
      word.writeUInt32LE(choice)
      digest.update(word)
      game.apply(side, v.actions[choice].key)
      steps++
      if (replay) {
        const next = forcedPasses(game, steps, typeof game.soleContinueKey === 'function')
        steps += next.passes
        passes += next.passes
      }
    }
    if (!sides.includes(game.winner) || steps !== choices.length + passes) throw Error('Invalid terminal ' + seed)
    return { deal, winner: game.winner, steps, passes, digest: digest.digest('hex') }
  }
  const checked = run(false)
  if (prescribed && prescribed.length !== choices.length) throw Error('Surplus replay choices ' + seed)
  if (JSON.stringify(checked) !== JSON.stringify(run(true))) throw Error('Independent audit disagreed ' + seed)
  return { seed, pair, choices, checked }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { candidate: { type: 'string' }, survey: { type: 'boolean' },
    tapes: { type: 'boolean' }, legacy: { type: 'boolean' }, repro: { type: 'boolean' }, arm: { type: 'string', default: 'a' },
    round: { type: 'string', default: '0' }, start: { type: 'string', default: '0' }, games: { type: 'string' } } })
  const arm = values.arm, round = Number(values.round), start = Number(values.start), games = Number(values.games ?? 432 - start)
  if (values.tapes && (values.legacy || values.survey || values.repro)) throw Error('Tapes require current rules only')
  if (!values.candidate || (values.repro && games !== 1) || (arm !== 'a' && arm !== 'b') || ![round, start, games].every(Number.isSafeInteger) ||
      round < 0 || round >= 40 || start < 0 || games < 1 || start + games > 432) throw Error('Invalid E1056 slice')
  const root = realpathSync(values.candidate)
  if (root === realpathSync(research)) throw Error('Expected an independent candidate game directory')
  const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
  const candidate: typeof import('../../../catalog.ts') = await load('catalog.ts')
  const other: typeof import('../../../lists.ts') = await load('lists.ts')
  const { Match: Engine }: typeof import('../../../engine.ts') = await load('engine.ts')
  if (Engine === Match || candidate.cards === cards) throw Error('Engine roots aliased')
  const base = readMap(research, cards), map = readMap(root, candidate.cards)
  const pool = await load('engine/cardPool.ts')
  if (values.legacy) {
    if (pool.lastUnversionedPool !== 1) throw Error('Missing unversioned pool')
    trainingMap(pool.cardPool({ cardPoolVersion: 1 }).all.map((c: Card) => c.id), candidate.cards)
  }
  const Referee = values.legacy ? legacyEngine(Engine) : Engine
  const { decks, registrations } = diverseRotation(2192, 40)
  if (hash(JSON.stringify({ decks, registrations }) + '\n') !== table) throw Error('Changed E1056 schedule')
  const registered = decks.map(d => {
    const left = base.registration(d), right = map.registration(d)
    if (JSON.stringify(left) !== JSON.stringify(right) || validate(d).length || candidate.validate(d).length)
      throw Error('Changed registration ' + d.name)
    return [d.identity, ...Object.keys(d.cards)]
  })
  for (const rows of registrations) for (const [c, r] of rows)
    if (!canPair(decks[c], decks[r]) || !other.canPair(decks[c], decks[r])) throw Error('Invalid pair ' + c + '/' + r)
  const totals = stats(), digest = createHash('sha256'), exposed = new Set<string>()
  let failed = 0
  for (let deal = start; deal < start + games; deal++) {
    const [c, r] = registrations[round][deal]
    for (const i of [c, r]) for (const id of registered[i]) exposed.add(id)
    const seed = 'placement-' + arm + '-0/' + round + '/0/' + deal
    const pair: Pair = [decks[c], decks[r]]
    if (values.tapes) {
      const tape = currentTape(Engine, pair, seed, map, deal - start)
      if (!process.stdout.write(JSON.stringify(tape) + '\n')) await once(process.stdout, 'drain')
      continue
    }
    const result = stats(), trace = createHash('sha256')
    try {
      play(Referee, pair, seed, map, result, trace, values.repro)
    } catch (error) {
      if (!values.survey) throw error
      console.error(String(error))
      failed++
      continue
    }
    digest.update(trace.digest())
    for (const k of ['steps', 'passes', 'promptChanges', 'labelChanges', 'runs'] as const) totals[k] += result[k]
    for (const side of sides) {
      totals.decisions[side] += result.decisions[side]
      totals.wins[side] += result.wins[side]
    }
  }
  if (games === 432 && exposed.size !== 613) throw Error('Incomplete full-pool round')
  if (failed) process.exitCode = 1
  if (!values.tapes) console.log(JSON.stringify({ vocabulary, table, arm, round, start, games, failed, matched: games - failed,
    rules: values.legacy ? 'legacy-after-opening' : 'current', version: values.legacy ? 1 : pool.currentCardPool,
    decks: decks.length, prints: map.prints,
    aliases: map.aliases, overflow: map.overflow, exposed: exposed.size, ...totals, digest: digest.digest('hex') }))
}
