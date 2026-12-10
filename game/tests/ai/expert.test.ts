import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { expert, counters, standard } from '../../ai/simulation/expert.ts'
import { behavior, features, location, snapshot } from '../../ai/simulation/features.ts'
import { branch, information, sample } from '../../ai/simulation/position.ts'
import { finale, spar } from '../../heist/expertData.ts'
import { plan } from '../../heist/raidBench.ts'
import { planHeist, type Heist } from '../../heist/model.ts'
import { report } from '../../heist/setup.ts'
import { toHeadquarters } from '../heist/finish.ts'
import type { Match } from '../../engine.ts'
import type { Side, View } from '../../types.ts'

function window(g: Match, target: Side) {
  const m: Record<Side, Memory> = { runner: {}, corp: {} }
  for (let k = 0; k < 150; k++) {
    const s = g.actingSeat, v = g.project(s)
    if (s === target && v.phase === 'action' && v.active === target) return { v, mem: m[s] }
    g.apply(s, choose(v, 2, m[s]))
  }
  throw Error('Missing action window')
}

test('Reordering the projected card counts preserves sampled deals for both seats', () => {
  for (const seat of ['corp', 'runner'] as const) {
    const { v, mem } = window(spar('count-order', 0, 'faction'), seat)
    const deal = (view: View) => {
      const x = observeDecision(view, 2, structuredClone(mem))
      return sample(x, information(x)!, 0)!.puzzle
    }
    const decklist = Object.fromEntries(Object.entries(v.decklist!).reverse())
    assert.deepEqual(deal({ ...v, decklist }), deal(v))
  }
})

test('Search stops when a challenger cannot qualify and keeps a tie at the support threshold eligible', () => {
  for (const seat of ['runner', 'corp'] as const) {
    const seed = seat === 'runner' ? 'search-bound' : 'search-bound-50'
    const { v, mem } = window(spar(seed, seat === 'runner' ? 2 : 1, 'faction'), seat)
    const config = { ...standard, worlds: 6, width: 2, support: seat === 'runner' ? .6 : 5 / 6 }
    const full = counters(), fast = counters()
    const a = structuredClone(mem), b = structuredClone(mem)
    const regular = expert(seat, config, fast)(v, a)
    const explained = expert(seat, { ...config, explain: true }, full)(v, b)
    assert.equal(regular, explained)
    assert.deepEqual(a, b)
    const decision = full.decisions![0]
    if (seat === 'runner') {
      assert.equal(decision.selected, 0)
      assert.ok(fast.branches < full.branches)
    } else {
      assert.equal(decision.valid, 6)
      assert.equal(decision.choices[decision.selected].better, 5)
      assert.equal(fast.changed, 1)
    }
  }
})

// Compare a real search with one challenger before and after changing only private information.
function checkPrivacy(g: Match, seat: Side, briefing?: Heist) {
  const { v, mem } = window(g, seat)
  const decide = (view: View) => {
    const x = observeDecision(view, 2, structuredClone(mem)), info = information(x)!
    const worlds = [0, 1, 2].map(i => sample(x, info, i)!.puzzle)
    const counts = counters()
    const select = expert(seat, { ...standard, explain: true, worlds: 2, width: 2 }, counts, briefing)
    const key = select(view, structuredClone(mem))
    assert.equal(counts.decisions?.length, 1)
    const trace = counts.decisions![0], a = view.actions.find(a => a.key === key)!
    assert.equal(trace.choices[trace.selected].action, a.label)
    return {
      worlds, trace, pick: [a.kind, a.server, a.id, a.abilityIndex], vector: features(view),
      observations: seat === 'runner' ? behavior(view) : undefined,
    }
  }
  const prior = decide(v)
  const other = seat === 'runner' ? 'corp' : 'runner'
  const { hand, deck } = g[other]
  const p = hand[0], q = deck.find(f => f.id !== p.id)!
  deck[deck.indexOf(q)] = p
  hand[0] = q
  q.zone = 'hand'
  p.zone = 'deck'
  g.corp.deck.reverse()
  g.runner.deck.reverse()
  if (seat === 'runner') {
    const hidden = g.servers.flatMap(s => s.root).find(f => !f.rezzed && !f.faceup)
    assert.ok(hidden)
    hidden.uid = 'renamed-hidden-root'
  }
  assert.deepEqual(decide(g.project(seat)), prior)
  const omni = g.project('omni')
  assert.equal(information(observeDecision(omni, 2, {})), undefined)
  assert.throws(() => features(omni), /projection/)
  assert.throws(() => expert(other, standard, counters())(v, {}), /own seat/)
}

