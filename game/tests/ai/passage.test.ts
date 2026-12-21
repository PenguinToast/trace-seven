import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { accountForReveals, breachGoal } from '../../ai/runner/breachGoals.ts'
import { launch, projectRun, iceReplies, type Passage } from '../../ai/runner/passage.ts'
import { routeOdds } from '../../ai/runner/runs.ts'
import { rezReplies } from '../../ai/runner/remoteOdds.ts'
import { add, fixture, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

const stepIce = (...args: Parameters<typeof iceReplies>): Passage | undefined => {
  const [first] = iceReplies(...args)
  return first
}

test('A Corp that bids low can keep money to rez ice after this trace', () => {
  const g = fixture(undefined, 'noise_hacker_extraordinaire')
  rez(g, 'reboot_draco')
  g.corp.credits = 3
  g.runner.credits = 6
  g.corp.badPub = 1
  const outcomes = Array.from(iceReplies(attack(g)), p => [p!.corp, p!.budget.credits, p!.budget.runCredits])
  assert.deepEqual(outcomes, [[3, 4, 0], [2, 3, 0], [1, 2, 0], [0, 1, 0]])
})

function attack(g: ReturnType<typeof fixture>, via = '') {
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] })
  const x = context(v, 'hard', {}, { ice_wall: 2 })
  return launch(x, x.server('hq')!, via)!
}

function retry(p: Passage) {
  const x = projectRun(p.x, { ...p.x.v, run: undefined, runSource: undefined, phase: 'action' })
  return launch(x, x.server('hq')!, '', p.carry)!
}

test('A weakening counter shared with a breaker can pay only once, even on another run', () => {
  const g = fixture(undefined, 'kate_mac_mccaffrey_digital_tinker')
  rez(g, 'bastion')
  put(g, 'yusuf')
  const charge = put(g, 'datasucker')
  charge.counters.virus = 1
  assert.equal(stepIce(attack(g))!.phase, 'stopped')
  charge.counters.virus = 2
  const p = attack(g), passed = stepIce(p)!
  assert.equal(passed.phase, 'movement')
  const onCard = (state: Passage) => state.x.v.rig.find(f => f.id === charge.id)!.counters!.virus
  assert.equal(onCard(passed), 0)
  assert.equal(onCard(p), 2)
  assert.equal(stepIce(retry(passed))!.phase, 'stopped')
})

test('An outer pass pays its host, but neither a second run nor an inner layer restores a spent counter', () => {
  const g = fixture()
  rez(g, 'ice_wall')
  const outer = put(g, 'ice_wall', 'hq')
  put(g, 'kyuban', undefined, d => d.options.findIndex(a => a.card === outer.uid))
  const lady = put(g, 'cerberus_lady_h1')
  lady.counters.power = 1
  const p = attack(g)
  const uid = p.x.v.rig.find(f => f.id === lady.id)!.uid
  const dark = stepIce(p)!
  assert.equal(dark.budget.credits, p.budget.credits + 2)
  assert.equal(stepIce(dark)!.ahead, 0)
  const paid = stepIce(p, { id: 'ice_wall', fee: 1 })!
  assert.equal(paid.corp, p.corp - 1)
  assert.equal(paid.x.face(uid)!.counters!.power, 0)
  assert.equal(paid.budget.credits, dark.budget.credits)
  assert.equal(stepIce(paid)!.phase, 'stopped')
  const second = stepIce(retry(paid))!
  assert.equal(second.phase, 'stopped')
  assert.equal(second.budget.credits, paid.budget.credits)
  assert.equal(p.x.face(uid)!.counters!.power, 1)
})

test('Bypassing an ice leaves all three Corp choices on rez', () => {
  const g = fixture()
  put(g, 'anemone', 'hq')
  add(g, 'hedge_fund')
  add(g, 'inside_job')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  const run = attack(g, 'inside_job')
  const answers = [...rezReplies(run, new Map([['anemone', 1]]))]
  assert.equal(answers.length, 3)
  assert.ok(answers.includes(undefined)) // decline rez
  const hold = answers.find(t => t?.keepHand)
  assert.ok(hold)
  const held = stepIce(run, hold)!
  assert.equal(held.corp, run.corp - hold.fee)
  assert.equal(held.x.v.corp.hand.length, 1)
  assert.equal(held.budget.hand, 2)
  const fire = answers.find(t => t && !t.keepHand)
  assert.ok(fire)
  const hit = stepIce(run, fire)!
  assert.equal(hit.budget.hand, 0)
  assert.equal(hit.x.v.corp.hand.length, 0)
  assert.equal(hit.ahead, 0)
  assert.equal(run.budget.hand, 2)
  assert.equal(run.x.v.corp.hand.length, 1)
})

