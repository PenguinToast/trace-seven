import test from 'node:test'
import assert from 'node:assert/strict'
import type { Action } from '../../types.ts'
import { add, put, rez } from '../rulings/rigCases.ts'
import { actions, move } from './driver.ts'
import { whenOffered, board, refresh, play, finish, run, endTurn, either, trash, use } from './runnerTable.ts'

for (const id of ['desperado', 'pan_weave', 'zenit_chip_jz_2mj', 'pennyshaver', 'obelus', 'endurance'])
  test(id + ' pays for successful runs at its printed frequency', () => {
    const { g, e, balance } = board(id)
    const damage = ['pan_weave', 'zenit_chip_jz_2mj'].includes(id)
    if (damage) add(g, 'diesel')
    add(g, 'hedge_fund')
    play(g, e)
    run(g, 'hq')
    run(g, 'hq')
    assert.equal(g.runner.core, Number(id === 'zenit_chip_jz_2mj'))
    assert.equal(g.runner.hand.length, Number(['zenit_chip_jz_2mj', 'obelus'].includes(id)))
    if (id === 'pennyshaver') {
      assert.equal(e.counters.credit, 2)
      finish(g, use(id))
      assert.equal(e.counters.credit, 0)
    }
    if (id === 'endurance') assert.equal(e.counters.power, 4)
    assert.equal(g.corp.credits, 30 - Number(id === 'pan_weave'))
    assert.equal(
      g.runner.credits,
      balance + (id === 'pan_weave' ? 1 : id === 'desperado' ? 2 : id === 'pennyshaver' ? 3 : 0),
    )
  })

test('Wake Implant accumulates on HQ and spends only the chosen amount on R&D', () => {
  for (const n of [0, 1, 2]) {
    const { g, e } = board('wake_implant_v2a_jrj')
    add(g, 'sure_gamble')
    for (let i = 0; i < 4; i++) add(g, 'hostile_takeover', 'deck')
    play(g, e)
    assert.equal(g.runner.hand.length, 0)
    run(g, 'hq')
    run(g, 'hq')
    run(g, 'rd', n)
    assert.equal(g.runner.points, 1 + n)
    assert.equal(e.counters.power, 2 - n)
  }
})

for (const id of ['cyberdelia', 'the_tungsten_tailor'])
  test(id + ' rebates only the first qualifying break', () => {
    const { g, e, balance } = board(id)
    put(g, 'cleaver')
    rez(g, 'ice_wall')
    rez(g, 'ice_wall')
    play(g, e)
    run(g, 'hq', 'dynamic-ability', 'dynamic-ability')
    assert.equal(g.runner.credits, balance - 1)
    assert.ok(g.flags.success)
  })

test('Daredevil draws once even when both protected runs fail', () => {
  const { g, e } = board('daredevil')
  rez(g, 'ice_wall')
  rez(g, 'ice_wall')
  play(g, e)
  run(g, 'hq')
  run(g, 'hq')
  assert.equal(g.runner.hand.length, 2)
  assert.ok(!g.flags.success)
})

for (const id of ['demolisher', 'solidarity_badge'])
  test(id + ' rewards only the first paid trash of the turn', () => {
    const { g, e, balance } = board(id)
    const targets = [put(g, 'pad_campaign', 'new'), put(g, 'pad_campaign', 'new')]
    play(g, e)
    for (const t of targets) run(g, t.server!, trash)
    assert.ok(targets.every((p) => p.zone === 'discard'))
    assert.equal(g.runner.credits, balance - (id === 'demolisher' ? 5 : 8))
    if (id === 'solidarity_badge') assert.equal(e.counters.power, 1)
  })

test('Maw forces a random HQ trash after the first skipped access only', () => {
  const { g, e } = board('maw')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  play(g, e)
  run(g, 'rd')
  run(g, 'rd')
  assert.equal(g.corp.hand.length, 1)
})

