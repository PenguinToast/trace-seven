import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { rank } from '../../ai/policy.ts'
import { expert, counters, standard } from '../../ai/simulation/expert.ts'
import { behavior, features, location, snapshot } from '../../ai/simulation/features.ts'
import { branch, information, sample } from '../../ai/simulation/position.ts'
import { next, track, record, follow } from '../../ai/simulation/plans.ts'
import { prepared, finale, spar } from '../../heist/expertData.ts'
import { brief, choices, decideMeta, scenarios, strategic } from '../../heist/expertMeta.ts'
import { plan } from '../../heist/raidBench.ts'
import { profile } from '../../heist/corp.ts'
import { chooseKit, kitFeatures, kits } from '../../heist/kitData.ts'
import { scout } from '../../heist/setup.ts'
import { validGear, validSideboard } from '../../heist/kits.ts'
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

test('Corp search cannot distinguish private grip and draw order swaps, in either sparring or Headquarters', () => {
  const { h, seed } = plan('hidden-hand', 2, 4)
  for (const g of [finale(prepared(h, seed)!, seed), spar('hidden-hand', 0, 'faction')]) {
    const { v, mem } = window(g, 'corp')
    const run = (view: View) => {
      const x = observeDecision(view, 2, structuredClone(mem)), info = information(x)!
      assert.ok(info)
      const worlds = [0, 1].map(i => sample(x, info, i)!.puzzle)
      const c = counters()
      const key = expert('corp', { ...standard, worlds: 2 }, c)(view, structuredClone(mem))
      assert.equal(c.searched, 1)
      const a = view.actions.find(a => a.key === key)!
      return { worlds, decision: [a.kind, a.server, a.id], vector: features(view) }
    }
    const first = run(v)
    const p = g.runner.hand[0], q = g.runner.deck.find(f => f.id !== p.id)!
    const i = g.runner.deck.indexOf(q)
    p.zone = 'deck'
    q.zone = 'hand'
    g.runner.hand[0] = q
    g.runner.deck[i] = p
    g.runner.deck.reverse()
    g.corp.deck.reverse()
    assert.deepEqual(run(g.project('corp')), first)
    assert.throws(() => expert('runner', standard, counters())(v, {}), /own seat/)
    assert.throws(() => features(g.project('omni')), /projection/)
  }
})

test('Scouted guards stay on their original ice, unknown remotes have no persistent identity across replacements', () => {
  const { h, seed } = plan('vis-check', 2, 4)
  const ready = prepared(h, seed)!, g = finale(ready, seed)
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
  const s = v.servers.find(s => s.id.startsWith('remote') && s.root.some(f => !f.id))!
  assert.ok(s)
  const prev = snapshot(v)
  const observed = structuredClone(v)
  observed.turn++
  const server = observed.servers.find(t => t.id === s.id)!
  const unknown = server.root.find(f => !f.id)!
  const same = location(observed, server, prev)
  unknown.uid = 'new-install'
  const replacement = location(observed, server, prev)
  assert.notDeepEqual(replacement, same)
  const again = snapshot(observed, prev)
  assert.equal(again.known[unknown.uid].since, observed.turn)
  assert.throws(() => behavior(g.project('corp')), /Runner view/)
})

