import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, add, put, rez } from '../rulings/rigCases.ts'
import { choose, recommend, type Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { goal } from '../../story/setup.ts'
import type { View, Side, MissionView } from '../../types.ts'

function position(g: ReturnType<typeof fixture>, side: Side, mission?: MissionView): View {
  g.active = side
  return {
    ...g.project(side),
    side,
    mission,
    decision: side,
    phase: 'action',
    prompt: undefined,
    focus: undefined,
    actions: g['basics'](side).map(({ exec, ...action }, i) => ({ ...action, key: String(i) })),
  }
}

function pick(v: View, m: Memory = {}) {
  const key = choose(v, 'hard', m)
  return v.actions.find((a) => a.key === key)!
}

function retaliation(g: Match) {
  const v = position(g, 'runner')
  v.heist = { job: 'hq', plan: 'damage', progress: 0, targets: [], pushing: false, bonus: false, intel: [] }
  return v
}

test('A cache hint depends on earned intel, breaker coverage and time to recover', () => {
  const g = fixture('jinteki_restoring_humanity')
  const site = put(g, 'urtica_cipher', 'new')
  put(g, 'n_pot', site.server)
  put(g, 'unity')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const v = position(g, 'runner')
  v.heist = { job: 'lab', progress: 2, targets: [], pushing: false, bonus: false, intel: [] }
  v.turn = 2
  v.phase = 'choice'
  v.actions = ['push', 'extract'].map(mode => ({ kind: 'choice', key: mode, mode, label: '' }))
  assert.equal(recommend(v)?.action.mode, 'extract')
  v.heist.ice = 'barrier'
  assert.equal(recommend(v)?.action.mode, 'extract')
  v.heist.ice = 'code gate'
  assert.equal(recommend(v)?.action.mode, 'push')
  v.turn = 4
  assert.equal(recommend(v)?.action.mode, 'extract')
})

test('Prepare for Blackout if two basic tag removals would cost more credits than available', () => {
  const g = fixture('nbn_reality_plus')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  g.runner.tags = 2
  g.runner.clicks = 2
  g.runner.credits = 2
  const v = position(g, 'runner')
  v.heist = { job: 'lab', progress: 1, targets: [], pushing: false, bonus: false, intel: [], plan: 'blackout' }
  assert.equal(pick(v).kind, 'draw')
  v.runner.credits = 4
  assert.equal(pick(v).kind, 'remove-tag')
})

test('The Runner can count AirbladeX and the first DreamNet draw against a three-damage ambush', () => {
  const g = fixture('jinteki_restoring_humanity')
  put(g, 'dreamnet')
  const blade = put(g, 'airbladex_jsrf_ed')
  blade.counters.power = 1
  const target = put(g, 'urtica_cipher', 'new')
  target.counters.advancement = 1
  add(g, 'sure_gamble')
  function decide(success: boolean) {
    const v = retaliation(g)
    v.actions = v.actions.filter(a => a.server === target.server || a.kind === 'draw')
    return pick(v, { turn: v.turn, success })
  }
  assert.equal(decide(false).server, target.server)
  assert.equal(decide(true).kind, 'draw')
  // DreamNet cannot absorb damage until the run gets through the ice.
  rez(g, 'karuna', target.server)
  assert.equal(decide(false).kind, 'draw')
})

test('AirbladeX cannot cover Corp scoring damage. Refill the grip and recycle an empty stack', () => {
  const g = fixture('jinteki_restoring_humanity')
  put(g, 'airbladex_jsrf_ed')
  add(g, 'sure_gamble')
  g.runner.clicks = 1
  assert.equal(pick(retaliation(g)).kind, 'draw')
  g.runner.deck = []
  for (let i = 0; i < 12; i++) add(g, 'sure_gamble', 'discard')
  const recycle = add(g, 'ashen_epilogue')
  assert.equal(pick(retaliation(g)).card, recycle.uid)
})

test('At headquarters the Runner weighs free trashes and sabotage against fresh agenda accesses', () => {
  const g = fixture('jinteki_restoring_humanity', 'zahya_sadeghi_versatile_smuggler')
  const nico = rez(g, 'nico_campaign', 'new')
  const azimat = put(g, 'azimat')
  for (let i = 0; i < 5; i++) add(g, 'cleaver')
  g.corp.credits = 2
  g.runner.credits = 2
  function target() {
    const v = position(g, 'runner')
    v.heist = { job: 'hq', progress: 0, targets: [], pushing: false, bonus: false, intel: [] }
    v.actions = v.actions.filter(a => a.kind === 'run')
    return pick(v).server
  }
  assert.equal(target(), nico.server)
  nico.counters.credit = 3
  assert.equal(target(), 'rd')
  nico.counters.credit = 9
  azimat.counters.credit = 0
  g.runner.credits = 3
  assert.equal(target(), 'rd')
  put(g, 'cacophony')
  assert.equal(target(), nico.server)
})

test('The Corp hint saves Seamless Launch for the turn after installing Offworld Office', () => {
  const g = new Match('corp-intro-32', library['boosted-corp'], library['boosted-runner'], 'line')
  function decide() {
    return g.project(g.project('corp').decision)
  }
  for (let i = 0; i < 2; i++) {
    const v = decide()
    g.apply(v.side, v.actions.find(a => a.kind === 'keep')!.key)
  }
  const install = decide().actions.find(a => a.id === 'offworld_office' && a.server === 'remote1')!
  g.apply('corp', install.key)
  const root = (side: Side) => g.project(side).servers.find(s => s.id === 'remote1')!.root[0]
  assert.equal(root('runner').id, undefined)
  assert.equal(root('runner').installedThisTurn, undefined)
  assert.equal(root('corp').installedThisTurn, true)
  // Launch is already playable on the preinstalled ice.
  assert.ok(decide().actions.some(a => a.id === 'seamless_launch'))
  assert.notEqual(recommend(decide())!.action.id, 'seamless_launch')

  for (let i = 0; i < 20; i++) {
    const v = decide()
    if (v.turn === 2 && v.side === 'corp' && v.phase === 'action') break
    const a = v.actions.find(a => ['credit', 'end-turn', 'continue'].includes(a.kind))!
    g.apply(v.side, a.key)
  }
  assert.equal(g.turn, 2)
  assert.equal(root('corp').installedThisTurn, undefined)
  const launch = recommend(decide())!.action
  assert.equal(launch.id, 'seamless_launch')
  g.apply('corp', launch.key)
  g.apply('corp', recommend(decide())!.action.key)
  assert.equal(root('corp').counters?.advancement, 2)
})

test('Attacking an empty Archives again can finish the seal mission but has no ordinary payoff', () => {
  const g = fixture()
  const v = position(g, 'runner', { id: 'seal', progress: [2, goal.breaches - 1], targets: ['archives'] })
  const memory = () => ({ turn: v.turn, runs: { archives: 2 }, reached: { archives: true } })
  assert.equal(pick(v, memory()).server, 'archives')
  assert.notEqual(pick({ ...v, mission: undefined }, memory()).server, 'archives')
})

test('When a breach completes the receipt, install a matching breaker instead of running into known ice', () => {
  const g = fixture()
  rez(g, 'palisade', 'archives')
  const breaker = add(g, 'cleaver')
  const v = position(g, 'runner', { id: 'receipt', progress: [1], targets: ['archives'] })
  assert.equal(pick(v).card, breaker.uid)
})

test('The license rewards clearing the last tag and ending the turn without making another run', () => {
  const g = fixture()
  g.runner.tags = 1
  const v = position(g, 'runner', { id: 'license', progress: [goal.license, 1, 1], targets: [] })
  v.runner.points = goal.license
  assert.equal(pick(v).kind, 'remove-tag')
  v.runner.tags = 0
  v.mission!.progress[2] = 0
  v.actions.push({ kind: 'end-turn', label: 'End turn', key: 'end' })
  assert.equal(pick(v).kind, 'end-turn')
})

test('The Corp protects an empty vault rather than an ordinary central with the only ice in HQ', () => {
  const g = fixture()
  add(g, 'palisade')
  const v = position(g, 'corp', { id: 'vault', progress: [1, 0], targets: ['hq'] })
  assert.equal(pick(v).server, 'hq')
  assert.notEqual(pick({ ...v, mission: undefined }).server, 'hq')
})

test('Skip expensive outer ice when only the inner barrier can prevent a decisive breach', () => {
  const g = fixture()
  const inner = put(g, 'palisade', 'archives'),
    outer = put(g, 'bran_1_0', 'archives')
  g.corp.credits = 6
  const v = position(g, 'corp', { id: 'seal', progress: [2, goal.breaches - 1], targets: ['archives'] })
  v.run = { server: 'archives', position: 2, phase: 'approach-ice', ice: outer.uid }
  v.actions = [
    { kind: 'rez', label: 'Rez', key: 'rez', card: outer.uid },
    { kind: 'continue', label: 'Continue', key: 'pass' },
  ]
  assert.equal(pick(v).key, 'pass')
  v.run.ice = inner.uid
  v.run.position = 1
  v.actions[0].card = inner.uid
  assert.equal(pick(v).key, 'rez')
})

test('An immediate score goes to the uncounted ballot remote', () => {
  const g = fixture()
  const first = put(g, 'palisade', 'new'),
    next = put(g, 'palisade', 'new')
  add(g, 'project_yagi_uda')
  const v = position(g, 'corp', { id: 'ballots', progress: [1], targets: [next.server!] })
  const target = pick(v)
  assert.equal(target.id, 'project_yagi_uda')
  assert.notEqual(target.server, first.server)
})

test('A known signing instruction behind impassable ice can be trashed through Pinhole Threading', () => {
  const g = fixture()
  const wall = rez(g, 'palisade', 'new')
  rez(g, 'nico_campaign', wall.server)
  const event = add(g, 'pinhole_threading')
  const v = position(g, 'runner', { id: 'envelopes', progress: [2], targets: [wall.server!] })
  assert.equal(pick(v).card, event.uid)
})

test('Warehouse keeps a matching breaker and spends Mutual Favor on the job even with a visible optional sentry', () => {
  for (const [corp, matching, other] of [
    ['weyland_consortium_built_to_last', 'makler', 'sang_kancil'],
    ['haas_bioroid_precision_design', 'sang_kancil', 'makler'],
  ] as const) {
    const g = fixture(corp, 'zahya_sadeghi_versatile_smuggler')
    const remote = put(g, 'regolith_mining_license', 'new')
    const sentry = put(g, 'drafter', remote.server)
    const hq = put(g, 'palisade', 'hq')
    hq.rezzed = false
    sentry.rezzed = true
    for (const id of ['side_hustle', 'verbal_plasticity', matching, 'tailgate', 'docklands_pass']) add(g, id)
    const v = position(g, 'runner')
    v.heist = { edition: 15, job: 'warehouse', progress: 0, targets: ['archives'], pushing: false, bonus: false, intel: [] }
    v.phase = 'mulligan'
    v.actions = [{ kind: 'keep', key: 'k', label: 'Keep hand' }, { kind: 'mulligan', key: 'm', label: 'Redraw 3' }]
    assert.equal(pick(v).kind, 'keep')
    v.runner.hand[2] = { uid: 'other', id: other }
    assert.equal(pick(v).kind, 'mulligan')
    v.phase = 'choice'
    v.heist.progress = 1
    v.heist.targets = ['hq']
    v.focus = { uid: 'favor', id: 'mutual_favor' }
    v.actions = ['carmen', matching, other].map(id => ({ kind: 'choice', id, key: id, label: id }))
    assert.equal(pick(v).id, matching)
  }
})

test('Relay mulligan uses an earned report to look for the second central’s breaker', () => {
  const g = fixture('weyland_consortium_built_to_last', 'zahya_sadeghi_versatile_smuggler')
  for (const id of ['side_hustle', 'verbal_plasticity', 'carmen', 'makler', 'docklands_pass']) add(g, id)
  const v = position(g, 'runner')
  v.heist = { edition: 15, job: 'relay', progress: 0, targets: ['hq', 'rd'], pushing: false, bonus: false, intel: [] }
  v.phase = 'mulligan'
  v.actions = [{ kind: 'keep', key: 'k', label: 'Keep hand' }, { kind: 'mulligan', key: 'm', label: 'Redraw 3' }]
  v.heist.ice = 'sentry'
  assert.equal(pick(v).kind, 'keep')
  v.heist.ice = 'barrier'
  assert.equal(pick(v).kind, 'mulligan')
})

test('Against Paywall, a safe tag can wait until the Runner can steal Bellona', () => {
  const g = fixture('nbn_reality_plus')
  const prize = put(g, 'bellona', 'new')
  g.runner.tags = 1
  g.runner.credits = 4
  for (let i = 0; i < 4; i++) add(g, 'unity')
  const v = position(g, 'runner')
  v.heist = { job: 'hq', plan: 'paywall', progress: 0, targets: [], pushing: false, bonus: false, intel: [] }
  const m = { turn: v.turn, knownRoots: { [prize.uid]: 'bellona' } }
  assert.equal(pick(v, m).kind, 'credit')
  v.runner.credits = 5
  assert.equal(pick(v, m).server, prize.server)
  v.heist.plan = 'blackout'
  v.runner.credits = 4
  v.runner.clicks = 1
  assert.equal(pick(v, m).kind, 'remove-tag')
})

test('Last click in an unscouted Relay protects four cards unless a breach finishes now', () => {
  const g = fixture('nbn_reality_plus')
  g.runner.tags = 1
  g.runner.credits = 3
  g.runner.clicks = 1
  for (let i = 0; i < 3; i++) add(g, 'unity')
  const v = position(g, 'runner')
  v.heist = { job: 'relay', progress: 0, targets: ['hq', 'rd'], pushing: false, bonus: false, intel: [] }
  assert.equal(pick(v).kind, 'remove-tag')
  v.heist.progress = 1
  v.heist.targets = ['rd']
  assert.equal(pick(v).server, 'rd')
})

test('Bankhar declines blind ice with a thin grip and can open a known stop when healthy', () => {
  const g = fixture('haas_bioroid_precision_design')
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  const ice = put(g, 'palisade', prize.server)
  const bankhar = put(g, 'tsakhia_bankhar_gantulga')
  add(g, 'unity')
  add(g, 'unity')
  const prompt = () => {
    const v = position(g, 'runner')
    v.phase = 'choice'
    v.focus = { uid: bankhar.uid, id: bankhar.id }
    v.actions = [prize.server!, 'decline'].map(mode =>
      ({ label: '', key: mode, kind: 'choice', mode, pickPurpose: 'targetServer' }))
    return v
  }
  const m: Memory = {}
  assert.equal(pick(prompt(), m).mode, 'decline')
  ice.rezzed = ice.faceup = true
  assert.equal(pick(prompt(), m).mode, prize.server)
  assert.equal(m.bankhar, prize.server)
  assert.equal(pick(position(g, 'runner'), m).server, prize.server)
  g.turn++
  pick(position(g, 'runner'), m)
  assert.equal(m.bankhar, undefined)
})
