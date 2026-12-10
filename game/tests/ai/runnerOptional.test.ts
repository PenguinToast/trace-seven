import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import type { Decision } from '../../engine/api.ts'
import { msg } from '../../engine/messages.ts'
import { registry } from '../../registry.ts'
import { add, fire, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function pilot(g: ReturnType<typeof fixture>, corp: Record<string, number>, runner?: Record<string, number>) {
  return (d: Decision) => {
    if (d.side !== 'runner') return next(d)
    const view = decisionView(g, d)
    if (runner) view.decklist = runner
    const selected = decide(view, 'hard', {}, corp)
    assert.ok(!selected.genericYes, d.prompt)
    return view.actions.indexOf(selected.action)
  }
}

test('An access lock stops a reinstalled encounter trap from looping through the same breach', () => {
  const g = fixture()
  const ice = rez(g, 'ansel_1_0', 'new')
  const r = run(g, ice)
  r.flags['breaching:' + ice.server] = g.flags['breach:' + ice.server] = 1
  fire(g, ice, 2)
  const trap = add(g, 'ganked', 'discard')
  play(g.install(trap, ice.server, Infinity), pilot(g, { ansel_1_0: 1, ganked: 1 }))
  assert.equal(r.flags['excluded:' + trap.uid], 1)
})

test('Rotary weighs both lists, the full clear and the actual breach size', () => {
  function extra(clicks: number, kill: boolean, taggedPlan: boolean, hq = 2, bonus = 0) {
    const g = fixture()
    put(g, 'rotary')
    for (let i = 0; i < hq; i++) add(g, 'hedge_fund')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    g.runner.clicks = clicks
    g.runner.credits = 2
    const r = run(g, undefined, 'archives')
    r.flags['breaching:hq'] = 1
    r.extra = bonus
    play(g.emit('breach'), pilot(g, kill ? { end_of_the_line: 2 } : { hedge_fund: 3 },
      taggedPlan ? { manuel_lattes_de_moura: 3 } : { sure_gamble: 3 }))
    assert.equal(g.runner.tags, r.extra - bonus)
    return r.extra - bonus
  }
  assert.equal(extra(0, true, true), 0)
  assert.equal(extra(0, false, false), 0)
  assert.equal(extra(0, false, true), 1)
  assert.equal(extra(1, true, false), 1)
  assert.equal(extra(1, false, true, 1), 0)
  assert.equal(extra(1, false, true, 2, 1), 0)
})

test('A grip payment that enables a flatline is different from one that leaves a surviving grip', () => {
  function pay(size: number) {
    const g = fixture()
    const card = put(g, 'mystic_maemi')
    card.counters.credit = 3
    for (let i = 0; i < size; i++) add(g, 'sure_gamble')
    g.runner.tags = 1
    play(g.emit('turnEnd'), pilot(g, { end_of_the_line: 2 }))
    return [card.zone, g.runner.hand.length]
  }
  assert.deepEqual(pay(4), ['discard', 4])
  assert.deepEqual(pay(5), ['installed', 4])
})

test('Save a charged bypass against cheap ice, spend it when a break is unaffordable', () => {
  function counters(credits: number) {
    const g = fixture()
    const breaker = put(g, 'curupira')
    breaker.counters.power = 3
    const ice = rez(g, 'ping')
    run(g, ice)
    g.runner.credits = credits
    play(registry[breaker.id].on!.encounter!(g, breaker, ice), pilot(g, { ping: 3 }))
    return breaker.counters.power
  }
  assert.equal(counters(4), 3)
  assert.equal(counters(0), 0)
})

test('Use a marked break on Biawak to keep Revolver available for the next scoring attempt', () => {
  const g = fixture()
  rez(g, 'biawak')
  const marked = put(g, 'boomerang')
  const killer = put(g, 'revolver')
  killer.counters.power = 2
  const first = add(g, 'send_a_message')
  const choose = pilot(g, { biawak: 1, send_a_message: 2, ballista: 1 })
  play(g.makeRun('hq'), choose)
  assert.ok(g.runner.scored.includes(first))
  assert.notEqual(marked.zone, 'installed')
  assert.equal(killer.zone, 'installed')
  assert.equal(killer.counters.power, 1)

  const second = put(g, 'send_a_message', 'new')
  rez(g, 'ballista', second.server!)
  assert.throws(() => play(g.makeRun(second.server!), choose), () => g.winner === 'runner')
  assert.ok(g.runner.scored.includes(second))
})

test('Prefer the reusable breaker when an automatic break costs the same credits plus counters', () => {
  const g = fixture()
  rez(g, 'f2p')
  const killer = put(g, 'revolver')
  put(g, 'carmen')
  const first = add(g, 'send_a_message')
  play(g.makeRun('hq'), pilot(g, { f2p: 1, send_a_message: 1 }))
  assert.ok(g.runner.scored.includes(first))
  assert.equal(killer.counters.power, 6)
})

test('Save the steal fee when Syailendra can only advance ice, but protect against a hidden agenda', () => {
  function attack(remote: boolean) {
    const g = fixture()
    g.runner.extraPoints = g.goal - 2
    g.check()
    const ice = rez(g, 'syailendra')
    put(g, 'shibboleth')
    put(g, 'boomerang')
    if (remote) put(g, 'send_a_message', 'new')
    else add(g, 'bellona')
    g.runner.credits = 5
    const choose = pilot(g, { syailendra: 1, bellona: 1, send_a_message: 1 })
    if (remote) play(g.makeRun('hq'), choose)
    else assert.throws(() => play(g.makeRun('hq'), choose), () => g.winner === 'runner')
    return ice.counters.advancement ?? 0
  }
  assert.equal(attack(false), 1)
  assert.equal(attack(true), 0)
})

test('Plan a winning run and save Malandragem for the inner ice that has no matching breaker', () => {
  const g = fixture()
  g.runner.extraPoints = g.goal - 3
  g.check()
  const prize = put(g, 'send_a_message', 'new')
  prize.faceup = true
  const site = prize.server!
  rez(g, 'flyswatter', site)
  rez(g, 'ping', site)
  const tool = put(g, 'malandragem')
  const choose = pilot(g, { send_a_message: 1, flyswatter: 1, ping: 1, hedge_fund: 8 })
  const pick = () => {
    const options = [...g['basics']('runner')]
    return options[choose({ phase: 'action', side: 'runner', options })]
  }
  // Two counters do not allow two bypasses this turn at threat 3.
  assert.notEqual(pick().server, site)
  put(g, 'curupira')
  const attack = pick()
  assert.equal(attack.server, site)
  assert.throws(() => play(attack.exec!(), choose), () => g.winner === 'runner')
  assert.equal(tool.counters.power, 1)
})

test('A bypass cannot secure a last-click steal until LEO spends its stop', () => {
  const g = fixture('leo_construction_labor_solutions')
  g.runner.extraPoints = g.goal - 2
  g.check()
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  const site = prize.server!
  rez(g, 'bran_1_0', site)
  const tool = put(g, 'malandragem')
  g.runner.clicks = 1
  const choose = pilot(g, { offworld_office: 1, bran_1_0: 1, hedge_fund: 8 })
  const pick = () => {
    const options = [...g['basics']('runner')]
    return options[choose({ phase: 'action', side: 'runner', options })]
  }
  assert.notEqual(pick().server, site)
  g.corp.identity.marks.used = g.serial
  const attack = pick()
  assert.equal(attack.server, site)
  assert.throws(() => play(attack.exec!(), choose), () => g.winner === 'runner')
  assert.notEqual(tool.zone, 'installed')
})

test('A run toll or reveal can focus the same card without offering its upkeep', () => {
  const g = fixture()
  const t = put(g, 'trickster_taka')
  g['current'] = g.yes('runner', msg('Reveal for 2 credits?'), t).open()
  const selected = decide(g.project('runner'), 'hard', {}, { end_of_the_line: 1 })
  assert.ok(selected.genericYes)
  assert.equal(selected.action.answer, true)
})

test('Paying to avoid a tag and taking a tag for a benefit have opposite answers', () => {
  const g = fixture()
  const corp = { end_of_the_line: 2, sync_rerouting: 1, increased_drop_rates: 1 }
  add(g, 'increased_drop_rates', 'discard')
  g.active = 'corp'
  play(g.play(add(g, 'sync_rerouting')))
  g.active = 'runner'
  g.corp.badPub = 1
  g.runner.clicks = 0
  g.runner.credits = 4
  play(g.breach('archives'), pilot(g, corp))
  assert.equal(g.corp.badPub, 0)
  run(g)
  play(g.emit('runStart'), pilot(g, corp))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.tags, 0)
})

test('Carpe Diem keeps its income even when the marked server is a bad run', () => {
  const g = fixture()
  g.flags['mark:hq'] = 1
  rez(g, 'palisade', 'hq')
  g.runner.credits = 1
  const event = add(g, 'carpe_diem')
  play(registry[event.id].play!(g, event), pilot(g, { palisade: 3 }))
  assert.equal(g.runner.credits, 5)
  assert.ok(!g.run)
})
