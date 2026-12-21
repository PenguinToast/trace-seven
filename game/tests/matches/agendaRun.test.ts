import test from 'node:test'
import assert from 'node:assert/strict'
import { board, install, scored as held, start } from '../rulings/legacyBoardHelpers.ts'
import { runner, choose, root, hq, bank, grip, scored, proceed, run, observer, endTurn, until, duringRun } from './agenda.ts'

test('Run initiation income can draw, pay out, or decline', () => {
  for (const n of [0, 1, 2]) {
    const g = choose(run(observer('advanced_concept_hopper'), 'rd'), n)
    assert.equal(hq(g), n === 0 ? 4 : 3)
    assert.equal(bank(g), n === 1 ? 21 : 20)
  }
})
test('Run triggers derez, move advancement, or place a new counter', () => {
  for (const yes of [false, true]) {
    const stegodon = run(observer('stegodon_mk_iv'), 'rd')
    choose(stegodon, yes ? 'ice_wall' : 'decline')
    assert.equal(root(stegodon, 'ice_wall').rezzed, !yes)
    assert.equal(bank(stegodon), yes ? 21 : 20)
    const adaptive = run(observer('reboot_adaptive_netbranes'), 'rd')
    if (yes) {
      choose(adaptive, 'ice_wall')
      assert.equal(adaptive.actingSeat, 'corp')
      choose(adaptive, 'pad_campaign')
    } else choose(adaptive, 'decline')
    assert.equal(root(adaptive, 'pad_campaign').counters.advancement || 0, Number(yes))
    assert.equal(root(adaptive, 'ice_wall').counters.advancement || 0, Number(!yes))
    assert.equal(adaptive.actingSeat, 'runner')
    const puppet = run(observer('puppet_master'), 'rd')
    choose(puppet, yes ? 'ice_wall' : 'decline')
    assert.equal(root(puppet, 'ice_wall').counters.advancement, yes ? 2 : 1)
  }
})

test('Sisyphus can charge credits or trash from HQ to repeat the same sentry once', () => {
  for (const cost of ['decline', 'pay', 'trash']) {
    const g = observer('sisyphus_protocol', {
      runner: { ...runner, hand: Array(7).fill('sure_gamble') },
      servers: [{ id: 'rd', ice: ['neural_katana'] }],
    })
    choose(run(g, 'rd'), cost)
    if (cost === 'trash') {
      assert.equal(g.actingSeat, 'corp')
      assert.equal(g.project('corp').actions.filter(a => a.pickPurpose === 'trash').length, hq(g))
      choose(g, 'pad_campaign')
    }
    proceed(g)
    assert.equal(grip(g), cost === 'decline' ? 4 : 1)
    assert.equal(bank(g), cost === 'pay' ? 19 : 20)
    assert.equal(hq(g), cost === 'trash' ? 2 : 3)
  }
})

test('Lightning Laboratory may decline singly or jointly, or rez fewer than two and derez other ice later', () => {
  const id = 'lightning_laboratory'
  for (const copies of [1, 2]) {
    const g = board()
    g.goal = 7
    install(g, 'ice_wall', 'hq')
    for (let n = 0; n < copies; n++) held(g, id, 1)
    start(g)
    choose(run(g, 'hq'), copies === 1 ? false : 'skip-window')
    assert.ok(g.corp.scored.every(t => t.counters.agenda === 1))
    assert.equal(root(g, 'ice_wall').rezzed, false)
  }
  const g = observer(id, { servers: [{ id: 'rd', ice: [
    { id: 'fire_wall', rezzed: false }, { id: 'eli_1_0', rezzed: false }, 'palisade', 'ice_wall',
  ] }] })
  g.corp.scored[0].counters.agenda = 1
  choose(run(g, 'rd'), true)
  assert.equal(g.corp.scored[0].counters.agenda, 0)
  choose(g, 'fire_wall')
  if (g.decisionState().choice.choose === 'rez-ice') choose(g, 'decline')
  proceed(g)
  assert.equal(root(g, 'fire_wall').rezzed, true)
  assert.equal(root(g, 'eli_1_0').rezzed, false)
  choose(endTurn(g), 'palisade', 'ice_wall')
  assert.equal(root(g, 'palisade').rezzed, false)
  assert.equal(root(g, 'ice_wall').rezzed, false)
  assert.equal(root(g, 'fire_wall').rezzed, true)
})

