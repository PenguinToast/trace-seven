import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { installIce } from '../../ai/corp/icePlacement.ts'
import { closingValue } from '../../ai/runner/closing.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

function contest(ice = 'palisade') {
  const g = fixture()
  g.active = 'corp'
  g.turn = 5
  g.corp.clicks = 1
  g.corp.credits = 14
  g.runner.credits = 3
  const site = rez(g, ice, 'new').server!
  put(g, 'marjanah')
  for (let i = 0; i < 3; i++) add(g, 'end_of_the_line')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const list = { marjanah: 1, telework_contract: 3, sure_gamble: 9 }
  function install(events = 0) {
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    const v = g.project('corp')
    const { action } = decide(v, 'hard', {}, { ...list, overclock: events })
    return action.server === site
  }
  return { g, site, install }
}

test('A last-click agenda can cost the Runner a setup turn, unless the run is subsidized or wins', () => {
  const { g, install } = contest()
  add(g, 'above_the_law')
  assert.ok(install())
  assert.ok(!install(3))
  g.corp.badPub = 1
  assert.ok(!install())
  g.corp.badPub = 0
  g.runner.extraPoints = g.goal - 2
  g.check()
  assert.ok(!install())
  const bioroid = contest('bran_1_0')
  add(bioroid.g, 'above_the_law')
  assert.ok(!bioroid.install())
})

test('Two expensive contests can exhaust a rich Runner, but only if the follow-up is funded', () => {
  const { g, site, install } = contest()
  rez(g, 'palisade', site)
  g.corp.clicks = 3
  g.runner.credits = 16
  add(g, 'send_a_message')
  assert.ok(!install())
  add(g, 'send_a_message')
  // At six points the Runner can win in one turn by taking one
  // from the remote and the other from HQ. At seven, force the contest.
  assert.ok(!install())
  g.goal = 7
  g.check()
  assert.ok(install())
  assert.ok(!install(3))
  g.corp.credits = 6
  assert.ok(!install())
})

test('Choose the remote agenda that leaves fewer winning targets for a follow-up HQ run', () => {
  const { g, site } = contest()
  rez(g, 'palisade', site)
  g.corp.clicks = 3
  g.runner.credits = 10
  g.runner.extraPoints = g.goal - 3
  g.check()
  add(g, 'kingmaking')
  const dreams = [add(g, 'let_them_dream'), add(g, 'let_them_dream')]
  // Both score two. Stealing Kingmaking makes either Dream a winner.
  // Stealing a Dream leaves just Kingmaking as a winning single access.
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const { action } = decide(g.project('corp'), 'hard', {}, { marjanah: 1 })
  assert.equal(action.server, site)
  assert.ok(dreams.some(f => f.uid === action.card))
})

function race(ice: string[]) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 12
  g.runner.credits = 12
  g.runner.extraPoints = g.goal - 2
  g.check()
  const site = rez(g, ice[0], 'new').server!
  for (const id of ice.slice(1)) rez(g, id, site)
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const agenda = add(g, 'offworld_office')
  function offer(list: Record<string, number>) {
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    return decide(g.project('corp'), 'hard', {}, list).action.card === agenda.uid
  }
  return { g, site, offer }
}

test('A listed breaker can open repeated layers to a winning steal, but one marked tool cannot', () => {
  const { g, site, offer } = race(['palisade'])
  assert.ok(offer({ buzzsaw: 3 }))
  assert.ok(!offer({ boomerang: 3 }))
  rez(g, 'palisade', site)
  assert.ok(offer({ boomerang: 3 }))
  assert.ok(!offer({ gauss: 2 }))
  for (let i = 0; i < 2; i++) add(g, 'gauss', 'discard').faceup = true
  assert.ok(offer({ gauss: 2 }))
})

test('A hosted bypass and one new trojan can open different layers of a scoring remote', () => {
  const { g, site, offer } = race(['ballista'])
  put(g, 'physarum_entangler')
  rez(g, 'palisade', site)
  put(g, 'umbrella')
  // Another Entangler cannot bypass the barrier. Chromatophores
  // turns it into a code gate and enables Umbrella at the same time.
  assert.ok(offer({ physarum_entangler: 3 }))
  assert.ok(!offer({ chromatophores: 2 }))
})

test('Income that arrives after the run cannot pay for a winning breach', () => {
  const { g, offer } = race(['n_pot'])
  g.runner.credits = 4
  assert.ok(offer({ bravado: 2 }))
  assert.ok(!offer({ overclock: 2 }))
  assert.ok(!offer({ sure_gamble: 2 }))
  g.runner.credits = 2
  assert.ok(offer({ sure_gamble: 2 }))
})

test('Survivable damage and program loss on the last ice do not prevent an immediate win', () => {
  const { g, offer } = race(['bumi_1_0', 'n_pot'])
  g.runner.credits = 6
  assert.ok(!offer({ carmen: 3 }))
  g.runner.credits = 5
  assert.ok(offer({ carmen: 3 }))
})

test('Among equal scores, remove the agenda that can win from HQ', () => {
  const { g, offer } = race(['palisade'])
  add(g, 'let_them_dream')
  // Both score two, but Let Them Dream is worth only one when stolen.
  for (const clicks of [5, 3]) {
    g.corp.clicks = clicks
    assert.ok(offer({ sure_gamble: 3 }))
  }
})