test('Two Archives Interfaces can decline one card together without forfeiting either later removal', () => {
  const { g, e } = board('archives_interface')
  g.upgradeMenu('archives', 0)
  put(g, e.id)
  const a = add(g, 'hedge_fund', 'discard'),
    b = add(g, 'ice_wall', 'discard'),
    c = add(g, 'project_atlas', 'discard')
  play(g, e)
  run(g, 'archives', c, 'skip-card', whenOffered(b, 'yes', 'yes'))
  assert.equal(g.runner.points, 2)
  assert.ok(a.marks.removed && b.marks.removed)
})

test('Cataloguer allows another breach this turn for each remaining counter', () => {
  const { g, e } = board('cataloguer')
  for (let i = 0; i < 4; i++) add(g, 'hostile_takeover', 'deck')
  play(g, e)
  assert.ok(!actions(g).some(use(e.id)))
  run(g, 'rd', 'no')
  finish(g, use(e.id))
  assert.equal(e.counters.power, 1)
  finish(g, use(e.id))
  assert.equal(e.zone, 'discard')
  assert.equal(g.runner.points, 3)
  assert.equal(g.runner.clicks, 2)
})

test('Mind’s Eye spends three counters to access R&D without its root', () => {
  const { g, e } = board('minds_eye')
  put(g, 'ash_2x3zb9cy', 'rd')
  add(g, 'project_atlas', 'deck')
  play(g, e)
  e.counters.power = 3
  refresh(g)
  finish(g, use(e.id))
  assert.equal(e.counters.power, 0)
  assert.equal(g.runner.points, 2)
})

test('Flip Switch jacks out while Reflection reveals the HQ card without stealing it', () => {
  const { g, e } = board('flip_switch')
  put(g, 'reflection')
  add(g, 'project_atlas')
  rez(g, 'ice_wall')
  play(g, e)
  run(g, 'hq', use(e.id))
  assert.equal(e.zone, 'discard')
  assert.equal(g.runner.points, 0)
  assert.deepEqual(g.project('runner').events!.find((o) => o.kind === 'reveal')?.ids, ['project_atlas'])
})

test('Virtuoso identifies a mark and grants exactly one extra HQ access', () => {
  for (const server of ['hq', 'rd', 'archives']) {
    const { g, e } = board('virtuoso')
    add(g, 'hostile_takeover', 'deck')
    add(g, 'hostile_takeover')
    add(g, 'hostile_takeover')
    play(g, e)
    endTurn(g)
    endTurn(g)
    const marks = ['hq', 'rd', 'archives'].map((s) => 'mark:' + s)
    assert.equal(marks.filter((k) => g.flags[k]).length, 1)
    for (const k of marks) delete g.flags[k]
    g.flags['mark:' + server] = 1
    run(g, server)
    run(g, server)
    assert.equal(g.runner.points, server === 'hq' ? 3 : 1)
  }
})

test('Dorm Computer prevents tags only during the paid run', () => {
  const { g, e } = board('dorm_computer')
  rez(g, 'data_raven')
  play(g, e)
  finish(g, use(e.id), 'hq', 'take-tag', whenOffered(0, 0))
  assert.equal(e.counters.power, 3)
  assert.equal(g.runner.tags, 0)
  run(g, 'hq', 'take-tag', whenOffered(0, 0))
  assert.equal(g.runner.tags, 1)
})

test('Security Nexus bypasses on a tied trace and allows the steal', () => {
  const { g, e, balance } = board('security_nexus')
  rez(g, 'ice_wall')
  add(g, 'project_atlas')
  play(g, e)
  run(g, 'hq', 'yes', 0, 4)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, balance - 4)
  assert.equal(g.runner.points, 2)
})

test('Spinal Modem suffers core damage only after a successful trace during a run', () => {
  const { g, e } = board('spinal_modem')
  add(g, 'diesel')
  rez(g, 'data_raven')
  play(g, e)
  run(g, 'hq', 'take-tag', 0, 3)
  assert.equal(g.runner.core, 0)
  run(g, 'hq', 'take-tag', whenOffered(0, 0))
  assert.equal(g.runner.core, 1)
})