test('Corp search cannot distinguish private grip and draw order swaps, in either sparring or Headquarters', () => {
  const { h, seed } = plan('hidden-hand', 2, 4)
  checkPrivacy(finale(toHeadquarters(h), seed), 'corp')
  checkPrivacy(spar('hidden-hand', 0, 'faction'), 'corp')
})

test('Private HQ, deck order and hidden handles cannot change Runner search with or without a briefing', () => {
  const { h, seed } = plan('swap-read', 0, 1)
  const scouted = { ...toHeadquarters(h), ...report(h, seed, ['hq', 'rd']) }
  checkPrivacy(finale(scouted, seed), 'runner', scouted)
  const unknown = toHeadquarters({ ...planHeist('jeitinho', 1, 5), corp: 'nbn' })
  checkPrivacy(finale(unknown, 'simulation-test/nbn/1'), 'runner')
})

test('Scouted guards stay on their original ice, unknown remotes have no persistent identity across replacements', () => {
  const { h, seed } = plan('vis-check', 2, 4)
  const ready = { ...toHeadquarters(h), ...report(h, seed, ['hq', 'rd']) }
  const g = finale(ready, seed)
  const guard = g.project('runner').servers.find(s => s.id === 'hq')!.ice[0]
  assert.ok(!guard.id && ready.scouts?.hq)
  const guards = new Map([[guard.uid, ready.scouts.hq]])
  const { v, mem } = window(g, 'runner')
  const x = observeDecision(v, 2, mem), info = information(x, { guards, ice: ready.dossier?.ice })!
  for (let i = 0; i < 4; i++) {
    const w = sample(x, info, i)!
    const t = w.puzzle.servers!.find(s => s.id === 'hq')!.ice![0]
    assert.equal(typeof t === 'string' ? t : t.id, ready.scouts.hq)
    const b = branch(x, w)!
    assert.equal(b.synthetic.servers.find(s => s.id === 'hq')!.ice[0].id, undefined)
  }
  // The Corp may have rezzed every asset. Model one unknown installation
  // explicitly so the replacement check is independent of that decision.
  const observed = structuredClone(v)
  const server = observed.servers.find(t => t.id === 'remote1')!
  const unknown = { uid: 'old-install' }
  server.root = [unknown]
  const prev = snapshot(observed)
  observed.turn++
  const same = location(observed, server, prev)
  unknown.uid = 'new-install'
  const replacement = location(observed, server, prev)
  assert.notDeepEqual(replacement, same)
  const again = snapshot(observed, prev)
  assert.equal(again.known[unknown.uid].since, observed.turn)
  assert.throws(() => behavior(g.project('corp')), /Runner view/)
})

test('Reconstruction preserves the negative point on a scored Nightmare Archive for both seats', () => {
  const g = spar('nightmare-check', 0, 'advanced')
  window(g, 'corp')
  const p = [...g.corp.hand, ...g.corp.deck].find(p => p.id === 'nightmare_archive')!
  assert.ok(p)
  g.move(p, 'scored', 'runner')
  p.marks.bonusPoints = -1
  g.check()
  const current = g.project('corp')
  assert.equal(current.runner.points, -1)
  const x = observeDecision(current, 2, {})
  const synth = branch(x, sample(x, information(x)!, 0)!)!
  assert.equal(synth.synthetic.runner.points, -1)
  assert.equal(synth.g.project('runner').runner.points, -1)
})

test('Missing deck hypotheses use the same action and memory as the shared pilot', () => {
  const g = spar('unknown-identity', 2, 'faction')
  const { v, mem } = window(g, 'runner')
  delete v.decklist
  const m = structuredClone(mem), expected = structuredClone(mem)
  const stats = counters()
  const actual = expert('runner', standard, stats)(v, m)
  assert.equal(actual, choose(v, 2, expected))
  assert.deepEqual(m, expected)
  assert.equal(stats.skipped, 1)
})

test('Security III hypotheses use the upgraded Overwrite deck even without a commander', () => {
  const { h, seed } = plan('overwrite-hypothesis', 3, 3)
  const ready = { ...toHeadquarters(h), ...report(h, seed, ['hq']) }
  const g = finale(ready, seed)
  const { v, mem } = window(g, 'runner')
  assert.equal(v.heist!.plan, 'overwrite')
  const x = observeDecision(v, 2, mem)
  const info = information(x, { security: 3 })!
  assert.ok(info.hypotheses.length > 0)
  assert.ok(info.hypotheses.every(p => p.includes('nightmare_archive') && !p.includes('nico_campaign')))
})
