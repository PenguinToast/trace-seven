import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { winningDraw } from '../../ai/corp/research.ts'
import { add, type Answer, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function turn(credits: number, tags: number, grip: number, hand: string[], clicks = 3, draw?: string) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  g.runner.tags = tags
  for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
  for (const id of hand) add(g, id)
  if (draw) add(g, draw, 'deck')
  return pilot(g, [...hand, ...(draw ? [draw] : [])])
}

function pilot(g: ReturnType<typeof fixture>, cards: string[], opponent: Record<string, number> = { sure_gamble: 3 }) {
  const memory: Memory = {}
  const actions: string[] = []
  const drive = () => play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const v = decisionView(g, d)
    // The last-run restriction stays public even after the turn that
    // enabled a lethal response has left the rolling history.
    if (cards.includes('measured_response')) {
      delete v.logMessages
      delete v.events
      v.log = []
    }
    v.decklist = { hedge_fund: 8 }
    for (const id of cards) v.decklist[id] = (v.decklist[id] ?? 0) + 1
    const key = choose(v, 'hard', memory, opponent)
    const i = v.actions.findIndex(a => a.key === key)
    const a = v.actions[i]
    if (v.phase === 'action') actions.push(a.id ?? a.kind)
    return i
  })
  try { drive() } catch (error) {
    if (!g.winner) throw error
  }
  return { actions, winner: g.winner }
}

test('Gaslight finds a second hit and HQ keeps both through discard for a later tagged turn', () => {
  const g = fixture()
  g.active = 'corp'
  rez(g, 'gaslight', 'new')
  const hand = ['end_of_the_line', 'send_a_message', 'send_a_message', 'oppo_research', 'bigger_picture']
  for (const id of hand) add(g, id)
  add(g, 'public_trail', 'deck')
  const second = add(g, 'end_of_the_line', 'deck')
  const pick: Answer = d => {
    if (d.side !== 'corp') return next(d)
    const v = decisionView(g, d)
    v.decklist = { end_of_the_line: 2, oppo_research: 3, gaslight: 2, send_a_message: 3, public_trail: 1 }
    const key = choose(v, 'hard', {}, { sure_gamble: 3 })
    return v.actions.findIndex(a => a.key === key)
  }
  play(g.emit('turnStart'), pick)
  assert.equal(second.zone, 'hand')
  play(g.endTurn('corp', g.corp), pick)
  assert.equal(g.corp.hand.filter(f => f.id === 'end_of_the_line').length, 2)
  assert.equal(g.corp.hand.filter(f => f.id === 'send_a_message').length, 2)
  g.corp.clicks = 3
  g.corp.credits = 5
  g.runner.tags = 2
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  assert.equal(pilot(g, [...hand, 'end_of_the_line']).winner, 'corp')
})

test('A tagged Runner with three cards can be finished by taking two credits before the hit', () => {
  const result = turn(1, 2, 3, ['hedge_fund', 'fujii_asset_retrieval', 'end_of_the_line'])
  assert.deepEqual(result.actions, ['credit', 'credit', 'end_of_the_line'])
  assert.equal(result.winner, 'corp')
})

test('Recover a lethal response only in a live window, funding a second hit after prevention', () => {
  for (const line of ['two hits', 'from Archives', 'no success']) {
    const g = fixture()
    const spire = add(g, 'the_basalt_spire')
    g.addToScore(spire, 'corp')
    spire.counters.agenda = 1
    g.runner.extraPoints = 4
    g.check()
    if (line !== 'no success') play(g.makeRun('archives'))
    g.active = 'corp'
    play(g.beginTurn('corp', g.corp))
    g.corp.credits = 9
    g.runner.credits = line === 'two hits' ? 14 : 6
    add(g, 'measured_response', line === 'two hits' ? 'hand' : 'discard')
    for (let n = 0; n < 3; n++) add(g, 'sure_gamble')
    const result = pilot(g, ['measured_response', 'the_basalt_spire'])
    if (line !== 'no success') {
      const start = line === 'two hits' ? ['measured_response', 'credit'] : []
      assert.deepEqual(result.actions, [...start, 'the_basalt_spire', 'measured_response'])
      assert.equal(result.winner, 'corp')
    } else assert.equal(spire.counters.agenda, 1)
  }
})

