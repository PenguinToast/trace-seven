import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { planBreak } from '../../ai/encounters.ts'
import { rank } from '../../ai/policy.ts'
import { installValue } from '../../ai/runner/cards.ts'
import { run } from '../../ai/runner/runs.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Rank conditional Runner draw and income separately from a Corp draw trigger', () => {
  const x = context(fixture().project('runner'), 'hard', {})
  const value = (id: string) => installValue(x, id)
  // All three cost one. Chop Bot can draw. Zer0 can draw and gain credits.
  assert.ok(value('chop_bot_3000') > value('unregistered_s_w_35'))
  assert.ok(value('zer0') > value('chop_bot_3000'))
  // Both viruses can pay credits. The draw that charges Gorman Drip
  // belongs to the Corp and must not raise its value as a draw engine.
  assert.equal(value('gorman_drip_v1'), value('ixodidae'))
  assert.ok(value('gorman_drip_v1') > value('unregistered_s_w_35'))
})

test('Protect a tagged Data Leak Reversal, but take exhaustion over setting up more cover', () => {
  const g = fixture()
  g.flags['success:hq'] = 1
  put(g, 'data_leak_reversal')
  put(g, 'paparazzi')
  add(g, 'wireless_net_pavilion')
  const pick = () => {
    g['current'] = { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] }
    const v = g.project('runner')
    v.decklist = { data_leak_reversal: 3, paparazzi: 3, wireless_net_pavilion: 3 }
    return rank(context(v, 'hard', {}, { hedge_fund: 8 }))!.action
  }
  assert.equal(pick().id, 'wireless_net_pavilion')
  g.corp.deck.splice(g.runner.clicks)
  assert.equal(pick().id, 'data_leak_reversal')
})

test('Noise recovers two viruses including a spent Cache even with another installed', () => {
  const g = fixture(undefined, 'noise_hacker_extraordinaire')
  put(g, 'aesops_pawnshop')
  put(g, 'cache')
  const cache = add(g, 'cache', 'discard'), imp = add(g, 'imp', 'discard')
  add(g, 'sure_gamble', 'discard')
  play(g.play(add(g, 'deja_vu')), d => {
    const v = decisionView(g, d)
    v.decklist = { aesops_pawnshop: 3, cache: 3, imp: 3, deja_vu: 3 }
    return v.actions.indexOf(decide(v, 'hard', {}, {}).action)
  })
  assert.ok(g.runner.hand.includes(cache) && g.runner.hand.includes(imp))
})

test('Both seats see Kit’s first encounter as a code gate. A second run needs a fracter', () => {
  const g = fixture(undefined, 'rielle_kit_peddler_transhuman')
  rez(g, 'wall_of_static', 'rd')
  put(g, 'lockpick')
  put(g, 'refractor')
  const m: Memory = {}
  function attack() {
    const x = context(g.project('runner'), 'hard', m, { wall_of_static: 1 })
    return run(x, x.server('rd')!)
  }
  const c = context(g.project('corp'), 'hard', {}, { refractor: 2 })
  assert.equal(serverDefense(c, c.server('rd')!, 0).stop, false)
  assert.notEqual(attack(), skip)
  play(g.makeRun('rd'), hardPilot(g, 'runner', {}, m))
  assert.ok(m.usedTools?.includes(g.project('runner').runner.identity.uid))
  put(g, 'lockpick')
  assert.equal(attack(), skip)
})

test('A full grip and Faust cannot insure a blind run against Komainu plus House of Knives', () => {
  const g = fixture('jinteki_personal_evolution')
  const knives = add(g, 'house_of_knives')
  g.move(knives, 'scored', 'corp')
  knives.counters.agenda = 1
  const wall = put(g, 'komainu', 'rd')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  put(g, 'faust')
  function value() {
    const x = context(g.project('runner'), 'hard', {}, { komainu: 2, house_of_knives: 1, hedge_fund: 8 })
    return run(x, x.server('rd')!).score
  }
  assert.ok(value() < 0)
  play(g.rez(wall, Infinity))
  assert.ok(value() < 0)
})

test('A Lockpick cannot supply Dagger’s stealth pump, but a Silencer can', () => {
  const g = fixture()
  put(g, 'dagger')
  put(g, 'lockpick')
  rez(g, 'guard', 'rd')
  function stops() {
    const c = context(g.project('corp'), 'hard', {}, { dagger: 1 })
    return serverDefense(c, c.server('rd')!, 0).stop
  }
  assert.equal(stops(), true)
  put(g, 'silencer')
  assert.equal(stops(), false)
})

