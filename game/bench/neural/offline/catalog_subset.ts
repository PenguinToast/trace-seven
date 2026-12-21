/** E1181. Extract fixed interfaces with no listener, host, variable
 * cost, target restriction, retention or on-break exception. Preserve
 * physical card IDs even for Reboot printings that reuse a base rule.
 * --tapes plays 12 legal games. --scenarios uses 10 deliberately illegal Reboot
 * registrations to test the simulator only. --puzzles checks all 22 programs.
 * E1182 --decks emits the 12 legal pairs without any play or seed selection.
 * --audit PATH.json replays a fresh 12-deal {seeds,choices} input on
 * the legal pairs. No scripted decisions or outcomes enter this verification.
 * bun --no-env-file --no-install bench/neural/offline/catalog_subset.ts MAIN_GAME --catalog
 */
import assert from 'node:assert/strict'
import { lstatSync, readFileSync, realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { createHash } from 'node:crypto'
import { endianness } from 'node:os'
import type { Action, Side, View } from '../../../types.ts'
import type { Puzzle } from '../../../puzzles/types.ts'
import type { Deck } from '../../../catalog.ts'
import { checkVisible } from './catalog_preflight.ts'
import { expanded, encoder, profile, checkFrame } from './expanded_catalog.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const root = realpathSync(dir)
const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
const catalog: Parameters<typeof expanded>[0] = await load('catalog.ts')
const { registry }: typeof import('../../../registry.ts') = await load('registry.ts')
const ext = expanded(catalog)
function fields(x: object) {
  return Object.keys(x).filter(k => Reflect.get(x, k) !== undefined).sort().join()
}
const breakers = ext.ids.flatMap(id => {
  if (!catalog.historicalIds.has(id) && !catalog.rebootIds.has(id)) return []
  const d = registry[id], b = d.breaker
  if (!b || fields(d) !== 'breaker' || fields(b) !== 'breakCost,breaks,pump,pumpCost,type') return []
  const { type: target, breakCost: fee, breaks: batch, pumpCost: pump_cost, pump: boost } = b
  if (typeof fee !== 'number' || typeof pump_cost !== 'number' || typeof boost !== 'number') return []
  const { title, faction, side, type, cost, link, advancement, strength, text,
    memory, points, trash, subtypes, unique, copies } = catalog.cards[id]
  const card = { id, title, faction, side, type, cost, link, advancement, strength, text,
    memory, points, trash, subtypes, unique, copies }
  assert.equal(card.side, 'runner')
  assert.equal(card.type, 'program')
  assert.ok(card.subtypes.includes('icebreaker') && ['barrier', 'code gate', 'sentry', 'tracer'].includes(target))
  assert.ok([fee, batch, pump_cost, boost].every(n => Number.isSafeInteger(n) && n >= 0 && n < 32768))
  assert.ok(batch && (boost > 0) === (pump_cost > 0))
  return [{ id, index: ext.map.index(id), card, target, fee, batch, pump_cost, boost }]
})
assert.equal(breakers.length, 22)

// These are deterministic engine checks. Never score or train on their scripted decisions.
// Every eligible historical print has an opening hand with its target breaker and matching ice.
type Breaker = typeof breakers[number]
const openings: Record<string, number> = {
  aurora: 37, corroder: 6, force_of_nature: 6, garrote: 1, gingerbread: 2, leviathan: 6,
  mimic: 6, morning_star: 3, ninja: 12, peacock: 11, torch: 4, yog_0: 4,
}
const synthetic: Record<string, number> = {
  reboot_aurora: 15, reboot_force_of_nature: 10, reboot_garrote: 2, reboot_gingerbread: 0,
  reboot_leviathan: 0, reboot_morning_star: 2, reboot_ninja: 0, reboot_peacock: 8, reboot_torch: 0, reboot_yog_0: 0,
}
const targets: Record<string, string> = {
  barrier: 'palisade', 'code gate': 'whitespace', sentry: 'bumi_1_0', tracer: 'winchester',
}
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const lists: typeof import('../../../lists.ts') = await load('lists.ts')
const { Match }: typeof import('../../../engine.ts') = await load('engine.ts')
function pair(id: string, scenario: boolean): [Deck, Deck] {
  const a = lists.library['spar-hb'], b = lists.library['spar-anarch']
  const corp: Deck = { name: 'Test defense', format: 'unlimited', side: 'corp', identity: a.identity,
    cards: { ...a.cards, winchester: 3, seamless_launch: 3 } }
  const runner: Deck = { name: 'Test breaker', format: 'unlimited', side: 'runner', identity: b.identity,
    cards: { ...b.cards, [id]: 3, steelskin_scarring: 3 } }
  for (const k of ['spin_doctor', 'n_pot', 'tithe', 'predictive_planogram']) delete corp.cards[k]
  for (const k of ['creative_commission', 'carmen', 'mutual_favor']) delete runner.cards[k]
  assert.deepEqual(catalog.validate(corp), [])
  if (scenario) {
    // The physical Reboot card is intentionally outside this pool. The
    // matched historical registration must be legal, and this single
    // card substitution must account for the only registration error.
    corp.name = 'Synthetic Reboot fixture Corp'
    runner.name = 'Synthetic Reboot fixture Runner'
    const base = id.slice('reboot_'.length)
    assert.ok(id.startsWith('reboot_') && Object.hasOwn(openings, base))
    const legal = { ...runner.cards, [base]: runner.cards[id] }
    delete legal[id]
    assert.deepEqual(catalog.validate({ ...runner, cards: legal }), [])
    assert.equal(catalog.validate(runner).length, 1)
    assert.ok(!catalog.cards[id].formats.includes(runner.format))
  } else assert.deepEqual(catalog.validate(runner), [])
  assert.ok(lists.canPair(corp, runner))
  return [corp, runner]
}

function script(b: Breaker) {
  const ice = targets[b.target]
  let wall = false, rig = false, ran = false
  return (v: View) => {
    const m = v.actions, corp = v.side === 'corp'
    let a: Action | undefined
    if (v.phase === 'action') {
      if (corp && !wall) a = m.find(x => x.id === ice && x.server === 'hq')
      if (!corp && !rig) a = m.find(x => x.id === b.id && x.kind === 'play')
      else if (!corp && rig && !ran && v.runner.credits >= 12) a = m.find(x => x.kind === 'run' && x.server === 'hq')
      if (a) {
        if (corp) wall = true
        else if (rig) ran = true
        else rig = true
      }
      a ??= m.find(x => x.kind === (ran && corp ? 'draw' : 'credit'))
    }
    if (ran && corp) a ??= m.find(x => x.id === ice && x.kind === 'rez')
    if (!corp && v.phase === 'encounter-ice') a ??= m.find(x => x.id === b.id && x.dynamic === 'auto-pump-and-break')
    if (!corp && v.phase === 'movement') a ??= m.find(x => x.kind === 'jack-out')
    return m.indexOf(a ?? m.find(x => x.kind === 'continue') ?? m[0])
  }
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

function course(scenario: boolean) {
  const pool = scenario ? catalog.rebootIds : catalog.historicalIds
  const selected = breakers.filter(b => pool.has(b.id))
  assert.equal(selected.length, scenario ? 10 : 12)
  const pairs = selected.map(b => pair(b.id, scenario))
  const workload = { ...profile, games: selected.length, warmup: 0, parallel: 1, seed: 'frozen-replay', mode: 'policy', pairs }
  return { selected, workload }
}

async function tapes(scenario: boolean, auditPath?: string) {
  const { RunHistory, auditPacker, policyObservation, words, POLICY_LIMIT } = await encoder(ext)
  const { selected, workload } = course(scenario)
  const { pairs } = workload
  const seedsById = scenario ? synthetic : openings
  if (!auditPath) assert.deepEqual(selected.map(b => b.id), Object.keys(seedsById).sort())
  const audit = auditPath === undefined ? undefined : inputs(auditPath, selected.length, POLICY_LIMIT)
  const seeds = audit?.seeds ?? selected.map(b => 'e1181-' + b.id + '-' + seedsById[b.id] + '/0')
  const choices = audit?.choices ?? selected.map((): number[] => [])
  function play(b: Breaker, deal: number, replay: boolean) {
    const [corp, runner] = pairs[deal]
    const g = new Match(seeds[deal], corp, runner, undefined, undefined, false, 'unlimited',
      timing, replay ? 'full' : 'headless')
    const history = new RunHistory(), previous: Partial<Record<Side, number[]>> = {}
    const pack = { corp: auditPacker(runner.cards, profile, history), runner: auditPacker(corp.cards, profile, history) }
    const pick = replay ? undefined : script(b), digest = createHash('sha256'), word = Buffer.allocUnsafe(4)
    let steps = 0, passes = 0, breaks = 0
    const tape = choices[deal]
    while (!g.winner) {
      assert.ok(steps < POLICY_LIMIT)
      const side = g.actingSeat, v = g.project(side)
      if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
        g.apply(side, v.actions[0].key)
        passes++
        steps++
        continue
      }
      checkVisible(v, ext.map)
      const choice = pick ? pick(v) : tape[steps - passes]
      const action = v.actions[choice]
      assert.ok(action, 'Missing or illegal move at deal ' + deal + ' step ' + steps)
      let packed: Int16Array
      if (replay) {
        const row = pack[side](v, previous[side], choice)
        packed = row.packed
        previous[side] = row.selected
      } else {
        const opponent = side === 'corp' ? runner : corp
        const row = policyObservation(v, opponent.cards, previous[side], profile, history)
        packed = words(row)
        previous[side] = (row.historyActions ?? row.actions)[choice]
        tape.push(choice)
      }
      checkFrame(packed, side, v.actions.length)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      word.writeUInt32LE(bytes.length)
      digest.update(word).update(endianness() === 'BE' ? bytes.swap16() : bytes)
      word.writeUInt32LE(choice)
      digest.update(word)
      g.apply(side, action.key)
      if (!audit && action.dynamic === 'auto-pump-and-break') {
        assert.equal(action.id, b.id)
        assert.equal(g.run?.ice?.id, targets[b.target])
        assert.ok(g.run?.subs.length && g.run.subs.every(s => s.by?.id === b.id))
        assert.equal(v.runner.credits - g.runner.credits, action.creditCost)
        breaks++
      }
      steps++
    }
    assert.equal(steps, tape.length + passes)
    if (!audit) assert.equal(breaks, 1)
    return { deal, steps, passes, winner: g.winner, digest: digest.digest('hex') }
  }
  if (audit) return { checked: selected.map((b, i) => play(b, i, true)) }
  const checked = selected.map((b, i) => {
    const live = play(b, i, false)
    assert.deepEqual(play(b, i, true), live)
    return live
  })
  return { workload, seeds, choices, checked }
}

// No Reboot identity is available in the 613-print pool. Exercise the
// physical programs in explicit fixtures instead of inventing a legal list.
async function puzzles() {
  const { findPuzzle }: typeof import('../../../puzzles/index.ts') = await load('puzzles/index.ts')
  const { puzzleDecks }: typeof import('../../../puzzles/setup.ts') = await load('puzzles/setup.ts')
  const { RunHistory, policyObservation, words } = await encoder(ext)
  const start = findPuzzle('pressure-test')!
  function run(b: Breaker, ice: string, credits: number, canPay: boolean) {
    const p: Puzzle = { ...start, clicks: 3, rig: [b.id], servers: [{ id: 'hq', ice: [ice], root: [] }],
      runner: { ...start.runner, credits } }
    const { corp, runner } = puzzleDecks(p)
    const g = new Match('e1181', corp, runner, undefined, p, false, undefined, timing, 'headless')
    const go = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')
    assert.ok(go)
    g.apply('runner', go.key)
    for (let i = 0; g.project(g.actingSeat).phase !== 'encounter-ice'; i++) {
      const side = g.actingSeat, pass = g.project(side).actions.find(a => a.kind === 'continue')
      assert.ok(i < 32 && pass)
      g.apply(side, pass.key)
    }
    assert.equal(g.actingSeat, 'runner')
    const v = g.project('runner')
    checkVisible(v, ext.map)
    const row = policyObservation(v, corp.cards, undefined, profile, new RunHistory())
    checkFrame(words(row), 'runner', v.actions.length)
    const full = v.actions.findIndex(a => a.id === b.id && a.dynamic === 'auto-pump-and-break')
    assert.equal(full >= 0, canPay, b.id)
    if (!canPay) return
    assert.equal(v.actions[full].creditCost, credits)
    assert.equal(row.actions[full][0], b.index)
    g.apply('runner', v.actions[full].key)
    assert.equal(g.runner.credits, 0)
    assert.ok(g.run?.subs.length && g.run.subs.every(s => s.by?.id === b.id))
  }
  let underfunded = 0, exact = 0, wrongType = 0
  for (const b of breakers) {
    // Winchester gains one more subroutine when protecting HQ. The
    // remaining fixtures each have two fixed rows and no strength bonus.
    const ice = b.target === 'barrier' ? 'maskirovka' : targets[b.target]
    const count = ice === 'winchester' ? 3 : 2
    const strength = catalog.cards[ice].strength
    assert.ok(strength !== null && b.card.strength !== null)
    const gap = Math.max(0, strength - b.card.strength)
    assert.ok(!gap || b.boost)
    const credits = (gap ? Math.ceil(gap / b.boost) * b.pump_cost : 0) + Math.ceil(count / b.batch) * b.fee
    run(b, ice, credits, true)
    exact++
    if (credits) {
      run(b, ice, credits - 1, false)
      underfunded++
    }
    run(b, b.target === 'barrier' ? 'whitespace' : 'maskirovka', 20, false)
    wrongType++
  }
  return { exact, underfunded, wrongType }
}

if (mode === '--catalog') console.log(JSON.stringify({ breakers }))
else if (mode === '--tapes' || mode === '--scenarios') console.log(JSON.stringify(await tapes(mode === '--scenarios')))
else if (mode === '--puzzles') console.log(JSON.stringify(await puzzles()))
else if (mode === '--decks') console.log(JSON.stringify(course(false).workload))
else if (mode === '--audit') console.log(JSON.stringify(await tapes(false, rest[0])))
else throw Error('Expected --catalog, --tapes, --scenarios, --puzzles --decks or --audit PATH.json')