test('Paying from hidden HQ cannot turn a known agenda into a certain steal', () => {
  const g = fixture()
  put(g, 'anemone', 'hq')
  add(g, 'project_atlas')
  add(g, 'hedge_fund')
  add(g, 'inside_job')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  g.runner.extraPoints = g.goal - 2
  g.check()
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] })
  const x = context(v, 'hard', {}, { anemone: 1, project_atlas: 1, hedge_fund: 9 })
  x.opponent!.held = ['project_atlas']
  const run = launch(x, x.server('hq')!, 'inside_job')!
  const fire = Array.from(rezReplies(run, new Map([['anemone', 1]]))).find(t => t && !t.keepHand)
  assert.ok(fire)
  const p = stepIce(run, fire)!, y = accountForReveals(p.x)
  assert.equal(y.v.corp.hand.length, 1)
  assert.equal(y.v.corp.discard.length, 1)
  for (const id of ['hq', 'archives', 'rd']) {
    const target = breachGoal(y, y.server(id)!)!
    assert.equal(target.evaluate(y, p.budget).win, 0)
    assert.deepEqual(Array.from(target.samples(p.budget)), [undefined])
  }
  const read = { ...y, rd: ['hedge_fund'] }
  const [top] = breachGoal(read, read.server('rd')!)!.samples(p.budget)
  assert.equal(top?.cards[0].id, 'hedge_fund')
  assert.deepEqual(x.opponent!.held, ['project_atlas'])
})

test('Pichação gives back the click on two passes and returns to grip before a third', () => {
  const g = fixture()
  const host = put(g, 'enigma', 'hq')
  put(g, 'pichacao', undefined, d => d.options.findIndex(a => a.card === host.uid))
  const first = stepIce(attack(g))!
  const second = stepIce(retry(first))!
  const third = stepIce(retry(second))!
  assert.equal(first.budget.clicks, g.runner.clicks)
  assert.equal(second.budget.clicks, first.budget.clicks)
  assert.equal(second.x.v.runner.hand[0].id, 'pichacao')
  assert.equal(second.x.server('hq')!.ice[0].hosted!.length, 0)
  assert.equal(third.budget.clicks, second.budget.clicks - 1)
  // Re-planning from a real menu has no synthetic inventory. The
  // hosted copy advertises the earlier click earned on a different run.
  g.flags.gainedRunClick = 1
  assert.equal(stepIce(attack(g))!.x.v.runner.hand[0].id, 'pichacao')
})

test('Once-per-run breakers refresh and a newly installed tool can use counters on the retry', () => {
  const g = fixture()
  rez(g, 'ice_wall')
  rez(g, 'rototurret')
  put(g, 'mongoose')
  const first = stepIce(attack(g))!
  assert.equal(stepIce(first)!.phase, 'stopped')
  const v = first.x.v
  const dog = { id: 'cerberus_lady_h1', uid: 'install' }
  const x = projectRun(first.x, { ...v, rig: [...v.rig, dog] })
  const second = stepIce(retry({ ...first, x }))!
  assert.equal(second.phase, 'movement')
  const paid = stepIce(second)!
  assert.equal(paid.ahead, 0)
  assert.equal(paid.x.face(dog.uid)?.counters?.power, 3)
})

test('Rez effects can deny a click from a hosted program or a click break on a later encounter', () => {
  const g = fixture()
  rez(g, 'eli_1_0')
  const wall = put(g, 'bumi_1_0', 'hq')
  put(g, 'pichacao', undefined, d => d.options.findIndex(a => a.card === wall.uid))
  add(g, 'inside_job')
  const p = attack(g, 'inside_job')
  const trash = stepIce(p, { id: 'bumi_1_0', fee: 3 })!
  assert.equal(trash.budget.clicks, p.budget.clicks)
  assert.equal(trash.x.server('hq')!.ice[1].hosted!.length, 0)
  assert.equal(stepIce(trash)?.phase, 'movement')
  const lock = stepIce(p, { id: 'hakarl_1_0', fee: 4 })!
  assert.equal(lock.budget.clicks, p.budget.clicks + 1)
  assert.equal(stepIce(lock)?.phase, 'stopped')
})