for (const heap of [false, true]) test(`Scavenge keeps Test Run's program from the ${heap ? 'heap' : 'stack'} through turn end`, () => {
  const g = fixture(undefined, heap ? 'exile_streethawk' : 'chaos_theory_wunderkind')
  g.runner.credits = 3
  const t = add(g, 'test_run'), s = add(g, 'scavenge')
  const opus = add(g, 'magnum_opus', heap ? 'discard' : 'deck')
  // Exile can draw from the heap install even when another copy is in the stack.
  if (heap) add(g, 'magnum_opus', 'deck')
  add(g, 'datasucker', 'deck')
  put(g, 'corroder')
  const counts = { sure_gamble: 8, test_run: 1, scavenge: 1, magnum_opus: heap ? 2 : 1, corroder: 1, datasucker: 1 }
  const memory: Memory = {}
  function take(event: typeof t) {
    g['current'] = { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] }
    const v = g.project('runner')
    v.decklist = counts
    assert.equal(decide(v, 'hard', memory, {}).action.id, event.id)
    play(g.play(event), d => {
      const view = decisionView(g, d)
      view.decklist = counts
      return view.actions.indexOf(decide(view, 'hard', memory, {}).action)
    })
  }
  take(t)
  assert.ok(g.rig.includes(opus))
  assert.ok(memory.testProgram)
  take(s)
  assert.equal(memory.testProgram, undefined)
  play(g.emit('turnEnd'))
  assert.ok(g.rig.includes(opus) && g.rig.some(t => t.id === 'corroder'))
})

test('Until Scavenge is drawn, Test Run waits for clicks to use a temporary Opus', () => {
  const g = fixture(undefined, 'chaos_theory_wunderkind')
  add(g, 'test_run')
  add(g, 'magnum_opus', 'deck')
  add(g, 'scavenge', 'deck')
  g.runner.credits = 3
  function opening(clicks: number) {
    g.runner.clicks = clicks
    g['current'] = { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] }
    const v = g.project('runner')
    v.decklist = { sure_gamble: 8, magnum_opus: 1, test_run: 1, scavenge: 1 }
    return decide(v, 'hard', {}).action
  }
  assert.notEqual(opening(1).id, 'test_run')
  assert.equal(opening(4).id, 'test_run')
})

test('Nasir pays down Workshop after a fresh rez and saves his cash on the repeat encounter', () => {
  const g = fixture(undefined, 'nasir_meidan_cyber_explorer')
  const shop = put(g, 'personal_workshop')
  const tool = add(g, 'the_toolbox')
  g.host(shop, tool, true)
  tool.counters.power = 9
  const wall = put(g, 'ice_wall', 'hq')
  const pilot = hardPilot(g, 'runner', { ice_wall: 1 })
  for (const fresh of [true, false]) {
    g.runner.credits = 4
    play(g.makeRun('hq'), d => {
      const rez = d.options.findIndex(t => t.kind === 'rez' && t.card === wall.uid)
      return rez >= 0 ? rez : pilot(d)
    })
    assert.equal(tool.counters.power, 5)
    assert.equal(g.runner.credits, fresh ? 1 : 4)
  }
})

test('One Overmind counter and e3 can pay for two subroutines, then Scavenge recharges the breaker', () => {
  const g = fixture(undefined, 'chaos_theory_wunderkind')
  const mind = put(g, 'overmind')
  mind.counters.power = 1
  put(g, 'e3_feedback_implants')
  rez(g, 'wall_of_thorns', 'hq')
  g.runner.credits = 6
  const recycle = add(g, 'scavenge')
  const memory: Memory = {}
  const counts = { overmind: 1, sure_gamble: 8, e3_feedback_implants: 1, scavenge: 1 }
  const x = context({ ...g.project('runner'), decklist: counts }, 'hard', memory, {})
  const site = x.server('hq')!
  const quote = planBreak(x, site.ice[0], site)
  assert.equal(quote.cost, 6)
  assert.equal(quote.used[mind.uid], 1)
  const pick: ReturnType<typeof hardPilot> = d => {
    const v = decisionView(g, d)
    v.decklist = counts
    return v.actions.indexOf(decide(v, 'hard', memory, {}).action)
  }
  play(g.makeRun('hq'), pick)
  assert.equal(g.flags.fullyBroken, 1)
  assert.equal(mind.counters.power ?? 0, 0)
  g['current'] = { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] }
  const v = { ...g.project('runner'), decklist: counts }
  assert.equal(decide(v, 'hard', memory, {}).action.id, 'scavenge')
  play(g.play(recycle), pick)
  assert.equal(mind.counters.power, 4)
})

test('A tutor can find repeatable program income without a Scavenge package', () => {
  const g = fixture()
  put(g, 'self_modifying_code')
  const opus = add(g, 'magnum_opus', 'deck')
  add(g, 'corroder', 'deck')
  g.runner.credits = 7
  g.runner.clicks = 1
  play(g['actionPhase']('runner', g.runner), d => {
    const v = decisionView(g, d)
    v.decklist = { self_modifying_code: 1, magnum_opus: 1, corroder: 1, sure_gamble: 8 }
    return v.actions.indexOf(decide(v, 'hard', {}, {}).action)
  })
  assert.ok(g.rig.includes(opus))
  assert.equal(g.runner.credits, 2)
})

test('A second install saves a click only if the rig can keep the working programs', () => {
  for (const room of [false, true]) {
    const g = fixture(undefined, 'hayley_kaplan_universal_scholar')
    put(g, 'corroder')
    if (room) put(g, 'akamatsu_mem_chip')
    g.flags = {}
    g.serial += 2
    const extra = add(g, 'reboot_hyperdriver')
    const cache = add(g, 'cache')
    play(g.install(cache), d => {
      const v = decisionView(g, d)
      return v.actions.indexOf(decide(v, 'hard', {}, { ice_wall: 3 }).action)
    })
    assert.ok(g.rig.includes(cache) && g.rig.some(t => t.id === 'corroder'))
    assert.equal(g.rig.includes(extra), room)
  }
})
