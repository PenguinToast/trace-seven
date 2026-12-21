import test from 'node:test'
import assert from 'node:assert/strict'
import { choiceValue } from '../../engine/api.ts'
import { add, put, rez } from '../rulings/rigCases.ts'
import { actions, move } from './driver.ts'
import {
  whenOffered,
  board,
  refresh,
  play,
  run,
  endTurn,
  either,
  ask,
  take,
  success,
  trash,
  denyRez,
} from './runnerTable.ts'

for (const id of ['data_breach', 'mobius'])
  test(id + ' offers a second run without spending a click', () => {
    for (const yes of either) {
      const { g, e, balance } = board(id)
      add(g, 'project_atlas', 'deck')
      add(g, 'project_atlas', 'deck')
      play(g, e, ask(yes))
      assert.equal(g.runner.points, yes ? 4 : 2)
      assert.equal(g.runner.clicks, 5)
      assert.equal(g.runner.credits, balance + (yes && id === 'mobius' ? 4 : 0))
    }
  })

test('Direct Access can shuffle itself after a successful run', () => {
  for (const yes of either) {
    const { g, e } = board('direct_access')
    add(g, 'project_atlas')
    play(g, e, 'hq', ask(yes))
    assert.equal(g.runner.points, 2)
    assert.equal(e.zone, yes ? 'deck' : 'discard')
  }
})

for (const id of [
  'bravado',
  'high_stakes_job',
  'blackmail',
  'dirty_laundry',
  'early_bird',
  'reboot_futureproofing',
  'clean_getaway',
])
  test(id + ' rewards the run through unrezzed ice', () => {
    const { g, e, balance } = board(id)
    g.corp.badPub = 1
    put(g, 'ice_wall', 'hq')
    put(g, 'ice_wall', 'rd')
    add(g, 'project_atlas')
    if (id === 'blackmail') {
      refresh(g)
      move(g, (a) => a.kind === 'play' && a.card === e.uid)
      move(g, g.wireKey(g['current'].options.findIndex((o) => o[choiceValue] === 'hq')))
      denyRez(g)
    } else play(g, e, 'hq')
    assert.equal(g.runner.points, 2)
    const gain: Record<string, number> = {
      bravado: 7,
      high_stakes_job: 12,
      dirty_laundry: 5,
      clean_getaway: 6,
    }
    assert.equal(g.runner.credits, balance + (gain[id] ?? 0))
    assert.equal(g.runner.clicks, id === 'early_bird' ? 6 : 5)
    if (id === 'reboot_futureproofing') {
      assert.equal(e.zone, 'installed')
      assert.equal(e.counters.credit, 7)
    }
  })

test('Bravado on an empty board pays nothing without a run', () => {
  const { g, e, balance } = board('bravado')
  play(g, e)
  assert.equal(g.runner.credits, balance)
  assert.ok(!g.flags.success)
})

test('Bravado skips a remote that Front Company forbids', () => {
  const { g, e, balance } = board('bravado')
  g.active = 'corp'
  rez(g, 'front_company', 'new')
  g.active = 'runner'
  const goal = put(g, 'project_atlas', 'new')
  put(g, 'ice_wall', goal.server)
  play(g, e, 'skip')
  assert.equal(g.runner.credits, balance)
  assert.ok(!g.flags.runs)
  assert.equal(goal.zone, 'installed')
})

test('Marathon refunds the card and click but locks the attacked server on success', () => {
  for (const yes of either) {
    const { g, e } = board('marathon')
    const site = put(g, 'project_atlas', 'new').server!
    put(g, 'project_atlas', 'new')
    if (yes) put(g, 'ice_wall', site)
    else rez(g, 'ice_wall', site)
    play(g, e, site)
    assert.equal(g.runner.clicks, 5 + Number(yes))
    assert.equal(e.zone, yes ? 'hand' : 'discard')
    assert.equal(g.runner.points, yes ? 2 : 0)
    assert.ok(!actions(g).some((a) => a.kind === 'run' && a.server === site))
  }
})

test('Mad Dash scores itself only on a steal and otherwise deals meat damage', () => {
  for (const yes of either) {
    const { g, e } = board('mad_dash')
    const p = add(g, 'diesel')
    if (yes) add(g, 'project_atlas')
    play(g, e, 'hq')
    assert.equal(p.zone, yes ? 'hand' : 'discard')
    assert.equal(g.runner.points, yes ? 3 : 0)
    assert.equal(e.zone, yes ? 'scored' : 'discard')
  }
})

test('Bahia Bands resolves chosen modes in order, including installing a newly drawn card', () => {
  for (const earn of either) {
    const { g, e, balance } = board('bahia_bands')
    g.runner.tags = 1
    const p = add(g, 'cleaver', 'deck')
    add(g, 'torch', 'deck')
    const t = put(g, 'pad_campaign', 'new')
    const modes = earn
      ? ['get-4-credits-for-trashing', 'remove-1-tag']
      : ['draw-2-cards', 'install-at-a-1-credit-discount']
    play(g, e, t.server!, ...modes, whenOffered(p, trash))
    assert.equal(t.zone, 'discard')
    assert.equal(p.zone, earn ? 'deck' : 'installed')
    assert.equal(g.runner.hand.length, earn ? 0 : 1)
    assert.equal(g.runner.tags, earn ? 0 : 1)
    assert.equal(g.runner.credits, balance - (earn ? 0 : 6))
  }
})

