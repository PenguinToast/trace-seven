import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, next, play, put, rez, type Answer } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function remote(prize: string, guardFirst: boolean) {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const id = 'ash_2x3zb9cy'
  const first = guardFirst ? rez(g, id, 'new') : put(g, prize, 'new')
  const site = first.server!
  const ash = guardFirst ? first : rez(g, id, site)
  const agenda = guardFirst ? put(g, prize, site) : first
  // A facedown card whose type can be inferred from the registered list.
  agenda.counters.advancement = 2
  g.runner.extraPoints = g.corp.extraPoints = g.goal - 2
  g.corp.credits = 0
  const list: Record<string, number> = { hedge_fund: 8, [id]: 1, [prize]: 1 }
  return { g, site, ash, agenda, list }
}

function attempt({ g, site, list }: ReturnType<typeof remote>, credits: number, clicks: number, startOnRun = false) {
  g.runner.credits = credits
  g.runner.clicks = clicks
  g.check()
  const pilot = hardPilot(g, 'runner', list)
  const bids: number[] = [], actions: string[] = []
  const answer: Answer = d => {
    if (d.side === 'corp') return d.traceBid ? d.options.length - 1 : next(d)
    const i = pilot(d)
    if (d.traceBid) bids.push(Number(d.options[i].mode))
    return i
  }
  try {
    for (let i = 0; i < clicks && g.runner.clicks; i++) {
      const options = g['clickActions']('runner')
      const a = startOnRun && !i ? options.find(o => o.kind === 'run' && o.server === site)! :
        options[answer({ side: 'runner', phase: 'action', options })]
      actions.push(a.server ?? a.kind)
      if (!a.exec) break
      play(a.exec(), answer)
    }
  } catch (e) {
    if (!g.winner) throw e
  }
  return { bids, actions }
}

function guarded() {
  const board = remote('project_atlas', true)
  const { g, list, site } = board
  put(g, 'corroder')
  rez(g, 'ice_wall', site)
  list.ice_wall = 1
  g.corp.credits = 6
  return board
}

test('Avoid spending the last click on ice when neither the base trace nor the trash is payable', () => {
  const board = guarded()
  board.g.corp.extraPoints = 0
  const { actions } = attempt(board, 3, 1)
  assert.notEqual(actions[0], board.site)
})

test('Reconsider a defended remote each click without wasting trips on a recurring restriction', () => {
  const prizes = ['priority_requisition', 'napd_contract']
  for (const prize of prizes) {
    const g = fixture('haas_bioroid_engineering_the_future', 'hayley_kaplan_universal_scholar')
    g.turn = 14
    for (const side of ['corp', 'runner'] as const) {
      for (const id of ['project_vitruvius', 'private_security_force']) g.move(add(g, id), 'scored', side)
    }
    const site = rez(g, 'red_herrings', 'new').server!
    rez(g, 'red_herrings', site)
    const ash = rez(g, 'ash_2x3zb9cy', site)
    const agenda = put(g, prize, site)
    agenda.counters.advancement = 3
    for (const id of ['architect', 'wraparound', 'bastion']) rez(g, id, site)
    for (let i = 0; i < 2; i++) rez(g, 'encryption_protocol', 'new')
    put(g, 'bastion', 'hq')
    rez(g, 'architect', 'rd')

    add(g, 'ash_2x3zb9cy', 'discard')
    g.corp.credits = 29
    // The same registration and visible scores leave both prizes possible.
    const list = {
      priority_requisition: 2, napd_contract: 3, project_vitruvius: 2, private_security_force: 2,
      ash_2x3zb9cy: 2, red_herrings: 2, encryption_protocol: 2, architect: 3, wraparound: 3, bastion: 3,
      hedge_fund: 3, adonis_campaign: 3, eve_campaign: 3, wall_of_static: 3, eli_1_0: 3, viktor_1_0: 3, restructure: 3,
    }
    g.corp.deck = []
    const played = [...g.installed('corp'), ...g.corp.discard, ...g.corp.scored, ...g.runner.scored]
    for (const [id, copies] of Object.entries(list)) {
      for (let i = played.filter(p => p.id === id).length; i < copies; i++) add(g, id, 'deck')
    }
    put(g, 'professional_contacts')
    put(g, 'inti')
    put(g, 'cerberus_lady_h1').counters.power = 2

    // Even three income clicks leave only four after Bastion. Trashing
    // Ash costs five and Architect can bring it back. Beating the
    // trace still leaves a bill of at least ten credits for either agenda.
    const { actions } = attempt({ g, site, ash, agenda, list }, 2, 4)
    assert.equal(g.runner.clicks, 0)
    assert.ok(!actions.includes(site), actions.join(', '))
    assert.ok(g.runner.credits > 2)
  }
})

test('Save before crossing known ice when even trashing the access restriction would be unaffordable', () => {
  const board = guarded()
  // Two trips cost one each and the trash costs three. The first
  // credit must come before the first trip. The second can wait.
  const { actions } = attempt(board, 3, 4)
  assert.equal(actions[0], 'credit')
  assert.equal(actions.filter(a => a === board.site).length, 2)
  assert.equal(board.ash.zone, 'discard')
  assert.equal(board.g.winner, 'runner')
})

test('Accept restricted access and return for a paid steal when evading now would strand it', () => {
  const board = remote('napd_contract', false)
  // Already committed to the first run. Evading costs four,
  // but trashing the restriction costs three and leaves the steal fee.
  const { bids, actions } = attempt(board, 7, 2, true)
  assert.deepEqual(bids, [0])
  assert.deepEqual(actions, [board.site, board.site])
  assert.equal(board.ash.zone, 'discard')
  assert.equal(board.g.winner, 'runner')
})

test('Take the route that can steal either hidden agenda to win or prevent the Corp from winning', () => {
  const prizes = ['private_security_force', 'napd_contract']
  for (const canWin of [true, false]) for (const prize of prizes) {
    const board = remote(prize, false)
    board.agenda.counters.advancement = 3
    if (!canWin) board.g.runner.extraPoints = 0
    add(board.g, prizes.find(id => id !== prize)!, 'deck')
    board.list = { hedge_fund: 8, ash_2x3zb9cy: 1, napd_contract: 1, private_security_force: 1 }
    const { bids, actions } = attempt(board, 7, 2, true)
    assert.deepEqual(bids, [0])
    assert.deepEqual(actions, [board.site, board.site])
    assert.ok(board.g.runner.scored.includes(board.agenda))
    if (canWin) assert.equal(board.g.winner, 'runner')
  }
})

test('On the last click win the trace and access the paid agenda before the upgrade in either install order', () => {
  for (const first of [true, false]) {
    const board = remote('napd_contract', first)
    const { bids } = attempt(board, 8, 1)
    assert.deepEqual(bids, [4])
    assert.equal(board.g.winner, 'runner')
    assert.equal(board.ash.zone, 'installed')
  }
})
