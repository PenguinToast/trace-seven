import assert from 'node:assert/strict'
import test from 'node:test'
import { actions } from './driver.ts'
import {
  deal,
  until,
  ready,
  installed,
  act,
  pick,
  run,
  optional,
  endRunner,
  remote,
  paid,
  centrals,
  walls,
  rezIce,
} from './resourceBoard.ts'

for (const [id, question] of [
  ['backstitching', 'trash-to-bypass-ice'],
  ['fransofia_ward', 'trash-to-bypass'],
  ['charlatan', 'pay'],
  ['baklan_bochkin', 'power-counters-to-spend'],
])
  test(id + ' can get past the wall or let it stop the run', () => {
    for (const yes of [true, false]) {
      const g = deal([id], [], {
        servers: walls,
        corp: { credits: 20, readyIce: id === 'charlatan' ? 'rd' : undefined },
      })
      ready(g)
      if (id === 'charlatan') {
        act(g, id)
        pick(g, id + '/run-server', a => a.label === 'R&D')
      } else {
        run(g, id === 'backstitching' ? centrals.find(server => g.flags['mark:' + server])! : 'rd')
        rezIce(g)
      }
      if (id === 'baklan_bochkin') paid(g, id)
      pick(g, id + '/' + question, id === 'baklan_bochkin' ? (yes ? '#positive' : '#zero') : yes ? 'yes' : 'no')
      ready(g)
      assert.equal(!!g.flags.success, yes)
      assert.equal(g.runner.tags, Number(id === 'baklan_bochkin'))
      assert.equal(g.runner.credits, id === 'charlatan' && yes ? 19 : 20)
      assert.equal(!!installed(g, id), id === 'charlatan' || (!yes && id !== 'baklan_bochkin'))
    }
  })

test('Bankhar replaces the chosen server’s end the run with net damage', () => {
  for (const server of [...centrals, 'remote1', 'decline']) {
    const id = 'tsakhia_bankhar_gantulga',
      site = server === 'decline' ? 'hq' : server
    const g = deal([id], [], {
      servers: [...walls, { ...remote.servers[0], ice: ['ice_wall'] }],
      corp: { readyIce: site },
    })
    pick(g, id + '/server-to-replace-subroutines', server)
    run(g, site)
    ready(g)
    assert.equal(!!g.flags.success, server !== 'decline')
    assert.equal(g.runner.hand.length, server === 'decline' ? 5 : 4)
  }
})

test('Hunting Grounds prevents just the encounter ability on Tollbooth', () => {
  for (const answer of optional) {
    const g = deal(['hunting_grounds'], [], { servers: [{ id: 'rd', ice: ['tollbooth'] }], corp: { readyIce: 'rd' } })
    run(g, 'rd')
    pick(g, 'hunting_grounds/prevent-encounter', answer)
    ready(g)
    assert.equal(g.runner.credits, answer === 'yes' ? 20 : 17)
    assert.ok(!g.flags.success)
  }
})

test('Slipstream can transfer from R&D to another central and then jack out', () => {
  for (const path of ['rd', 'hq', 'jack-out']) {
    const g = deal(['slipstream'], [], {
      servers: [{ id: 'rd', ice: ['neural_katana'] }, walls[0]],
      corp: { readyIce: 'rd' },
    })
    run(g, 'rd')
    pick(g, 'slipstream/redirect', path === 'rd' ? 'decline' : '#target')
    assert.equal(!!installed(g, 'slipstream'), path === 'rd')
    if (path !== 'rd') pick(g, 'slipstream/jack-out', path === 'hq' ? 'no' : 'yes')
    ready(g)
    assert.equal(!!g.flags['success:rd'], path === 'rd')
    assert.equal(!!g.flags['success:hq'], path === 'hq')
    assert.equal(g.runner.hand.length, 2)
  }
})

test('An Underdome run with a newly rezzed wall earns a draw or removes a tag', () => {
  for (const answer of ['draw', 'remove-tag']) {
    const g = deal(['underdome_irregulars'], ['jarogniew_mercs'], { servers: walls })
    act(g, 'jarogniew_mercs', 'play')
    run(g, 'hq')
    rezIce(g)
    endRunner(g)
    pick(g, 'underdome_irregulars/draw-or-remove-tag', answer)
    assert.equal(g.runner.tags, Number(answer === 'draw'))
    assert.equal(g.runner.hand.length, answer === 'draw' ? 6 : 4)
  }
})