test('Into the Depths allows three different rewards after passing three ice', () => {
  for (const yes of either) {
    const { g, e, balance } = board('into_the_depths')
    const t = put(g, 'revolver'),
      p = add(g, 'cleaver', 'deck')
    for (let n = 0; n < 3; n++) put(g, 'ice_wall', 'hq')
    play(
      g,
      e,
      'hq',
      'install-a-program-from-the-stack',
      take(yes, p),
      yes ? 'charge-an-installed-card' : 'gain-4-credits',
    )
    assert.equal(t.counters.power, 7)
    assert.equal(g.runner.credits, balance + (yes ? 1 : 4))
    assert.equal(p.zone, yes ? 'installed' : 'deck')
  }
})

test('Cold Read spends hosted money then trashes one of the programs actually used', () => {
  const { g, e, balance } = board('cold_read')
  const a = put(g, 'cleaver'),
    b = put(g, 'torch')
  rez(g, 'ice_wall')
  rez(g, 'enigma')
  add(g, 'project_atlas')
  play(g, e, 'hq', 'dynamic-ability', 'dynamic-ability', (o) => o.kind === 'select' && o.card === a.uid)
  assert.equal(g.runner.credits, balance)
  assert.equal(g.runner.points, 2)
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'installed')
})

test('Stimhack spends temporary credits and still deals core damage', () => {
  const { g, e, balance } = board('stimhack')
  const p = add(g, 'diesel')
  put(g, 'cleaver')
  rez(g, 'ice_wall')
  add(g, 'project_atlas')
  play(g, e, 'hq', 'dynamic-ability')
  assert.equal(g.runner.credits, balance)
  assert.equal(g.runner.points, 2)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.core, 1)
})

test('The Noble Path survives damage with an empty grip', () => {
  const { g, e } = board('the_noble_path')
  add(g, 'diesel')
  rez(g, 'neural_katana')
  add(g, 'project_atlas')
  play(g, e, 'hq')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.points, 2)
})

test('Leverage prevents real damage unless the Corp takes two bad publicity', () => {
  for (const yes of either) {
    const { g, e } = board('leverage')
    for (let i = 0; i < 4; i++) add(g, 'diesel')
    rez(g, 'neural_katana')
    success(g)
    play(g, e, ask(yes))
    run(g, 'hq')
    assert.equal(g.runner.hand.length, yes ? 1 : 4)
    assert.equal(g.corp.badPub, yes ? 2 : 0)
  }
})

test('On the Lam prevents some or all of the damage, or stays hosted if unused', () => {
  for (const n of [0, 2, 3]) {
    const { g, e } = board('on_the_lam')
    const a = put(g, 'daily_casts')
    put(g, 'daily_casts')
    for (let i = 0; i < 3; i++) add(g, 'diesel')
    rez(g, 'neural_katana')
    play(g, e, a)
    assert.equal(e.host, a)
    run(g, 'hq', n)
    assert.equal(g.runner.hand.length, n)
    if (n) assert.equal(e.zone, 'discard')
    else assert.equal(e.host, a)
  }
})

test('Out of the Ashes can run again from the heap at the start of the next turn', () => {
  for (const yes of either) {
    const { g, e } = board('out_of_the_ashes')
    add(g, 'project_atlas', 'deck')
    play(g, e, 'archives')
    endTurn(g)
    endTurn(g, ask(yes), whenOffered('hq'))
    assert.equal(g.runner.points, yes ? 2 : 0)
    assert.equal(!!e.marks.removed, yes)
    assert.equal(g.runner.clicks, 4)
  }
})

for (const [id, server, access] of [
  ['the_makers_eye', 'rd', 3],
  ['finality', 'rd', 4],
  ['deep_data_mining', 'rd', 5],
  ['legwork', 'hq', 3],
  ['tailgate', 'hq', 3],
  ['joy_ride', 'rd', 1],
  ['hot_pursuit', 'hq', 1],
  ['transfer_of_wealth', 'hq', 1],
] as const)
  test(id + ' rewards success only and pays up front', () => {
    for (const stop of either) {
      const { g, e, balance } = board(id)
      if (id === 'finality') add(g, 'diesel')
      if (id === 'transfer_of_wealth') g.corp.credits = 1
      for (let n = 0; n < 6; n++) add(g, 'hostile_takeover', server === 'rd' ? 'deck' : 'hand')
      if (stop) rez(g, 'ice_wall', server)
      else put(g, 'ice_wall', server)
      play(g, e)
      assert.equal(g.runner.points, stop ? 0 : access)
      assert.equal(g.runner.tags, Number(!stop && ['hot_pursuit', 'transfer_of_wealth'].includes(id)))
      const gain = id === 'hot_pursuit' ? 9 : id === 'transfer_of_wealth' ? 2 : 0
      assert.equal(g.runner.credits, balance + Number(id === 'tailgate') + (stop ? 0 : gain))
      if (id === 'transfer_of_wealth') assert.equal(g.corp.credits, Number(stop))
      assert.equal(g.runner.hand.length, !stop && id === 'joy_ride' ? 5 : 0)
      assert.equal(g.runner.core, Number(id === 'finality'))
    }
  })

