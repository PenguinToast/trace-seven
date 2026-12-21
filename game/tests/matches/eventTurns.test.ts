import test from 'node:test'
import assert from 'node:assert/strict'
import { canRez } from '../../engine/rez.ts'
import { add, put, rez } from '../rulings/rigCases.ts'
import { actions, move } from './driver.ts'
import {
  whenOffered,
  board,
  refresh,
  play,
  finish,
  run,
  endTurn,
  either,
  ask,
  success,
  trash,
} from './runnerTable.ts'

test('Syn Attack makes the Corp draw or discard specific HQ cards', () => {
  for (const yes of either) {
    const { g, e } = board('syn_attack')
    const a = add(g, 'ice_wall'),
      b = add(g, 'hedge_fund'),
      c = add(g, 'hedge_fund')
    play(g, e, ask(yes), whenOffered(a, b))
    assert.equal(g.corp.hand.length, yes ? 7 : 1)
    assert.equal(c.zone, 'hand')
    assert.equal(g.corp.discard.length, yes ? 0 : 2)
  }
})

test('Frame Job forfeits the chosen agenda for one bad publicity', () => {
  const { g, e } = board('frame_job')
  const a = add(g, 'project_atlas'),
    b = add(g, 'hostile_takeover')
  g.move(a, 'scored', 'runner')
  g.move(b, 'scored', 'runner')
  play(g, e, a)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.runner.points, 1)
  assert.deepEqual(g.runner.scored, [b])
})

test('Political Graffiti reduces the selected scored agenda until a purge', () => {
  const { g, e } = board('political_graffiti')
  const a = add(g, 'project_atlas'),
    b = add(g, 'hostile_takeover')
  g.move(a, 'scored')
  g.move(b, 'scored')
  play(g, e, a)
  assert.equal(e.host, a)
  assert.equal(g.corp.points, 2)
  endTurn(g)
  finish(g, 'purge')
  assert.equal(e.zone, 'discard')
  assert.equal(g.corp.points, 3)
})

test('The Price of Freedom pays with a connection and locks the advance action next turn', () => {
  const { g, e } = board('the_price_of_freedom')
  const t = put(g, 'kati_jones')
  put(g, 'professional_contacts')
  const goal = put(g, 'project_atlas', 'new')
  play(g, e, t)
  assert.ok(e.marks.removed)
  assert.equal(t.zone, 'discard')
  endTurn(g)
  assert.ok(!actions(g).some((a) => a.kind === 'advance' && a.card === goal.uid))
})

test('Apocalypse trashes ice and roots, turns the rig facedown and frees memory', () => {
  const { g, e } = board('apocalypse')
  const asset = put(g, 'pad_campaign', 'new'),
    ice = rez(g, 'ice_wall')
  const t = put(g, 'cleaver')
  success(g)
  play(g, e)
  assert.equal(asset.zone, 'discard')
  assert.equal(ice.zone, 'discard')
  assert.equal(t.zone, 'installed')
  assert.equal(t.faceup, false)
  assert.equal(g.memory(), 0)
})

test('Another Day, Another Paycheck counts points in both score areas if the trace fails', () => {
  for (const win of either) {
    const { g, e, balance } = board('another_day_another_paycheck')
    g.move(add(g, 'project_atlas'), 'scored')
    add(g, 'hostile_takeover')
    play(g, e)
    run(g, 'hq', 2, win ? 2 : 0)
    assert.equal(g.runner.points, 1)
    assert.equal(g.corp.credits, 28)
    assert.equal(g.runner.credits, balance + Number(win))
  }
})

test('Encore takes an extra Runner turn, then resumes alternation', () => {
  const { g, e } = board('encore')
  success(g)
  play(g, e)
  assert.ok(e.marks.removed)
  endTurn(g)
  assert.equal(g.active, 'runner')
  assert.equal(g.runner.clicks, 4)
  endTurn(g)
  assert.equal(g.active, 'corp')
})

test('Notoriety becomes a one-point agenda', () => {
  const { g, e } = board('notoriety')
  success(g)
  play(g, e)
  assert.equal(e.zone, 'scored')
  assert.equal(g.runner.points, 1)
})