test('A tag can power a first hit and then be spent, but cannot pay for two hits', () => {
  const result = turn(4, 1, 4, ['mindscaping', 'end_of_the_line'])
  assert.deepEqual(result.actions, ['credit', 'mindscaping', 'end_of_the_line'])
  assert.equal(result.winner, 'corp')
  const other = turn(5, 1, 4, ['end_of_the_line', 'end_of_the_line'])
  assert.notEqual(other.actions[0], 'credit')
})

test('Draw for a live finish only if it can still be funded and played this turn', () => {
  const run = (credits: number, grip: number, draw = 'end_of_the_line') => turn(credits, 1, grip, ['petty_cash'], 2, draw)
  const result = run(3, 3)
  assert.deepEqual(result.actions, ['draw', 'end_of_the_line'])
  assert.equal(result.winner, 'corp')
  assert.notEqual(run(3, 4).actions[0], 'draw')
  assert.notEqual(run(2, 3).actions[0], 'draw')
  assert.notEqual(run(3, 3, 'hedge_fund').actions[0], 'draw')
})

test('Skirmish uses a free draw or two clicks to finish a tagged Runner even with a full HQ', () => {
  for (const tier of ['medium', 'hard'] as const) for (const doctor of [true, false]) {
    const g = fixture()
    g.active = 'corp'
    if (doctor) put(g, 'spin_doctor', 'new')
    g.corp.clicks = doctor ? 1 : 3
    g.corp.credits = 3
    g.runner.tags = 1
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    for (let i = 0; i < 5; i++) add(g, i < 3 ? 'send_a_message' : 'next_big_thing')
    g.corp.deck.length = 0
    for (const id of ['end_of_the_line', 'end_of_the_line', 'oppo_research']) add(g, id, 'deck')
    const memory: Memory = {}
    const actions: string[] = []
    try {
      play(g['actionPhase']('corp', g.corp), d => {
        if (d.side !== 'corp') return next(d)
        const v = decisionView(g, d)
        v.decklist = { send_a_message: 3, next_big_thing: 2, spin_doctor: Number(doctor),
          end_of_the_line: 2, oppo_research: 1 }
        const a = choose(v, tier, memory, tier === 'hard' ? { sure_gamble: 3 } : undefined)
        const i = v.actions.findIndex(t => t.key === a)
        if (v.phase === 'action') actions.push(v.actions[i].kind)
        return i
      })
    } catch (error) {
      if (!g.winner) throw error
    }
    assert.deepEqual(actions, doctor ? ['rez', 'play'] : ['draw', 'draw', 'play'])
    assert.equal(g.winner, 'corp')
  }
})

test('Partial R&D knowledge cannot count a known hit twice or promise an unaffordable combination', () => {
  const g = fixture()
  g.active = 'corp'
  g.runner.tags = 2
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const v = g.project('corp')
  const hit = 'end_of_the_line'
  v.corp.deck = 3
  v.corp.credits = 6
  v.decklist = { [hit]: 2, oppo_research: 1 }
  const draw = (rd: string[], n = 2) => winningDraw({ ...context(v, 'hard', {}, { sure_gamble: 3 }), rd }, n, 2)
  assert.equal(draw([hit]), false)
  assert.equal(draw(['', '', 'oppo_research']), true)
  assert.equal(draw(['', '', hit]), false)
  assert.equal(draw([], 4), false)
  v.corp.credits = 5
  assert.equal(draw([], 3), false)
  v.corp.credits = 6
  v.decklist = { [hit]: 2 }
  assert.equal(draw([], 3), false)
  assert.equal(draw([hit, hit]), true)
})

test('Hard keeps the last tag unless the available damage goes past the grip', () => {
  const hand = ['end_of_the_line', 'mindscaping', 'mindscaping']
  const finish = turn(7, 1, 5, hand)
  assert.deepEqual(finish.actions, ['mindscaping', 'mindscaping', 'end_of_the_line'])
  assert.equal(finish.winner, 'corp')
  assert.ok(!turn(6, 1, 5, hand, 2).actions.includes('end_of_the_line'))
  assert.ok(!turn(3, 1, 4, ['end_of_the_line'], 1).actions.includes('end_of_the_line'))
  assert.equal(turn(3, 2, 4, ['end_of_the_line'], 1).actions[0], 'end_of_the_line')
})