for (const id of ['dean_lister', 'the_helpful_ai'])
  test(id + ' buffs only the selected breaker and expires at the printed boundary', () => {
    const g = deal([id, 'cleaver', 'unity'], [], { servers: walls, corp: { readyIce: 'rd' } })
    const a = installed(g, 'cleaver'),
      b = installed(g, 'unity')
    const first = g.strength(a),
      second = g.strength(b)
    run(g, 'rd')
    paid(g, id)
    pick(g, id + '/breaker', x => x.card === a.uid)
    assert.equal(g.strength(a), first + (id === 'dean_lister' ? 5 : 2))
    assert.equal(g.strength(b), second)
    ready(g)
    assert.equal(g.strength(a), first + (id === 'dean_lister' ? 0 : 2))
    endRunner(g)
    ready(g)
    assert.equal(g.strength(a), first)
  })

test('Ghost Runner can pay Tollbooth’s tax and trigger Net Mercur even on failure', () => {
  for (const answer of ['credit', 'draw']) {
    const g = deal(['net_mercur'], ['ghost_runner'], {
      servers: [{ id: 'rd', ice: ['tollbooth'] }],
      corp: { readyIce: 'rd' },
      runner: { credits: 1 },
    })
    act(g, 'ghost_runner', 'play')
    run(g, 'rd')
    pick(g, 'net_mercur/reward', answer)
    ready(g)
    assert.equal(g.runner.credits, 0)
    assert.ok(!installed(g, 'ghost_runner'))
    assert.equal(g.runner.hand.length, answer === 'draw' ? 5 : 4)
    assert.equal(installed(g, 'net_mercur').counters.credit || 0, Number(answer === 'credit'))
  }
})

test('A successful HQ run unlocks Maxwell James to derez one remote barrier', () => {
  const id = 'maxwell_james'
  const g = deal([id, 'keros_mcintyre'], [], {
    servers: [{ id: 'remote1', ice: ['ice_wall', 'ice_wall'] }],
    corp: { readyIce: 'remote1' },
  })
  const [a, b] = g.servers.find(s => s.id === 'remote1')!.ice
  run(g, 'hq')
  paid(g, id)
  pick(g, id + '/ice', x => x.card === a.uid)
  ready(g)
  assert.equal(g.runner.credits, 22)
  assert.ok(!a.rezzed && b.rezzed)
  assert.ok(!installed(g, id))
})

test('Kongamato and Gbahali can break opposite ends of an altered ice', () => {
  const g = deal(['stick_and_poke', 'kongamato', 'gbahali'], [], { servers: walls, corp: { readyIce: 'hq' } })
  run(g, 'hq')
  paid(g, 'kongamato')
  assert.deepEqual(
    g.run!.subs.map(s => !!s.broken),
    [true, false],
  )
  paid(g, 'gbahali')
  ready(g)
  assert.ok(g.flags.success)
  assert.equal(g.runner.discard.length, 2)
})

for (const id of ['logic_bomb', 'always_be_running', 'ddos'])
  test(id + ' trades its printed cost for safe passage on HQ', () => {
    const g = deal([id], [], { servers: walls, corp: { readyIce: id === 'ddos' ? undefined : 'hq' } })
    if (id === 'ddos') act(g, id)
    run(g, 'hq')
    if (id !== 'ddos') paid(g, id)
    until(g, () => {
      if (id === 'ddos') assert.ok(!actions(g).some(a => a.kind === 'rez'))
      return !!g.flags.success
    })
    assert.equal(g.runner.clicks, id === 'logic_bomb' ? 0 : id === 'ddos' ? 3 : 1)
  })

test('The Crew reduces the encountered ice and then trashes it instead of breaking', () => {
  const g = deal(['arruaceiras_crew'], [], { servers: walls, corp: { readyIce: 'hq' } })
  run(g, 'hq')
  paid(g, 'arruaceiras_crew')
  const wall = g.run!.ice!
  assert.ok(g.strength(wall) <= 0)
  paid(g, 'arruaceiras_crew')
  ready(g)
  assert.equal(g.runner.credits, 18)
  assert.equal(g.runner.tags, 1)
  assert.equal(wall.zone, 'discard')
  assert.ok(g.flags.success)
})

test('Masanori distinguishes the failed facecheck from the next successful run', () => {
  const g = deal(['john_masanori', 'compromised_employee', 'ice_analyzer', 'the_turning_wheel'], [], { servers: walls })
  run(g, 'rd')
  rezIce(g)
  ready(g)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 21)
  assert.equal(installed(g, 'ice_analyzer').counters.credit, 1)
  assert.equal(installed(g, 'the_turning_wheel').counters.power, 1)
  run(g, 'hq')
  ready(g)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(installed(g, 'the_turning_wheel').counters.power, 2)
})