test('A funded raid continues at its intended lane, then stops when a target changes or a run begins', () => {
  const g = spar('planned-raid', 1, 'faction')
  const { v, mem } = window(g, 'runner')
  const target = v.servers.find(s => s.id === 'rd')!
  const intent = { kind: 'raid', lane: 'rd', reserve: 3 } as const
  v.runner.credits = 0
  v.actions = v.actions.filter(a => a.kind === 'credit' || a.kind === 'run')
  const x = observeDecision(v, 2, mem)
  const first = next(x, intent)!
  assert.equal(first.kind, 'credit')
  const t = track(v, intent)
  record(t, x, first)
  const funded = structuredClone(v)
  funded.runner.credits = 12
  funded.runner.clicks--
  const y = observeDecision(funded, 2, mem)
  const stock = y.v.actions.find(a => a.kind === 'credit')!
  const run = follow(y, t, stock)!
  assert.equal(run.kind, 'run')
  assert.equal(run.server, 'rd')
  const disrupted = structuredClone(funded)
  disrupted.servers.find(s => s.id === target.id)!.ice.push({ uid: 'fresh-ice' })
  assert.equal(follow(observeDecision(disrupted, 2, mem), t, stock), undefined)
  record(t, y, run)
  assert.equal(follow(y, t, stock), undefined)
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

test('Map search is blind before the first job and conditions future forecasts on earned reports, including empty guards', () => {
  const { h, seed } = plan('visible-only', 4, 1)
  const a = brief(h), b = brief({ ...h, corp: 'hb', attempt: h.attempt + 4 })
  assert.deepEqual(a, b)
  assert.deepEqual(decideMeta(a, 2), decideMeta(b, 2))
  assert.equal(new Set(scenarios(a, 4).map(w => w.faction)).size, 4)
  const ready = prepared(h, seed)!
  const board = brief({ ...ready, scouts: { hq: null, rd: null }, dossier: profile(seed, ready.corp) })
  const worlds = scenarios(board, 4)
  assert.equal(worlds.length, 4)
  for (const w of worlds) {
    assert.equal(w.faction, h.corp)
    assert.notEqual(w.seed, seed)
    assert.deepEqual(profile(w.seed, w.faction), board.dossier)
    assert.deepEqual(scout(board, w.seed, ['hq', 'rd']), board.scouts)
  }
  for (const o of choices(board)) {
    assert.ok(validGear(o.gear, board))
    assert.ok(validSideboard(o.sideboard, board))
  }
  const result = strategic(h, seed, 0)
  assert.deepEqual(result.ready?.gear, ready.gear)
  assert.deepEqual(result.ready?.sideboard, ready.sideboard)
  assert.deepEqual(result.ready?.sites, ready.sites)
})

test('Missing deck hypotheses use the same action and memory as the shared pilot', () => {
  const g = spar('unknown-identity', 2, 'faction')
  const { v, mem } = window(g, 'runner')
  delete v.decklist
  const m = structuredClone(mem), expected = structuredClone(mem)
  const stats = counters()
  const x = observeDecision(v, 2, structuredClone(mem))
  assert.ok(rank(x))
  const actual = expert('runner', standard, stats)(v, m)
  assert.equal(actual, choose(v, 2, expected))
  assert.deepEqual(m, expected)
  assert.equal(stats.skipped, 1)
})

test('Learned kit overrides use available options only, keep ties and never read a shuffled deal', () => {
  const { h, seed } = plan('kits', 9, 4)
  const ready = prepared(h, seed)!, options = kits(ready)
  const weights = (intercept: number) => kitFeatures(ready).map((_, i) => i ? 0 : intercept)
  const candidate = options[1]
  assert.ok(candidate)
  const model = { version: 1, threshold: .05, weights: { missing: weights(.9), [candidate.label]: weights(.05) } }
  assert.equal(chooseKit(ready, model).label, 'adaptive')
  model.weights[candidate.label] = weights(.08)
  const choice = chooseKit(ready, model)
  assert.equal(choice.label, candidate.label)
  assert.ok(validGear(choice.h.gear, choice.h))
  assert.ok(validSideboard(choice.h.sideboard, choice.h))
  assert.deepEqual(kitFeatures({ ...ready, attempt: ready.attempt + 4 }), kitFeatures(ready))
  assert.throws(() => chooseKit(ready, { ...model, weights: { [candidate.label]: [1] } }), /Incompatible/)
})

test('Security III hypotheses use the upgraded Overwrite deck even without a commander', () => {
  const { h, seed } = plan('overwrite-hypothesis', 3, 3)
  const ready = prepared(h, seed)!
  const g = finale(ready, seed)
  const { v, mem } = window(g, 'runner')
  assert.equal(v.heist!.plan, 'overwrite')
  const x = observeDecision(v, 2, mem)
  const info = information(x, { security: 3 })!
  assert.ok(info.hypotheses.length > 0)
  assert.ok(info.hypotheses.every(p => p.includes('nightmare_archive') && !p.includes('nico_campaign')))
})

test('Runner value, belief and decision trace are invariant to private HQ and deck swaps', () => {
  const { h, seed } = plan('swap-read', 0, 1)
  const ready = prepared(h, seed)!, g = finale(ready, seed)
  const { v, mem } = window(g, 'runner')
  const decide = (view: View) => {
    const counts = counters()
    const select = expert('runner', { ...standard, explain: true, worlds: 2 }, counts,
      { scouts: ready.scouts, dossier: ready.dossier, security: ready.security })
    const key = select(view, structuredClone(mem))
    assert.equal(counts.decisions?.length, 1)
    const d = counts.decisions![0]
    assert.equal(d.choices[d.selected].action, view.actions.find(a => a.key === key)!.label)
    return { outcome: d, view: features(view), observations: behavior(view) }
  }
  const prior = decide(v)
  const p = g.corp.hand[0], q = g.corp.deck.find(f => f.id !== p.id)!
  g.corp.deck[g.corp.deck.indexOf(q)] = p
  g.corp.hand[0] = q
  q.zone = 'hand'
  p.zone = 'deck'
  g.corp.deck.reverse()
  g.runner.deck.reverse()
  const hidden = g.servers.flatMap(s => s.root).find(f => !f.rezzed && !f.faceup)
  if (hidden) hidden.uid = 'renamed-hidden-root'
  assert.deepEqual(decide(g.project('runner')), prior)
})