test('A run event spends a first-run credit toll but leaves a basic-only click toll for the retry', () => {
  for (const id of ['service_outage', 'enhanced_login_protocol']) {
    const g = fixture()
    add(g, 'dirty_laundry')
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] })
    v.corp.other = [{ uid: 'current', id }]
    const x = context(v, 'hard', {})
    const event = launch(x, x.server('hq')!, 'dirty_laundry')!
    const basic = retry(event)
    const next = retry(basic)
    assert.equal(event.budget.credits, v.runner.credits - 2 - Number(id === 'service_outage'))
    assert.equal(basic.budget.credits, event.budget.credits)
    assert.equal(basic.budget.clicks, event.budget.clicks - 1 - Number(id === 'enhanced_login_protocol'))
    assert.equal(next.budget.clicks, basic.budget.clicks - 1)
  }
})

test('Resuming from movement preserves paid tolls and does not refresh run credits', () => {
  const g = fixture('earth_station_sea_headquarters')
  rez(g, 'ice_wall')
  rez(g, 'ice_wall')
  put(g, 'corroder')
  put(g, 'mantle').counters.credit = 1
  g.runner.credits = 3
  const first = stepIce(attack(g))!
  assert.equal(first.budget.credits, 2)
  assert.equal(first.budget.runCredits, 0)
  const resumed = launch(first.x, first.x.server('hq')!)!
  assert.equal(resumed.ahead, 1)
  assert.deepEqual(resumed.budget, first.budget)
  const through = stepIce(resumed)!
  assert.equal(through.budget.credits, 1)
  const again = retry(through)
  assert.equal(again.budget.credits, 0)
  assert.equal(stepIce(again)!.phase, 'stopped')
})

test('Jacking out after a full break resets the rows and run boost, but keeps turn strength', () => {
  const g = fixture()
  const ice = rez(g, 'bumi_1_0')
  const breaker = put(g, 'carmen')
  const r = run(g, ice)
  r.phase = 'movement'
  r.pastIce = { uid: ice.uid, bypassed: false }
  for (const s of r.subs) s.broken = true
  ice.marks.strengthTurn = g.serial
  ice.marks.turnStrength = 1
  r.flags['strength:' + breaker.uid] = 2
  const v = decisionView(g, { side: 'runner', phase: 'movement', options: [] })
  const x = context(v, 'hard', {})
  const moved = launch(x, x.server('hq')!)!
  assert.equal(moved.ahead, 0)
  assert.ok(moved.x.server('hq')!.ice[0].subs!.every(s => s.broken))
  const again = retry(moved)
  assert.equal(again.x.server('hq')!.ice[0].strength, g.strength(ice))
  assert.equal(again.x.breakers[0].strength, g.strength(breaker) - 2)
  assert.equal(stepIce(again)!.budget.credits, again.budget.credits - 4)
})

test('Selecting a server after paying for a run event does not consume a second copy', () => {
  const g = fixture()
  add(g, 'inside_job')
  const v = decisionView(g, { side: 'runner', phase: 'choice', options: [] })
  v.focus = { uid: 'paid', id: 'inside_job' }
  const x = context(v, 'hard', {})
  const p = launch(x, x.server('hq')!, v.focus.id)!
  assert.equal(p.x.v.runSource?.uid, 'paid')
  assert.equal(p.budget.credits, v.runner.credits)
  assert.equal(p.budget.clicks, v.runner.clicks)
  assert.deepEqual(p.x.v.runner.hand, v.runner.hand)
})

test('Both forecasts pay for a second bypass only after a second encounter, even on a movement replan', () => {
  const via = 's_dobrado'
  for (const active of [true, false]) {
    const g = fixture()
    rez(g, 'ice_wall')
    if (active) rez(g, 'ice_wall')
    else put(g, 'ice_wall', 'hq')
    add(g, via)
    g.corp.credits = 0
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
    v.runner.points = 4
    const x = context(v, 'hard', {}, { ice_wall: 2 })
    const site = x.server('hq')!
    const expected = 1 + Number(active)
    assert.equal(routeOdds(x, site, via)?.clicks, expected)
    const first = stepIce(launch(x, site, via)!)!
    assert.equal(first.budget.clicks, v.runner.clicks - 1)
    const resumed = launch(first.x, first.x.server('hq')!)!
    for (const run of [first, resumed]) {
      const through = stepIce(run)!
      assert.equal(through.ahead, 0)
      assert.equal(through.budget.clicks, v.runner.clicks - expected)
    }
  }
})