test('Freedom Through Equality becomes a one-point agenda on the first steal', () => {
  const { g, e } = board('freedom_through_equality')
  add(g, 'project_atlas')
  play(g, e)
  assert.equal(g.runner.points, 0)
  run(g, 'hq')
  assert.equal(e.zone, 'scored')
  assert.equal(g.runner.points, 3)
})

test('Populist Rally reduces only the next Corp click allotment', () => {
  const { g, e } = board('populist_rally')
  put(g, 'scrubber')
  play(g, e)
  endTurn(g)
  assert.equal(g.corp.clicks, 2)
  endTurn(g)
  endTurn(g)
  assert.equal(g.corp.clicks, 3)
})

test('Peace in Our Time pays each player and disables all runs until next turn', () => {
  const { g, e, balance } = board('peace_in_our_time')
  const p = add(g, 'dirty_laundry')
  play(g, e)
  assert.equal(g.runner.credits, balance + 10)
  assert.equal(g.corp.credits, 35)
  assert.ok(!actions(g).some((a) => a.kind === 'run'))
  const blocked = add(g, 'dirty_laundry')
  play(g, blocked, 'skip')
  assert.equal(blocked.zone, 'discard')
  assert.equal(g.runner.clicks, 4)
  assert.equal(g.runner.credits, balance + 10 - blocked.card.cost!)
  assert.ok(!g.flags.runs)
  assert.ok(!g.flags.success)
  endTurn(g)
  endTurn(g)
  play(g, p, 'hq')
  assert.ok(g.flags.success)
})

test('Power to the People pays only once for agenda access', () => {
  const { g, e, balance } = board('power_to_the_people')
  add(g, 'project_atlas')
  add(g, 'project_atlas')
  play(g, e)
  run(g, 'hq')
  run(g, 'hq')
  assert.equal(g.runner.points, 4)
  assert.equal(g.runner.credits, balance + 7)
})

test('Three Steps Ahead pays at turn end for successes including repeat runs', () => {
  const { g, e, balance } = board('three_steps_ahead')
  rez(g, 'ice_wall', 'rd')
  play(g, e)
  run(g, 'rd')
  run(g, 'archives')
  run(g, 'archives')
  assert.equal(g.runner.credits, balance)
  endTurn(g)
  assert.equal(g.runner.credits, balance + 2 + 4)
})

test('Corporate Grant charges only the first install each turn', () => {
  const { g, e } = board('corporate_grant')
  const a = add(g, 'cleaver'),
    b = add(g, 'cleaver')
  play(g, e)
  play(g, a)
  play(g, b)
  assert.equal(g.corp.credits, 29)
})

test('System Outage exempts the mandatory draw and charges for a later draw', () => {
  const { g, e } = board('system_outage')
  play(g, e)
  endTurn(g)
  assert.equal(g.corp.credits, 30)
  move(g, (a) => a.kind === 'draw')
  assert.equal(g.corp.credits, 29)
})

test('Net Celebrity spends one recurring credit on the first paid trash', () => {
  const { g, e, balance } = board('net_celebrity')
  const targets = [put(g, 'pad_campaign', 'new'), put(g, 'pad_campaign', 'new')]
  play(g, e)
  for (const p of targets) run(g, p.server!, trash)
  assert.equal(g.runner.credits, balance - 7)
  endTurn(g)
  endTurn(g)
  const next = put(g, 'pad_campaign', 'new')
  const before = g.runner.credits
  refresh(g)
  run(g, next.server!, trash)
  assert.equal(g.runner.credits, before - 3)
})

for (const id of ['system_seizure', 'scrubbed'])
  test(id + ' reduces the credit cost of breaking ice only on the first run', () => {
    const { g, e, balance } = board(id)
    put(g, 'corroder')
    rez(g, 'wall_of_static')
    rez(g, 'wall_of_static')
    play(g, e)
    for (const expected of [3, 7]) {
      run(g, 'hq', 'dynamic-ability', 'dynamic-ability')
      assert.equal(g.runner.credits, balance - expected)
    }
  })

test('Corporate Scandal enables Blackmail without a bad publicity counter', () => {
  const { g, e } = board('corporate_scandal')
  const p = add(g, 'blackmail')
  put(g, 'ice_wall', 'hq')
  add(g, 'project_atlas')
  assert.ok(!g.canPlay(p))
  play(g, e)
  play(g, p, 'hq')
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.runner.points, 2)
})

