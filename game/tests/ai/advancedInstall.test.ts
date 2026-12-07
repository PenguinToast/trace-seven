import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'

function turn(g: ReturnType<typeof fixture>, credits: number, clicks = 3, list: Record<string, number> = { sure_gamble: 3 },
  level: 'easy' | 'medium' | 'hard' | number = 'hard', skirmish = true) {
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  const memory: Memory = {}
  const actions: string[] = []
  play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const v = g.project('corp')
    g['current'] = previous
    const key = choose(v, level, memory, level === 'hard' ? list : undefined, skirmish)
    const i = v.actions.findIndex(a => a.key === key)
    const action = v.actions[i]
    actions.push(action.kind + ' ' + (action.id || action.server || action.mode || ''))
    return i
  })
  return actions
}

test('Kakurenbo scores from Archives on the last click without trashing another agenda', () => {
  const g = fixture()
  const target = add(g, 'elivagar_bifurcation', 'discard')
  target.faceup = true
  const spare = add(g, 'send_a_message')
  add(g, 'kakurenbo')
  const actions = turn(g, 2)
  assert.equal(actions[0], 'play kakurenbo')
  assert.equal(target.zone, 'scored')
  assert.equal(spare.zone, 'hand')
  assert.equal(g.corp.clicks, 0)
})

test('Kakurenbo only seeds HQ agendas when changing the install source earns a bonus', () => {
  for (const bonus of [true, false]) {
    const g = fixture()
    put(g, 'palisade', 'new')
    const target = add(g, bonus ? 'stoke_the_embers' : 'offworld_office')
    const spare = add(g, 'hedge_fund')
    add(g, 'kakurenbo')
    const actions = turn(g, 10)
    assert.equal(actions[0] === 'play kakurenbo', bonus)
    if (bonus) {
      assert.equal(target.counters.advancement, 3)
      assert.equal(spare.zone, 'hand')
      assert.equal(g.corp.credits, 10)
    }
  }
})

test('Kakurenbo recovers a long agenda behind ice and leaves it in Archives without a scoring window', () => {
  for (const funded of [true, false]) {
    const g = fixture()
    const ice = put(g, 'palisade', 'new')
    const target = add(g, 'send_a_message', 'discard')
    add(g, 'kakurenbo')
    const actions = turn(g, funded ? 10 : 2)
    assert.equal(actions[0] === 'play kakurenbo', funded)
    if (funded) {
      assert.equal(target.server, ice.server)
      assert.equal(target.counters.advancement, 2)
    } else assert.equal(target.zone, 'discard')
  }
})

test('Mitosis covers the delayed agenda with the saved click and puts an ambush in a separate server', () => {
  const g = fixture('a_teia_ip_recovery')
  const agenda = add(g, 'send_a_message')
  const ice = add(g, 'palisade')
  const ambush = add(g, 'urtica_cipher')
  add(g, 'mitosis')
  const actions = turn(g, 10)
  assert.equal(actions[0], 'play mitosis')
  assert.equal(agenda.zone, 'installed')
  assert.equal(agenda.server, ice.server)
  assert.equal(ambush.zone, 'installed')
  assert.notEqual(ambush.server, agenda.server)
  assert.equal(agenda.counters.advancement, 2)
  assert.equal(ambush.counters.advancement, 2)
})

test('Mitosis declines a delayed agenda without time or credits for its first ice', () => {
  for (const [credits, clicks] of [[3, 3], [10, 2]]) {
    const g = fixture()
    add(g, 'send_a_message')
    add(g, 'palisade')
    add(g, 'mitosis')
    assert.equal(turn(g, credits, clicks).includes('play mitosis'), false)
  }
})

test('Mitosis checks whether a listed fracter is still available to open the new remote', () => {
  for (const spent of [true, false]) {
    const g = fixture()
    add(g, 'send_a_message')
    add(g, 'palisade')
    add(g, 'mitosis')
    add(g, 'sure_gamble')
    if (spent) add(g, 'cleaver', 'discard').faceup = true
    const actions = turn(g, 10, 3, { cleaver: 1, sure_gamble: 3 })
    assert.equal(actions[0] === 'play mitosis', spent)
  }
})

test('A recovered agenda cannot also pay for its own Moon Pool advancement', () => {
  const g = fixture()
  put(g, 'moon_pool', 'new')
  const target = add(g, 'tomorrows_headline', 'discard')
  add(g, 'kakurenbo')
  assert.ok(!turn(g, 8).includes('play kakurenbo'))
  assert.equal(target.zone, 'discard')
})

test('Mitosis saves the spare ice when an existing remote can already score on the same schedule', () => {
  const g = fixture()
  const existing = put(g, 'palisade', 'new')
  const target = add(g, 'send_a_message')
  const spare = add(g, 'palisade')
  const op = add(g, 'mitosis')
  const actions = turn(g, 12)
  assert.equal(actions[0], 'play send_a_message')
  assert.equal(target.server, existing.server)
  assert.equal(target.counters.advancement, 2)
  assert.equal(spare.zone, 'hand')
  assert.equal(op.zone, 'hand')
})

test('Medium and Adaptive can recover a winning agenda without seeing the opposing list', () => {
  for (const [level, skirmish] of [['medium', true], [1.5, true], [2, true], ['easy', true], ['medium', false]] as const) {
    const g = fixture()
    const target = add(g, 'elivagar_bifurcation', 'discard')
    add(g, 'kakurenbo')
    g.corp.points = 6
    turn(g, 2, 3, undefined, level, skirmish)
    assert.equal(target.zone, skirmish && level !== 'easy' ? 'scored' : 'discard')
  }
})