test('Project Kusanagi grants a real extra net damage subroutine on the selected ice', () => {
  const g = choose(duringRun('project_kusanagi'), 'neural_katana')
  until(g, a => a.kind === 'jack-out')
  assert.equal(grip(g), 2)
  assert.equal(g.corp.scored[0].counters.agenda, 0)
})
test('The Runner can jack out after Project Yagi-Uda replaces the outer ice', () => {
  const g = choose(duringRun('project_yagi_uda'), 'neural_katana', 'enigma', true)
  assert.ok(!g.run)
  assert.ok(g.corp.hand.some(p => p.id === 'neural_katana'))
  assert.equal(root(g, 'enigma').server, 'rd')
  assert.equal(grip(g), 6)
})
test('Jacking out under Armored Servers trashes an additional grip card', () => {
  const g = duringRun('armored_servers')
  until(g, a => a.kind === 'jack-out')
  choose(g, 'sure_gamble')
  assert.equal(grip(g), 2)
  assert.ok(!g.run)
})
test('Labyrinthine Servers can prevent a jack-out or let the Runner leave', () => {
  for (const yes of [false, true]) {
    const g = duringRun('labyrinthine_servers')
    until(g, a => a.kind === 'jack-out')
    choose(g, yes)
    assert.equal(g.corp.scored[0].counters.power, yes ? 0 : 1)
    assert.equal(!!g.run, yes)
  }
})

test('Paid agendas can redirect a run, end it, prevent its success or deal damage', () => {
  const redirection = duringRun('proprionegation')
  assert.equal(redirection.run!.server, 'archives')
  assert.ok(!duringRun('nisei_mk_ii').run)
  assert.equal(duringRun('transport_monopoly').run!.flags.noSuccess, 1)
  assert.equal(grip(duringRun('house_of_knives')), 5)
  const lost = duringRun('false_lead')
  assert.equal(lost.runner.clicks, 0)
  assert.equal(scored(lost), 0)
})
test('Wotan attaches an extra end-the-run subroutine to the approached bioroid', () => {
  for (const id of ['project_wotan', 'reboot_project_wotan']) {
    const g = observer(id, { servers: [{ id: 'rd', ice: ['eli_1_0'] }] })
    g.corp.scored[0].counters.agenda = 1
    g.apply('corp', 'stop/approach-ice/always')
    choose(g, a => a.kind === 'run' && a.server === 'rd')
    until(g, a => a.card === g.corp.scored[0].uid)
    assert.equal(g.run!.gainedSubs![root(g, 'eli_1_0').uid].length, 1)
    assert.equal(g.corp.scored[0].counters.agenda, 0)
  }
})
test('Jack-out observers trigger only if the Runner leaves', () => {
  for (const id of ['ancestral_imager', 'reboot_ancestral_imager']) {
    const g = observer(id, { servers: [{ id: 'rd', ice: ['ice_wall', 'neural_katana'] }] })
    choose(g, a => a.kind === 'run' && a.server === 'rd')
    until(g, a => a.kind === 'jack-out')
    assert.equal(grip(g), id.startsWith('reboot') ? 0 : 1)
    assert.ok(!g.run)
  }
})

test('Armored Servers also charges a grip card before breaking a subroutine', () => {
  const g = duringRun('armored_servers')
  until(g, a => a.id === 'corroder' && !!a.breakCount)
  choose(g, 'sure_gamble')
  assert.equal(grip(g), 2)
  assert.ok(g.run!.subs[0].broken)
})