test('Employee Strike suppresses the Corp identity until a new current replaces it', () => {
  const { g, e } = board('employee_strike')
  const p = add(g, 'traffic_jam')
  play(g, e)
  assert.equal(g.project('corp').corp.identity.suppressed?.source, e.id)
  play(g, p)
  assert.equal(g.project('corp').corp.identity.suppressed, undefined)
})

test('Rumor Mill suppresses a unique asset but leaves nonunique assets active', () => {
  const { g, e } = board('rumor_mill')
  const a = rez(g, 'jackson_howard', 'new'),
    b = rez(g, 'pad_campaign', 'new')
  const other = add(g, 'traffic_jam')
  play(g, e)
  assert.deepEqual(g.abilitiesOf(a), {})
  assert.ok(Object.keys(g.abilitiesOf(b)).length)
  play(g, other)
  assert.ok(Object.keys(g.abilitiesOf(a)).length)
})

test('Government Investigations removes the secret two-credit bid from Rigged Results', () => {
  const { g, e, balance } = board('government_investigations')
  const p = add(g, 'rigged_results')
  rez(g, 'ice_wall')
  play(g, e)
  move(g, (a) => a.card === p.uid)
  assert.equal(actions(g).length, 2)
  finish(g, 1, 1)
  assert.equal(g.runner.credits, balance - p.card.cost! - 1)
  assert.ok(!g.flags.success)
})

test('Interdiction blocks non-ice rezzes only until the Corp turn', () => {
  const { g, e } = board('interdiction')
  const p = put(g, 'pad_campaign', 'new'),
    q = put(g, 'ice_wall', 'hq')
  play(g, e)
  run(g, 'hq', (o) => o.kind === 'rez' && o.card === q.uid)
  assert.equal(q.rezzed, true)
  assert.equal(p.rezzed, false)
  assert.equal(canRez(g, p), false)
  endTurn(g)
  assert.equal(canRez(g, p), true)
})

test('Hacktivist Meeting discards an HQ card to rez a non-ice install', () => {
  const { g, e } = board('hacktivist_meeting')
  const p = put(g, 'pad_campaign', 'new'),
    q = put(g, 'pad_campaign', 'new')
  const hq = add(g, 'hedge_fund')
  play(g, e)
  run(g, p.server!, (o) => o.kind === 'rez' && o.card === p.uid, 'leave')
  assert.equal(p.rezzed, true)
  assert.equal(hq.zone, 'discard')
  assert.equal(canRez(g, q), false)
})

test('Itinerant Protesters shrinks the Corp hand by the bad publicity count', () => {
  const { g, e } = board('itinerant_protesters')
  g.corp.badPub = 2
  play(g, e)
  assert.equal(g.handSize('corp'), 3)
  play(g, add(g, 'traffic_jam'))
  assert.equal(g.handSize('corp'), 5)
})

test('Traffic Jam increases requirements only for agendas the Corp has already scored', () => {
  const { g, e } = board('traffic_jam')
  g.move(add(g, 'hostile_takeover'), 'scored')
  const p = put(g, 'hostile_takeover', 'new'),
    q = put(g, 'project_atlas', 'new')
  p.counters.advancement = 2
  play(g, e)
  endTurn(g)
  assert.equal(g.advancement(p), 3)
  assert.equal(g.advancement(q), 3)
  assert.equal(g.canScore(p), false)
  move(g, (o) => o.kind === 'advance' && o.card === p.uid)
  assert.equal(g.canScore(p), true)
})

test('Unscheduled Maintenance stops a second ice install until the next Corp turn', () => {
  const { g, e } = board('unscheduled_maintenance')
  const a = add(g, 'ice_wall'),
    b = add(g, 'ice_wall')
  play(g, e)
  endTurn(g)
  move(g, (o) => o.kind === 'play' && o.card === a.uid && o.server === 'hq')
  assert.equal(a.zone, 'installed')
  assert.equal(g.canInstall(b), false)
  endTurn(g)
  endTurn(g)
  assert.equal(g.canInstall(b), true)
})