for (const id of ['overclock', 'concerto'])
  test(id + ' spends hosted credits on a paid trash without keeping change', () => {
    const { g, e, balance } = board(id)
    const p = put(g, 'pad_campaign', 'new'),
      q = add(g, 'cleaver', 'deck')
    play(g, e, p.server!, trash)
    assert.equal(p.zone, 'discard')
    assert.equal(q.zone, id === 'concerto' ? 'hand' : 'deck')
    assert.equal(g.runner.credits, balance - Number(id === 'concerto'))
  })

test('By Popular Demand runs four times and passes the turn', () => {
  const { g, e } = board('reboot_by_popular_demand')
  for (let i = 0; i < 4; i++) add(g, 'hostile_takeover')
  play(g, e, 'hq', 'hq', 'hq', 'hq')
  assert.equal(g.runner.points, 4)
  assert.equal(g.active, 'corp')
})

test('Raindrops Cut Stone counts only resolved subroutines including the end-the-run', () => {
  for (const pay of either) {
    const { g, e, balance } = board('raindrops_cut_stone')
    put(g, 'cleaver')
    rez(g, 'ice_wall')
    add(g, 'project_atlas')
    play(g, e, 'hq', ...(pay ? ['dynamic-ability'] : []))
    assert.equal(g.runner.hand.length, pay ? 0 : 1)
    assert.equal(g.runner.credits, balance + 3 - Number(pay))
    assert.equal(g.runner.points, pay ? 2 : 0)
  }
})

test('Maintenance Access avoids the HQ ice and never breaches Archives', () => {
  const { g, e } = board('maintenance_access')
  const a = add(g, 'project_atlas', 'discard'),
    b = add(g, 'project_atlas')
  rez(g, 'ice_wall')
  play(g, e)
  assert.equal(g.runner.clicks, 4)
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'scored')
})

test('Trick Shot allows a remote run after success or failure, carrying over its credits', () => {
  for (const stop of either)
    for (const again of either) {
      const { g, e, balance } = board('trick_shot')
      if (stop) rez(g, 'ice_wall', 'rd')
      add(g, 'project_atlas', 'deck')
      add(g, 'project_atlas', 'deck')
      const t = put(g, 'pad_campaign', 'new')
      play(g, e, ...(again ? ['yes', trash] : ['no']))
      assert.equal(g.runner.points, stop ? 0 : 4)
      assert.equal(t.zone, again ? 'discard' : 'installed')
      assert.equal(g.runner.credits, balance)
    }
})

test('Aircheck can fund the second run only after a successful central run', () => {
  for (const route of ['failed', 'no', 'yes']) {
    const { g, e, balance } = board('aircheck')
    const t = put(g, 'pad_campaign', 'new')
    if (route === 'failed') rez(g, 'ice_wall')
    play(g, e, 'hq', ...(route === 'yes' ? [route, trash] : route === 'no' ? [route] : []))
    assert.equal(g.runner.credits, balance)
    assert.equal(t.zone, route === 'yes' ? 'discard' : 'installed')
  }
})

test('On the Lam can stop the Account Siphon tags while keeping its payout', () => {
  for (const n of [0, 1, 2]) {
    const { g, e, balance } = board('on_the_lam')
    const p = add(g, 'account_siphon'),
      t = put(g, 'daily_casts')
    play(g, e)
    play(g, p, 5, n)
    assert.equal(g.runner.credits, balance + 10)
    assert.equal(g.runner.tags, 2 - n)
    if (n) assert.equal(e.zone, 'discard')
    else assert.equal(e.host, t)
  }
})

test('Into the Depths grants only the selected reward after passing one ice', () => {
  for (const mode of ['gain-4-credits', 'charge-an-installed-card', 'install-a-program-from-the-stack']) {
    const { g, e, balance } = board('into_the_depths')
    const t = put(g, 'revolver'),
      b = add(g, 'cleaver', 'deck')
    put(g, 'ice_wall', 'hq')
    const install = mode === 'install-a-program-from-the-stack'
    play(g, e, 'hq', mode, whenOffered(b))
    assert.equal(t.counters.power, mode === 'charge-an-installed-card' ? 7 : 6)
    assert.equal(g.runner.credits, balance + (install ? -3 : mode === 'gain-4-credits' ? 4 : 0))
    assert.equal(b.zone, install ? 'installed' : 'deck')
  }
})
