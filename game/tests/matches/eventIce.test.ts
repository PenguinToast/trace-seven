import test from 'node:test'
import assert from 'node:assert/strict'
import { add, put, rez } from '../rulings/rigCases.ts'
import { move } from './driver.ts'
import { whenOffered, board, refresh, play, run, either, ask, take, success, denyRez } from './runnerTable.ts'

test('Falsified Credentials must match the card exposed to pay out', () => {
  for (const type of [
    'agenda',
    'asset',
    'event',
    'hardware',
    'ice',
    'identity',
    'operation',
    'program',
    'resource',
    'upgrade',
  ]) {
    const { g, e, balance } = board('falsified_credentials')
    const p = put(g, 'pad_campaign', 'new')
    put(g, 'project_atlas', 'new')
    play(g, e, type, p)
    assert.equal(g.runner.credits, balance + (type === 'asset' ? 5 : 0))
    assert.ok(p.marks.runnerSeen)
    assert.ok(!p.rezzed)
  }
})

test('Rigged Results bypasses the chosen ice only on a wrong guess', () => {
  for (const n of [0, 1, 2])
    for (const correct of either) {
      const { g, e, balance } = board('rigged_results')
      const ice = rez(g, 'ice_wall')
      rez(g, 'ice_wall', 'rd')
      add(g, 'project_atlas')
      play(g, e, n, correct ? n : (n + 1) % 3, whenOffered(ice))
      assert.equal(g.runner.credits, balance - n)
      assert.equal(g.runner.points, correct ? 0 : 2)
    }
})

test('Always Have a Backup Plan bypasses the ice that ended the first run', () => {
  for (const yes of either) {
    const { g, e } = board('always_have_a_backup_plan')
    rez(g, 'ice_wall')
    add(g, 'project_atlas')
    play(g, e, 'hq', ask(yes))
    assert.equal(g.runner.points, yes ? 2 : 0)
    assert.equal(g.runner.clicks, 5)
  }
})

test('Shred requires a real HQ payment to stop the run', () => {
  for (const pay of either) {
    const { g, e } = board('shred')
    const target = put(g, 'project_atlas', 'new')
    const cost = add(g, 'hedge_fund')
    rez(g, 'ice_wall', target.server)
    play(g, e, target.server!, ask(pay))
    assert.equal(cost.zone, pay ? 'discard' : 'hand')
    assert.equal(g.runner.points, pay ? 0 : 2)
  }
})

for (const id of ['inside_job', 'spear_phishing', 's_dobrado', 'feint'])
  test(id + ' bypasses end-the-run ice', () => {
    for (const pay of id === 's_dobrado' ? either : [false]) {
      const { g, e } = board(id)
      add(g, 'project_atlas')
      rez(g, 'ice_wall')
      if (id === 's_dobrado' || id === 'feint') {
        rez(g, 'ice_wall')
        g.move(add(g, 'project_atlas'), 'scored')
        g.move(add(g, 'project_atlas'), 'scored')
      }
      play(g, e, ...(id === 'feint' ? [] : ['hq']), ...(id === 's_dobrado' ? [ask(pay)] : []))
      assert.equal(g.flags.success || 0, id === 's_dobrado' ? Number(pay) : 1)
      assert.equal(g.runner.points, id === 'feint' || (id === 's_dobrado' && !pay) ? 0 : 2)
      assert.equal(g.runner.clicks, 5 - Number(pay))
    }
  })

test('Recon can jack out before resolving the first subroutine', () => {
  for (const yes of either) {
    const { g, e, balance } = board('recon')
    rez(g, 'pop_up_window')
    add(g, 'project_atlas')
    play(g, e, 'hq', ask(yes), whenOffered('pay'))
    assert.equal(g.runner.points, yes ? 0 : 2)
    assert.equal(g.runner.credits, balance - Number(!yes))
  }
})

for (const id of ['kompromat', 'prey'])
  test(id + ' resolves its choice against the ice just passed', () => {
    for (const yes of either) {
      const { g, e } = board(id)
      const a = rez(g, 'pop_up_window')
      put(g, 'ice_wall', 'rd')
      add(g, 'project_atlas')
      play(g, e, 'hq', 'pay', id === 'prey' ? ask(yes) : take(yes, a))
      assert.equal(g.runner.points, 2)
      if (id === 'prey') assert.equal(a.zone, yes ? 'discard' : 'installed')
      else {
        assert.equal(a.rezzed, !yes)
        assert.equal(g.corp.badPub, Number(!yes))
        assert.ok(e.marks.removed)
      }
    }
  })

test('Cyber Threat permits a paid rez instead of running the chosen server', () => {
  for (const server of ['hq', 'rd', 'archives'])
    for (const yes of either) {
      const { g, e } = board('cyber_threat')
      const p = put(g, 'ice_wall', server)
      play(g, e, server, whenOffered(take(yes, p)))
      assert.equal(p.rezzed, yes)
      assert.equal(g.flags['success:' + server] || 0, Number(!yes))
      assert.equal(g.corp.credits, 30 - Number(yes))
    }
})