test('Hard funds extra terminal tags only when the play is live and the payment reachable', () => {
  function oppo(credits: number, threat: boolean, payoff = true) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = 2
    g.corp.credits = credits
    g.flags.lastTrash = 1
    if (threat) g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    const hand = ['oppo_research', 'bladderwort', ...(payoff ? ['hypoxia'] : [])]
    for (const id of hand) add(g, id)
    const { actions } = pilot(g, hand)
    return { first: actions[0], tags: g.runner.tags }
  }
  assert.deepEqual(oppo(6, true), { first: 'credit', tags: 4 })
  assert.deepEqual(oppo(6, true, false), { first: 'bladderwort', tags: 2 })
  assert.notEqual(oppo(5, true).first, 'credit')
  assert.notEqual(oppo(6, false).first, 'credit')
})

test('Hard breaks a fast-score tie with the agenda and asset damage it can afford', () => {
  for (const credits of [6, 5]) {
    const g = fixture('au_co_the_gold_standard_in_clones')
    g.active = 'corp'
    g.corp.clicks = 3
    g.corp.credits = credits
    put(g, 'moon_pool', 'new')
    put(g, 'phat_gioan_baotixita', 'new')
    add(g, 'sure_gamble')
    const hit = add(g, 'see_how_they_run')
    add(g, 'longevity_serum')
    add(g, 'fujii_asset_retrieval', 'discard')
    add(g, 'false_lead', 'discard')
    const result = pilot(g, ['moon_pool', 'phat_gioan_baotixita', 'see_how_they_run', 'longevity_serum',
      'fujii_asset_retrieval', 'false_lead'])
    assert.equal(hit.zone === 'scored', credits === 6)
    assert.equal(result.winner === 'corp', credits === 6)
  }
})

test('A surviving hit can lower the scoring requirement and put agenda damage in range', () => {
  function line(credits: number, clicks: number) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = clicks
    g.corp.credits = credits
    g.runner.tags = 1
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const asset = put(g, 'phat_gioan_baotixita', 'new')
    asset.counters.power = 1
    const hand = ['end_of_the_line', 'blood_in_the_water']
    for (const id of hand) add(g, id)
    return pilot(g, [...hand, asset.id])
  }
  const win = line(5, 3)
  assert.deepEqual(win.actions.slice(0, 2), ['end_of_the_line', 'blood_in_the_water'])
  assert.equal(win.winner, 'corp')
  assert.notEqual(line(4, 3).actions[0], 'end_of_the_line')
  assert.notEqual(line(5, 2).actions[0], 'end_of_the_line')
})

test('A charged companion cannot promise a second tag even with a follow-up in HQ', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.credits = 6
  g.runner.tags = 1
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  put(g, 'trickster_taka').counters.credit = 3
  const hand = ['end_of_the_line', 'end_of_the_line']
  for (const id of hand) add(g, id)
  assert.notEqual(pilot(g, hand, { trickster_taka: 3 }).actions[0], 'end_of_the_line')
})

test('A legal terminal follow-up can force more clears and draws than the Runner has clicks', () => {
  function first(live: boolean, credits: number, scarring = 0, discarded = 0, plasticity = false, badge = false) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = 2
    g.corp.credits = credits
    g.runner.tags = 1
    if (live) g.flags.lastTrash = 1
    if (plasticity) put(g, 'verbal_plasticity')
    if (badge) put(g, 'solidarity_badge').counters.power = 1
    for (let i = 0; i < discarded; i++) add(g, 'steelskin_scarring', 'discard').faceup = true
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const hand = ['end_of_the_line', 'end_of_the_line', 'oppo_research']
    for (const id of hand) add(g, id)
    return pilot(g, hand, { steelskin_scarring: scarring, verbal_plasticity: 2 }).actions
  }
  assert.notEqual(first(true, 6, 3)[0], 'end_of_the_line')
  assert.equal(first(true, 6, 3, 3)[0], 'end_of_the_line')
  assert.notEqual(first(true, 6, 1, 0, true)[0], 'end_of_the_line')
  assert.notEqual(first(true, 6, 0, 0, false, true)[0], 'end_of_the_line')
  assert.deepEqual(first(true, 6).slice(0, 2), ['end_of_the_line', 'oppo_research'])
  assert.notEqual(first(false, 6)[0], 'end_of_the_line')
  assert.notEqual(first(true, 5)[0], 'end_of_the_line')
})