test('A steal cost can protect a winning agenda outside HQ if the Corp can finish the score', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 12
  g.runner.credits = 6
  g.runner.extraPoints = g.goal - 3
  g.check()
  rez(g, 'n_pot', 'new')
  add(g, 'bellona')
  add(g, 'project_ingatan')
  for (let i = 0; i < 5; i++) add(g, 'jailbreak')
  function move(events: number) {
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    return decide(g.project('corp'), 'hard', {}, { overclock: events }).action.id
  }
  assert.equal(move(0), 'bellona')
  assert.notEqual(move(2), 'bellona')
  g.corp.credits = 4
  assert.notEqual(move(0), 'bellona')
})

test('Repeated R&D accesses justify a concealed last-click score behind a contestable defense', () => {
  const { g } = race(['bran_1_0'])
  g.runner.extraPoints = 0
  g.check()
  rez(g, 'palisade', 'hq')
  add(g, 'oracle_thinktank')
  add(g, 'send_a_message', 'deck')
  add(g, 'offworld_office', 'deck')
  function move(clicks: number) {
    g.corp.clicks = clicks
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    const v = g.project('corp')
    v.decklist = { hedge_fund: 8, send_a_message: 1, offworld_office: 2, oracle_thinktank: 1, bran_1_0: 1, palisade: 1 }
    return decide(v, 'hard', {}, { conduit: 1, sure_gamble: 3 }).action.id
  }
  assert.notEqual(move(1), 'oracle_thinktank')
  put(g, 'conduit').counters.virus = 3
  assert.notEqual(move(2), 'oracle_thinktank')
  assert.equal(move(1), 'oracle_thinktank')
})

test('A spare R&D layer earns priority only with a live prize and no winning HQ steal', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.credits = 9
  g.runner.extraPoints = g.goal - 2
  g.runner.credits = 7
  g.check()
  rez(g, 'palisade', 'rd')
  put(g, 'marjanah')
  const layer = add(g, 'palisade')
  const prize = add(g, 'offworld_office', 'deck')
  function priority() {
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    const v = g.project('corp')
    v.decklist = { hedge_fund: 8, palisade: 2, offworld_office: 2 }
    const x = context(v, 'hard', {}, { marjanah: 1, sure_gamble: 8 })
    return installIce(x, x.server('rd')!, x.face(layer.uid)!, false).score
  }
  const other = add(g, 'offworld_office', 'hand')
  const exposedHQ = priority()
  g.move(other, 'discard')
  const defend = priority()
  assert.ok(defend > exposedHQ)
  g.move(prize, 'discard')
  assert.ok(priority() < defend)
})

test('A costly central needs real extra accesses when there is time for a better breach', () => {
  const g = fixture()
  g.runner.extraPoints = g.goal - 2
  g.runner.credits = 6
  g.check()
  add(g, 'jailbreak')
  put(g, 'conduit').counters.virus = 2
  function bonus(via = '', clicks = 0) {
    const x = context(g.project('runner'), 'hard', {}, { offworld_office: 3, end_of_the_line: 2, hedge_fund: 3 })
    return closingValue(x, x.server('rd')!, via, { hand: 3, clicks, credits: 2, runCredits: 0, afterRun: 0 })
  }
  assert.equal(bonus(), 0)
  assert.ok(bonus('conduit') > 0)
  assert.ok(bonus('jailbreak') > 0)
  put(g, 'rotary')
  assert.equal(bonus(), 0)
  assert.ok(bonus('', 1) > 0)
  g.corp.extraPoints = g.goal - 2
  g.check()
  assert.ok(bonus() > 0)
})

test('With time to rebuild, save the last four credits over a low-odds single HQ access', () => {
  const g = fixture()
  g.runner.extraPoints = g.goal - 1
  g.corp.extraPoints = g.goal - 4
  rez(g, 'afshar')
  rez(g, 'afshar')
  put(g, 'buzzsaw')
  add(g, 'the_basalt_spire')
  for (let i = 0; i < 2; i++) add(g, 'hedge_fund')
  g.runner.credits = 4
  g.runner.clicks = 2
  g.check()
  const pick = () => {
    g['current'] = { side: 'runner', phase: 'action', options: g['basics']('runner') }
    const v = g.project('runner')
    v.actions = v.actions.filter(a => a.kind === 'credit' || a.kind === 'run' && a.server === 'hq')
    return decide(v, 'hard', {}, { afshar: 2, the_basalt_spire: 1, hedge_fund: 10 }).action.kind
  }
  assert.equal(pick(), 'credit')
  g.corp.extraPoints++
  g.check()
  assert.equal(pick(), 'credit') // The score changed, but there's no scoring window.
  // The agenda hasn't moved. Once nine other cards are accounted
  // for, the same single access is worth the same four credits.
  for (const f of [...g.corp.deck.slice(1), ...g.corp.hand]) if (f.id === 'hedge_fund') {
    g.move(f, 'discard')
    f.faceup = true
  }
  assert.equal(pick(), 'run')
})