test('Forged Activation Orders charges the Corp or trashes the selected ice', () => {
  for (const yes of either) {
    const { g, e } = board('forged_activation_orders')
    const a = put(g, 'ice_wall', 'hq'),
      b = put(g, 'ice_wall', 'rd')
    play(g, e, a, ask(yes))
    assert.equal(g.corp.credits, 30 - Number(yes))
    assert.equal(a.zone, yes ? 'installed' : 'discard')
    assert.equal(a.rezzed, yes)
    assert.equal(b.zone, 'installed')
    assert.ok(!b.rezzed)
  }
})

for (const id of [
  'bribery',
  'running_interference',
  'leave_no_trace',
  'tread_lightly',
  'run_amok',
  'reboot_blackmail',
]) {
  test(id + ' resolves the first ice rez and run-end effects', () => {
    const { g, e, balance } = board(id)
    g.corp.badPub = 1
    const p = put(g, 'ice_wall', 'hq')
    play(g, e, ...(id === 'bribery' ? [3] : []), 'hq', 'rez')
    assert.equal(
      g.corp.credits,
      30 - (id === 'bribery' || id === 'tread_lightly' ? 4 : id === 'running_interference' ? 2 : 1),
    )
    assert.equal(g.runner.credits, balance - (id === 'bribery' ? 3 : 0))
    assert.equal(p.zone, id === 'run_amok' ? 'discard' : 'installed')
    if (p.zone === 'installed') assert.equal(p.rezzed, id !== 'leave_no_trace')
    assert.ok(!g.flags.success)
  })
}

for (const id of ['lean_and_mean', 'pushing_the_envelope', 'injection_attack'])
  test(id + ' lets Cleaver break stronger ice before the bonus expires', () => {
    const { g, e, balance } = board(id)
    const p = put(g, 'cleaver')
    put(g, 'unity')
    rez(g, 'wall_of_static')
    add(g, 'project_atlas')
    play(g, e, ...(id === 'injection_attack' ? [p] : []), 'hq', 'break')
    assert.equal(g.runner.points, 2)
    assert.equal(g.runner.credits, balance - 1)
    assert.equal(g.strength(p), p.card.strength)
  })

for (const [id, ice, breaker] of [
  ['knifed', 'ice_wall', 'cleaver'],
  ['spooned', 'enigma', 'torch'],
  ['forked', 'rototurret', 'garrote'],
])
  test(id + ' trashes fully broken ice of the matching subtype', () => {
    const { g, e } = board(id)
    put(g, breaker)
    const p = rez(g, ice)
    add(g, 'project_atlas')
    play(g, e, 'hq', 'dynamic-ability')
    assert.equal(g.runner.points, 2)
    assert.equal(p.zone, 'discard')
  })

test('Drive By exposes an agenda or trashes an asset', () => {
  for (const asset of either) {
    const { g, e } = board('drive_by')
    const p = put(g, asset ? 'pad_campaign' : 'project_atlas', 'new')
    put(g, 'pad_campaign', 'new')
    play(g, e, p)
    assert.equal(p.zone, asset ? 'discard' : 'installed')
    if (!asset) assert.ok(p.marks.runnerSeen)
    assert.equal(g.runner.points, 0)
  }
})

test('Infiltration takes credits or exposes a card without rezzing it', () => {
  for (const yes of either) {
    const { g, e, balance } = board('infiltration')
    const p = put(g, 'ice_wall', 'hq')
    put(g, 'ice_wall', 'rd')
    play(g, e, yes ? 'expose' : 'gain', whenOffered(p))
    assert.equal(g.runner.credits, balance + (yes ? 0 : 2))
    assert.equal(!!p.marks.runnerSeen, yes)
    assert.ok(!p.rezzed)
  }
})

test('Satellite Uplink exposes zero, one or two distinct cards', () => {
  for (const n of [0, 1, 2]) {
    const { g, e } = board('satellite_uplink')
    const targets = ['hq', 'rd', 'archives'].map((s) => put(g, 'ice_wall', s))
    play(g, e, ...targets.slice(0, n), ...(n < 2 ? ['decline'] : []))
    assert.deepEqual(
      targets.map((t) => !!t.marks.runnerSeen),
      [n >= 1, n === 2, false],
    )
  }
})

test('Spot the Prey exposes one root card and can run elsewhere', () => {
  const { g, e } = board('spot_the_prey')
  const p = put(g, 'pad_campaign', 'new')
  put(g, 'pad_campaign', 'new')
  add(g, 'project_atlas')
  play(g, e, p, 'hq')
  assert.ok(p.marks.runnerSeen)
  assert.equal(p.zone, 'installed')
  assert.equal(g.runner.points, 2)
})

test('Careful Planning denies the rez for the run', () => {
  const { g, e } = board('careful_planning')
  const goal = put(g, 'project_atlas', 'new'),
    p = put(g, 'ice_wall', goal.server)
  play(g, e, p)
  move(g, (a) => a.kind === 'run' && a.server === p.server)
  denyRez(g)
  assert.equal(g.runner.points, 2)
})

