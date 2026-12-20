import test from 'node:test'
import { eventCursor } from '../../engine/eventWindow.ts'
import assert from 'node:assert/strict'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { responseRisk, tagDamage } from '../../ai/runner/targets.ts'
import { add, fixture, play, put, rez, type Answer } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function finishActions(g: ReturnType<typeof fixture>, choose: Answer) {
  while (g.runner.clicks) {
    const options = g['clickActions']('runner')
    play(options[choose({ side: 'runner', phase: 'action', options })].exec!(), choose)
  }
}

test('After Cloud Eater trashes the breaker, jack out before a visible lethal Empiricist', () => {
  const g = fixture()
  rez(g, 'empiricist', 'archives')
  rez(g, 'cloud_eater', 'archives')
  const breaker = put(g, 'sang_kancil')
  g.runner.credits = 3
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  play(g.makeRun('archives'), hardPilot(g, 'runner', { cloud_eater: 1, empiricist: 1 }))
  assert.equal(breaker.zone, 'discard')
  assert.equal(g.runner.hand.length, 2)
  assert.ok(!g.winner && !g.project('runner').successfulRun)
})

test('A visible Ganked! can force a second hit from ice that has already fired', () => {
  const g = fixture()
  const site = rez(g, 'empiricist', 'new').server!
  rez(g, 'ganked', site)
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  play(g.makeRun(site), hardPilot(g, 'runner', { empiricist: 1, ganked: 1 }))
  assert.equal(g.runner.hand.length, 2)
  assert.ok(!g.winner && !g.project('runner').successfulRun)
})

test('After the last ice empties the grip, weigh a possible Byte against a winning HQ steal', () => {
  for (const copies of [0, 1]) {
    const g = fixture()
    rez(g, 'empiricist', 'hq')
    add(g, 'hedge_fund')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    play(g.makeRun('hq'), hardPilot(g, 'runner', { byte: copies, empiricist: 1, hedge_fund: 3 }))
    assert.equal(g.runner.hand.length, 0)
    assert.equal(!!g.project('runner').successfulRun, !copies)
  }
  const g = fixture()
  rez(g, 'empiricist', 'hq')
  add(g, 'send_a_message')
  // Empiricist draws and puts one HQ card back before access.
  g.corp.deck.length = 0
  add(g, 'byte', 'deck')
  add(g, 'send_a_message', 'deck')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.runner.clicks = 0 // No time to reach the same odds safely on R&D.
  g.runner.extraPoints = g.goal - 3
  g.check()
  const pilot = hardPilot(g, 'runner', { byte: 1, empiricist: 1, send_a_message: 2 })
  assert.throws(() => play(g.makeRun('hq'), pilot), () => g.winner === 'runner')
  assert.equal(g.runner.hand.length, 0)
})

test('With time to refill, leave lethal HQ and survive either card the Corp puts on R&D', () => {
  for (const top of ['byte', 'send_a_message']) {
    const g = fixture()
    rez(g, 'empiricist', 'hq')
    g.corp.deck.length = 0
    add(g, 'byte')
    for (let i = 0; i < 2; i++) add(g, 'send_a_message', 'deck')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    g.runner.extraPoints = g.goal - 3
    g.check()
    const pilot = hardPilot(g, 'runner', { byte: 1, empiricist: 1, send_a_message: 2 })
    const choose: Answer = d => {
      if (d.side === 'corp' && d.options[0].pickPurpose === 'returnToDeck')
        return d.options.findIndex(t => t.id === top)
      return pilot(d)
    }
    play(g.makeRun('hq'), choose)
    assert.equal(g.runner.scored.length, 0)
    if (top === 'send_a_message') assert.throws(() => finishActions(g, choose), () => g.winner === 'runner')
    else {
      finishActions(g, choose)
      assert.ok(!g.winner)
      assert.ok(g.project('runner').centralRuns?.includes('rd'))
      assert.equal(g.runner.hand.length, 0)
    }
  }
})

test('After taking ice damage, avoid turning on Measured Response unless the steal wins', () => {
  for (const ice of ['empiricist', 'semak_samun']) for (const wins of [false, true]) {
    const g = fixture()
    const site = rez(g, ice, 'new').server!
    put(g, 'sericulture_expansion', site)
    g.runner.extraPoints = wins ? g.goal - 2 : 2
    g.check()
    g.runner.credits = 0
    g.runner.clicks = 0
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const attempt = () => play(g.makeRun(site), hardPilot(g, 'runner', { sericulture_expansion: 2, measured_response: 1 }))
    if (wins) assert.throws(attempt, () => g.winner === 'runner')
    else {
      attempt()
      assert.equal(g.runner.hand.length, ice === 'semak_samun' ? 5 : 2)
    }
    assert.equal(g.runner.scored.length, wins ? 1 : 0)
  }
})

