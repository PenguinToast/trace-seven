/** Verify offline catalogue trials against the current TypeScript engine. */
import assert from 'node:assert/strict'
import { lstatSync, readFileSync, realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { createHash } from 'node:crypto'
import { endianness } from 'node:os'
import type { Side, View } from '../../../types.ts'
import type { Card, Deck } from '../../../catalog.ts'
import { checkVisible } from './catalog_preflight.ts'
import { expanded, encoder, profile, checkFrame, visibleInstalls } from './expanded_catalog.ts'

export async function openEngine(dir: string) {
  const root = realpathSync(dir)
  const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
  const catalog: Parameters<typeof expanded>[0] = await load('catalog.ts')
  const { registry }: typeof import('../../../registry.ts') = await load('registry.ts')
  const lists: typeof import('../../../lists.ts') = await load('lists.ts')
  const { Match }: typeof import('../../../engine.ts') = await load('engine.ts')
  return { catalog, registry, lists, Match, ext: expanded(catalog) }
}

export function printData(c: Card) {
  const { id, title, faction, side, type, cost, link, advancement, strength, text,
    memory, points, trash, subtypes, unique, copies } = c
  return { id, title, faction, side, type, cost, link, advancement, strength, text,
    memory, points, trash, subtypes, unique, copies }
}

type Replay = { seeds: string[], choices: number[][] }

function inputs(path: string, count: number, limit: number): Replay {
  const stat = lstatSync(path)
  assert.ok(stat.isFile() && stat.size > 0 && stat.size <= 8 * 1024 * 1024)
  const input = JSON.parse(readFileSync(path, 'utf8'))
  assert.deepEqual(Object.keys(input).sort(), ['choices', 'seeds'])
  const { seeds, choices }: Replay = input
  assert.ok(Array.isArray(seeds) && Array.isArray(choices) && seeds.length === count && choices.length === count)
  const prefix = typeof seeds[0] === 'string' && /^([!-~][ -~]*)\/0$/.exec(seeds[0])?.[1]
  assert.ok(prefix)
  for (const [i, row] of choices.entries()) {
    assert.equal(seeds[i], prefix + '/' + i, 'Unordered replay seeds')
    assert.ok(Array.isArray(row) && row.length > 0 && row.length <= limit)
    assert.ok(row.every(x => Number.isSafeInteger(x) && x >= 0 && x < 32767), 'Invalid legal index')
  }
  return { seeds, choices }
}

type Engine = Awaited<ReturnType<typeof openEngine>>
type Game = InstanceType<Engine['Match']>

export type Check = {
  choose: (v: View) => number
  observe: (game: Game, v: View, selected: number) => void
  finish: (game: Game) => void
}

export function workload(pairs: [Deck, Deck][]) {
  assert.ok(pairs.length > 0)
  return { ...profile, games: pairs.length, warmup: 0, parallel: 1, seed: 'frozen-replay', mode: 'policy', pairs }
}

// In audit mode only the caller's action indices drive either Match. The
// headless Match uses the actor encoder. A second, full Match independently
// packs the same acting-seat views using the reference implementation.
export async function replay(engine: Engine, pairs: [Deck, Deck][],
  script: { seeds: string[], start: (deal: number) => Check } | { auditPath: string, expectedSeeds?: string[] }) {
  const { catalog, lists, Match, ext } = engine
  const { RunHistory, auditPacker, policyObservation, words, POLICY_LIMIT } = await encoder(ext)
  const audit = 'auditPath' in script ? inputs(script.auditPath, pairs.length, POLICY_LIMIT) : undefined
  const seeds = 'seeds' in script ? script.seeds : audit!.seeds
  assert.equal(seeds.length, pairs.length)
  if ('expectedSeeds' in script) assert.deepEqual(seeds, script.expectedSeeds, 'Changed schedule seeds')
  const choices = audit?.choices ?? pairs.map((): number[] => [])
  function play(deal: number, full: boolean) {
    const [corp, runner] = pairs[deal]
    assert.ok(lists.canPair(corp, runner) && corp.format === runner.format)
    if (audit) for (const deck of [corp, runner]) assert.deepEqual(catalog.validate(deck), [])
    const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
    const g = new Match(seeds[deal], corp, runner, undefined, undefined, false, corp.format,
      timing, full ? 'full' : 'headless')
    const history = new RunHistory(), previous: Partial<Record<Side, number[]>> = {}
    const pack = { corp: auditPacker(runner.cards, profile, history), runner: auditPacker(corp.cards, profile, history) }
    const check = 'start' in script ? script.start(deal) : undefined
    const digest = createHash('sha256'), word = Buffer.allocUnsafe(4)
    const tape = choices[deal]
    let steps = 0, passes = 0
    while (!g.winner) {
      assert.ok(steps < POLICY_LIMIT)
      const side = g.actingSeat, v = visibleInstalls(g.project(side))
      if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
        g.apply(side, v.actions[0].key)
        check?.observe(g, v, 0)
        passes++
        steps++
        continue
      }
      checkVisible(v, ext.map)
      const choose = check && !full
      const choice = choose ? check.choose(v) : tape[steps - passes]
      const action = v.actions[choice]
      assert.ok(action, 'Missing or illegal move at deal ' + deal + ' step ' + steps)
      let packed: Int16Array
      if (full) {
        const row = pack[side](v, previous[side], choice)
        packed = row.packed
        previous[side] = row.selected
      } else {
        const opponent = side === 'corp' ? runner : corp
        const row = policyObservation(v, opponent.cards, previous[side], profile, history)
        packed = words(row)
        previous[side] = (row.historyActions ?? row.actions)[choice]
        if (choose) tape.push(choice)
      }
      checkFrame(packed, side, v.actions.length)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      word.writeUInt32LE(bytes.length)
      digest.update(word).update(endianness() === 'BE' ? bytes.swap16() : bytes)
      word.writeUInt32LE(choice)
      digest.update(word)
      g.apply(side, action.key)
      check?.observe(g, v, choice)
      steps++
    }
    assert.equal(steps, tape.length + passes)
    check?.finish(g)
    return { deal, steps, passes, winner: g.winner, digest: digest.digest('hex') }
  }
  const checked = pairs.map((_, i) => {
    const live = play(i, false)
    assert.deepEqual(play(i, true), live)
    return live
  })
  return audit ? { checked } : { workload: workload(pairs), seeds, choices, checked }
}