test('Social Engineering pays only if the chosen ice is rezzed', () => {
  for (const yes of either) {
    const { g, e, balance } = board('social_engineering')
    const ice = put(g, 'ice_wall', 'hq')
    put(g, 'ice_wall', 'rd')
    play(g, e, ice)
    run(g, 'hq', ...(yes ? ['rez'] : []))
    assert.equal(g.runner.credits, balance + Number(yes))
    assert.equal(ice.rezzed, yes)
  }
})

test('Chain Reaction trashes two exact Corp copies and lets the Corp answer', () => {
  const { g, e } = board('chain_reaction')
  const a = put(g, 'ice_wall', 'hq'),
    b = put(g, 'pad_campaign', 'new'),
    c = put(g, 'ice_wall', 'rd')
  const x = put(g, 'unity'),
    y = put(g, 'cleaver')
  success(g)
  play(g, e, b, a, y)
  assert.deepEqual(
    [a, b, c, x, y].map((t) => t.zone),
    ['discard', 'discard', 'installed', 'installed', 'discard'],
  )
})

test('Kraken leaves the choice of ice on each central to the Corp', () => {
  for (const server of ['rd', 'archives', 'hq']) {
    const { g, e } = board('kraken')
    const a = put(g, 'ice_wall', server),
      b = put(g, 'ice_wall', server)
    g.flags.steal = 1
    play(g, e, server, whenOffered(b))
    assert.equal(b.zone, 'discard')
    assert.equal(a.zone, 'installed')
  }
})

for (const id of ['emergency_shutdown', 'brute_force_hack', 'exploit'])
  test(id + ' derezzes only the selected ice', () => {
    for (const yes of id === 'exploit' ? either : [true]) {
      const { g, e, balance } = board(id)
      const a = rez(g, 'ice_wall'),
        b = rez(g, 'wall_of_static')
      success(g)
      play(
        g,
        e,
        ...(id === 'brute_force_hack' ? [3] : []),
        ...(yes ? [b] : []),
        ...(id === 'exploit' ? [whenOffered('decline')] : []),
      )
      assert.equal(b.rezzed, !yes)
      assert.ok(a.rezzed)
      assert.equal(g.runner.credits, balance - (id === 'brute_force_hack' ? 3 : 0))
    }
  })

test('En Passant trashes only one ice passed on the last run', () => {
  const { g, e } = board('en_passant')
  const a = put(g, 'ice_wall', 'hq'),
    b = put(g, 'ice_wall', 'hq')
  refresh(g)
  run(g, 'hq')
  play(g, e, a)
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'installed')
})

test('Reshape swaps the unrezzed pieces across servers', () => {
  const { g, e } = board('reshape')
  const a = put(g, 'ice_wall', 'hq'),
    b = put(g, 'enigma', 'rd')
  put(g, 'ice_wall', 'archives')
  play(g, e, a, b)
  assert.equal(a.server, 'rd')
  assert.equal(b.server, 'hq')
})

test('Tinkering lets a fracter break a code gate', () => {
  const { g, e } = board('tinkering')
  const p = rez(g, 'enigma')
  rez(g, 'ice_wall', 'rd')
  add(g, 'project_atlas')
  put(g, 'cleaver')
  play(g, e, p)
  assert.ok(g.subtype(p, 'sentry'))
  run(g, 'hq', 'dynamic-ability')
  assert.equal(g.runner.points, 2)
})

test('Escher can stop before choosing or swapping, or exchange ice without rezzing', () => {
  for (const n of [0, 1, 2]) {
    const { g, e } = board('escher')
    const a = put(g, 'ice_wall', 'rd'),
      b = rez(g, 'enigma', 'archives')
    add(g, 'project_atlas')
    play(g, e, take(n !== 0, a), whenOffered(take(n !== 1, b), 'decline'))
    assert.equal(g.runner.points, 0)
    assert.equal(a.server, n === 2 ? 'archives' : 'rd')
    assert.equal(b.server, n === 2 ? 'rd' : 'archives')
    assert.ok(b.rezzed && !a.rezzed)
  }
})

test('Prey offers a choice of sacrifices after breaking and passing ice', () => {
  const { g, e } = board('prey')
  const b = put(g, 'cleaver'),
    c = put(g, 'daily_casts')
  const t = rez(g, 'ice_wall')
  play(g, e, 'hq', 'dynamic-ability', 'yes', c)
  assert.equal(t.zone, 'discard')
  assert.equal(c.zone, 'discard')
  assert.equal(b.zone, 'installed')
})

test('Executive Wiretaps reveals the whole hand without stealing agendas', () => {
  const { g, e } = board('executive_wiretaps')
  add(g, 'project_atlas')
  add(g, 'ice_wall')
  play(g, e)
  assert.equal(g.runner.clicks, 4)
  assert.equal(g.corp.hand.length, 2)
  assert.deepEqual(g.project('runner').events!.find((o) => o.kind === 'reveal')?.ids, [
    'ice_wall',
    'project_atlas',
  ])
})