test('EMP Device permits one ice rez and blocks the next one', () => {
  const { g, e } = board('emp_device')
  const inner = put(g, 'ice_wall', 'hq'),
    outer = put(g, 'pop_up_window', 'hq')
  play(g, e)
  move(g, (a) => a.kind === 'run' && a.server === 'hq')
  while (g.run) {
    const menu = actions(g)
    assert.ok(!menu.some((o) => o.card === inner.uid && o.kind === 'rez'))
    const answer =
      menu.find(use(e.id)) ??
      menu.find((o) => o.kind === 'rez' || o.mode === 'pay') ??
      menu.find((o) => o.kind === 'continue')
    assert.ok(answer)
    move(g, answer)
  }
  assert.equal(e.zone, 'discard')
  assert.equal(outer.rezzed, true)
  assert.equal(inner.rezzed, false)
  assert.ok(g.flags.success)
})

test('Endurance breaks an untyped subroutine without a breaker', () => {
  const { g, e } = board('endurance')
  rez(g, 'ice_wall')
  play(g, e)
  run(g, 'hq', use(e.id))
  assert.equal(e.counters.power, 2)
  assert.ok(g.flags.success)
})

test('Poison Vial can finish breaking a barrier after a conventional break', () => {
  const { g, e } = board('poison_vial')
  const t = put(g, 'corroder')
  rez(g, 'hive')
  play(g, e)
  run(
    g,
    'hq',
    use(t.id),
    use(t.id),
    (o) => o.subIndex === 0,
    use(e.id),
    (o) => o.subIndex === 1,
    (o) => o.subIndex === 2,
    use(e.id),
    (o) => o.subIndex === 3,
    (o) => o.subIndex === 4,
  )
  assert.equal(t.zone, 'installed')
  assert.equal(e.counters.power, 1)
  assert.ok(g.flags.success)
})

for (const id of ['r_d_interface', 'hq_interface', 'docklands_pass', 'the_gauntlet'])
  test(id + ' checks its server and run before granting additional accesses', () => {
    const { g, e } = board(id)
    const hq = id !== 'r_d_interface'
    if (id === 'the_gauntlet') {
      put(g, 'cleaver')
      rez(g, 'ice_wall')
      put(g, 'ice_wall', 'hq')
    }
    for (let n = 0; n < 4; n++) add(g, 'hostile_takeover', hq ? 'hand' : 'deck')
    play(g, e)
    for (let n = 0; n < 2; n++)
      run(g, hq ? 'hq' : 'rd', ...(id === 'the_gauntlet' ? ['dynamic-ability'] : []))
    assert.equal(g.runner.points, id === 'docklands_pass' ? 3 : 4)
  })

test('Mu Safecracker requires two stealth credits for an extra R&D access', () => {
  for (const credits of [1, 2]) {
    const { g, e, balance } = board('mu_safecracker')
    const t = put(g, 'ghost_runner')
    t.counters.credit = credits
    add(g, 'hostile_takeover', 'deck')
    add(g, 'hostile_takeover', 'deck')
    play(g, e)
    run(g, 'rd', ...(credits === 2 ? ['yes'] : []))
    assert.equal(g.runner.points, credits)
    assert.equal(g.runner.credits, balance)
    assert.equal(t.zone, credits === 2 ? 'discard' : 'installed')
  }
})

test('Skulljack reduces a trash payment by one on access', () => {
  const { g, e, balance } = board('skulljack')
  const t = put(g, 'pad_campaign', 'new')
  add(g, 'sure_gamble')
  play(g, e)
  run(g, t.server!, trash)
  assert.equal(g.runner.credits, balance - 3)
  assert.equal(t.zone, 'discard')
})