test('A possible response can wait when Eru reaches past a known miss to a winning steal', () => {
  for (const wide of [false, true]) {
    const g = fixture()
    const eru = put(g, 'eru_ayase_pessoa')
    const site = wide ? 'archives' : 'rd'
    rez(g, 'semak_samun', site)
    const prize = add(g, 'sericulture_expansion', 'deck')
    add(g, 'measured_response')
    g.corp.deck.splice(g.corp.deck.indexOf(prize), 1)
    g.corp.deck.splice(1, 0, prize)
    g.runner.extraPoints = g.goal - 2
    g.check()
    g.runner.credits = g.runner.clicks = 0
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const pick = hardPilot(g, 'runner', { sericulture_expansion: 1, measured_response: 1 }, {
      revealed: { side: 'runner', top: ['hedge_fund'], size: g.corp.deck.length, handSize: 1,
        cursor: eventCursor(g.project('runner')) },
    })
    const attempt = () => play(g.makeRun(site, wide ? eru : undefined), pick)
    if (wide) assert.throws(attempt, () => g.winner === 'runner')
    else {
      attempt()
      assert.equal(g.runner.hand.length, 5)
    }
  }
})

test('Take the last-ice toll for a blind winning HQ steal only when its fee is affordable', () => {
  for (const credits of [4, 5]) {
    const g = fixture()
    rez(g, 'semak_samun', 'hq')
    add(g, 'bellona')
    g.runner.extraPoints = g.goal - 2
    g.check()
    g.runner.credits = credits
    g.runner.clicks = 0
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const attempt = () => play(g.makeRun('hq'), hardPilot(g, 'runner', { bellona: 1, measured_response: 1 }))
    if (credits === 5) assert.throws(attempt, () => g.winner === 'runner')
    else {
      attempt()
      assert.equal(g.runner.hand.length, 5)
    }
  }
})

test('Do not spend the last two cards on a steal before accessing Angelique', () => {
  for (const clicks of [0, 4]) {
    const g = fixture()
    g.runner.clicks = clicks
    const site = put(g, 'send_a_message', 'new').server!
    rez(g, 'angelique_garza_correa', site)
    rez(g, 'daniela_jorge_inacio', site)
    for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
    const pilot = hardPilot(g, 'runner', { send_a_message: 1, angelique_garza_correa: 1, daniela_jorge_inacio: 1 })
    play(g.makeRun(site), pilot)
    assert.equal(g.runner.scored.length, 0)
    if (clicks) {
      // Jack out, refill the grip and come back to survive both payments.
      assert.equal(g.runner.hand.length, 2)
      finishActions(g, pilot)
      assert.equal(g.runner.scored.length, 1)
    } else assert.equal(g.runner.hand.length, 0)
    assert.ok(!g.winner)
  }
})

test('Keep the Mutual Favor breaker in grip when paying for it would lose both defenses', () => {
  for (const credits of [10, 11]) {
    const g = fixture()
    g.runner.extraPoints = 4
    g.check()
    play(g.makeRun('archives'))
    const breaker = add(g, 'sang_kancil', 'deck')
    add(g, 'mutual_favor')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    g.runner.credits = credits
    g.runner.clicks = 1
    const event = g['basics']('runner').find(a => a.id === 'mutual_favor')!
    play(event.exec!(), hardPilot(g, 'runner', { measured_response: 1 }))
    assert.equal(breaker.zone, credits === 10 ? 'hand' : 'installed')
  }
})

test('Visible income and a charged Spire can fund two responses even after draining the Corp', () => {
  const g = fixture()
  const spire = add(g, 'the_basalt_spire')
  g.addToScore(spire, 'corp')
  spire.counters.agenda = 1
  rez(g, 'anthill_excavation_contract', 'new')
  g.corp.credits = 5
  g.runner.extraPoints = 4
  g.check()
  play(g.makeRun('archives'))
  g.runner.credits = 12
  g.runner.tags = 1
  g.runner.clicks = 2
  for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['basics']('runner')] })
  const list = { measured_response: 1 }
  assert.ok(responseRisk(context(v, 'hard', {}, list), 2, 12))
  assert.equal(decide(v, 'hard', {}, list).action.kind, 'draw')
})

test('One tag can pay for both Mindscaping and End of the Line', () => {
  const g = fixture()
  add(g, 'hedge_fund')
  const list = { mindscaping: 1, end_of_the_line: 1 }
  const risk = (lastChance = true) => tagDamage(context(g.project('runner'), 'hard', {}, list), 1, lastChance)
  g.corp.credits = 3
  assert.equal(risk(), 4)
  g.corp.credits = 4
  assert.equal(risk(false), 4)
  assert.equal(risk(), 5)
  add(g, 'mindscaping', 'discard').faceup = true
  assert.equal(risk(), 4)
})

test('On the last Corp click, take a survivable response only if prevention strands the next winning attack', () => {
  for (const [cash, grip, pay] of [[8, 4, false], [10, 4, true], [8, 3, true]] as const) {
    const g = fixture()
    g.runner.extraPoints = g.goal - 2
    g.check()
    add(g, 'bellona', 'discard').faceup = true
    g.runner.credits = cash
    for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
    g.active = 'corp'
    g.flags.lastSuccess = 1
    g.corp.clicks = 1
    const pilot = hardPilot(g, 'runner', { bellona: 1, measured_response: 1 })
    add(g, 'measured_response')
    play(g['basics']('corp').find(a => a.id === 'measured_response')!.exec!(), pilot)
    assert.equal(g.runner.credits, pay ? cash - 8 : cash)
    if (!pay) {
      g.active = 'runner'
      g.runner.clicks = 4
      assert.throws(() => play(g.makeRun('archives'), pilot), () => g.winner === 'runner')
    }
  }
})