test('Dorm Computer prevents paying the tag to bypass Authenticator', () => {
  const { g, e } = board('dorm_computer')
  rez(g, 'authenticator')
  add(g, 'project_atlas')
  play(g, e)
  finish(g, use(e.id), 'hq')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.points, 0)
  assert.equal(g.corp.credits, 32)
  run(g, 'hq', 'yes')
  assert.equal(g.runner.points, 2)
  assert.equal(g.runner.tags, 1)
})

test('The Noble Path prohibits paying damage to pass Formicary despite sufficient cards to pay', () => {
  const { g, e } = board('the_noble_path')
  put(g, 'daredevil')
  put(g, 'ice_wall', 'hq')
  rez(g, 'formicary')
  add(g, 'project_atlas')
  play(g, e, 'hq')
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.points, 0)
  run(g, 'hq', 'yes')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.points, 2)
})

test('Carnivore may pay its grip cost under Ansel’s prohibition without trashing the accessed card', () => {
  for (const pay of either) {
    const { g, e } = board('carnivore')
    const a = add(g, 'diesel')
    add(g, 'diesel')
    const target = add(g, 'hedge_fund')
    rez(g, 'ansel_1_0')
    const t = put(g, 'cleaver')
    play(g, e)
    run(
      g,
      'hq',
      (o) => o.kind === 'select' && o.card === t.uid,
      ...(pay ? [(o: Action) => o.accessSource === e.id, a] : ['leave']),
    )
    assert.equal(target.zone, 'hand')
    assert.equal(g.runner.hand.length, pay ? 0 : 2)
  }
})

test('Boomerang warns without ice, then links to precisely the selected copy once ice appears', () => {
  const { g, e } = board('boomerang', 'deck')
  refresh(g)
  move(g, (a) => a.kind === 'draw')
  const offer = () => actions(g).find((o) => o.card === e.uid)
  assert.ok(offer()?.playWarningMessage)
  const ice = put(g, 'ice_wall', 'hq'),
    other = put(g, 'ice_wall', 'rd')
  refresh(g)
  assert.equal(offer()?.playWarningMessage, undefined)
  play(g, e, ice)
  assert.ok(e.marks[ice.uid])
  assert.ok(!e.marks[other.uid])
})

test('Charm Offensive can trash a rezzed copy only if Archives Interface allowed the access', () => {
  for (const remove of either) {
    const { g, e } = board('charm_offensive')
    g.upgradeMenu('charm', 0)
    put(g, 'archives_interface')
    const a = add(g, 'ice_wall', 'discard')
    add(g, 'hedge_fund', 'discard')
    const b = rez(g, 'ice_wall', 'rd')
    play(g, e, a, remove ? 'yes' : 'no', ...(remove ? [] : ['no', b]))
    assert.equal(!!a.marks.removed, remove)
    assert.equal(b.zone, remove ? 'installed' : 'discard')
  }
})

test('Security Chip boosts only the selected breaker or cloud subset, including none', () => {
  for (const selection of [[], [0], [1], [2], [1, 2]]) {
    const { g, e } = board('security_chip')
    const rig = ['corroder', 'gs_striker_m1', 'gs_shrike_m2'].map((id) => put(g, id))
    put(g, 'dyson_mem_chip')
    const base = rig.map((t) => g.strength(t))
    rez(g, 'wall_of_static')
    play(g, e)
    move(g, (a) => a.kind === 'run' && a.server === 'hq')
    move(g, use(e.id))
    for (const i of selection) move(g, (a) => a.card === rig[i].uid)
    if (!selection.length || (selection.length === 1 && selection[0] !== 0))
      move(g, (a) => a.mode === 'decline')
    assert.equal(e.zone, 'discard')
    assert.deepEqual(
      rig.map((t) => g.strength(t)),
      base.map((n, i) => n + Number(selection.includes(i))),
    )
    finish(g)
    assert.deepEqual(
      rig.map((t) => g.strength(t)),
      base,
    )
  }
})
