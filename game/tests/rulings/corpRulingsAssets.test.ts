import test from 'node:test'
import assert from 'node:assert/strict'
import {
  fixture,
  standIn,
  add,
  exercise,
  install,
  activate,
  run,
  identity,
  live,
  idx,
  pick,
  pass,
  use,
  step,
  start,
  agenda,
} from './corpRulingsHelpers.ts'
import { registry } from '../../registry.ts'
import type { Decision, Piece } from '../../engine/api.ts'

test('NRDB 384 385 · Calvin and Nanoetching pay only from an active installed copy', () => {
  for (const id of ['calvin_b4l3y', 'nanoetching_matrix'])
    for (const zone of ['hq', 'down', 'up']) {
      const g = fixture(),
        t = zone === 'hq' ? add(g, id) : install(g, id, 'new')
      if (zone === 'up') activate(g, t)
      const cards = g.corp.deck.length,
        pool = g.corp.credits
      exercise(g.trashMany([t], 'runner', 'faceup'))
      assert.equal(cards - g.corp.deck.length, zone === 'up' && id.startsWith('calvin') ? 2 : 0)
      assert.equal(g.corp.credits - pool, zone === 'up' && id.startsWith('nano') ? 2 : 0)
    }
})
test('NRDB 389 · game-rule trashes, including a lost host, do not power Storgotic (fixture)', () => {
  const g = fixture(),
    s = live(g, 'storgotic_resonator')
  identity(g, 'rene_loup_arcemont_party_animal')
  const host = install(g, 'unity'),
    child = install(g, 'cleaver')
  child.host = host
  exercise(g.trashMany([host], 'corp'))
  exercise(g.trashMany([add(g, 'moshing')], 'game'))
  assert.equal(child.zone, 'discard')
  assert.ok(!s.counters.power)
})
test('NRDB 426 · Vaporframe can overwrite itself by click but its trash trigger cannot replace itself', () => {
  for (const byClick of [true, false]) {
    const g = fixture(),
      v = live(g, 'vaporframe_fabricator'),
      q = add(g, 'nico_campaign')
    g.corp.clicks = 1
    install(g, 'palisade', v.server)
    const select = (d: Decision) => pick(d, q, 'Server 1', 'Decline')
    if (byClick) use(g, v, select)
    else exercise(g.trashMany([v], 'runner'), select)
    assert.equal(q.zone, 'installed')
    assert.equal(q.server === v.server, byClick)
  }
})
test('NRDB 432 · active player prevents first and an irrelevant net prevention does not trigger (fixture)', () => {
  for (const active of ['corp', 'runner'] as const) {
    const g = fixture(),
      p = live(g, 'prana_condenser'),
      shield = install(g, 'airbladex_jsrf_ed')
    g.active = active
    run(g)
    const grip = g.runner.hand.slice()
    exercise(g.damage(1), (d) => {
      assert.equal(d.side, active)
      return active === 'runner' ? 1 : 0
    })
    assert.deepEqual(g.runner.hand, grip)
    assert.equal(shield.counters.power, active === 'runner' ? 2 : 3)
    assert.equal(p.counters.power ?? 0, active === 'corp' ? 1 : 0)
  }
})
test('NRDB 446 · Wall to Wall chooses distinct modes sequentially and keeps resolving in HQ', () => {
  const g = fixture(),
    p = live(g, 'wall_to_wall'),
    hand = g.corp.hand.length,
    pool = g.corp.credits
  let n = 0
  exercise(g.emit('turnStart'), (d) => {
    const option = (mode: string) => d.options.findIndex(o => o.mode === mode)
    if (!n++) return option('return')
    assert.equal(p.zone, 'hand')
    assert.equal(option('return'), -1)
    if (n === 2) return option('gain')
    assert.equal(option('gain'), -1)
    assert.equal(g.corp.credits, pool + 1)
    return option('draw')
  })
  assert.equal(n, 3)
  assert.equal(g.corp.hand.length, hand + 2)
})
test('NRDB 672 673 674 675 · Trieste binds one ice through derez and subtype loss, blocking identity breaks (fixture)', () => {
  const g = fixture(),
    a = live(g, 'ansel_1_0', 'rd'),
    b = live(g, 'ansel_1_0', 'hq')
  const tri = install(g, 'trieste_model_bioroids', 'new')
  exercise(g.rez(tri, Infinity), (d) => idx(d, a))
  a.rezzed = false
  activate(g, a)
  a.card = { ...a.card, subtypes: ['barrier'] }
  const r = run(g)
  r.ice = a
  r.subs = g.subs(a).map((s) => ({ ...s, broken: false, fired: false }))
  exercise(g.breakSubs(g.runner.identity, 1))
  assert.ok(!r.subs.some((s) => s.broken))
  tri.rezzed = false
  assert.equal(g.mod('preventBreak', a), 0)
  activate(g, tri)
  assert.equal(g.mod('preventBreak', a), 0)
  assert.equal(g.mod('preventBreak', b), 1)
})
test('NRDB 684 685 · Moon Pool removes itself and shuffles zero cards without spoiling Regenesis', () => {
  const g = fixture(),
    p = live(g, 'moon_pool'),
    before = g.corp.deck.map((t) => t.id),
    bonus = add(g, 'offworld_office', 'discard')
  use(g, p)
  assert.equal(p.zone, 'other')
  assert.ok(!g.flags.addedArchives)
  assert.notDeepEqual(
    g.corp.deck.map((t) => t.id),
    before,
  )
  exercise(g.score(agenda(g, 'regenesis')))
  assert.ok(g.corp.scored.includes(bonus))
})
test('NRDB 686 687 · each Bladderwort checks the pool after its own gain', () => {
  const g = fixture()
  live(g, 'bladderwort')
  live(g, 'bladderwort')
  g.corp.credits = 3
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, 5)
  assert.equal(g.runner.hand.length, 4)
})
test('NRDB 785 786 · Nightmare Archive leaves HQ before sabotage and its damage can be prevented (fixture)', () => {
  const g = fixture(),
    t = add(g, 'nightmare_archive')
  identity(g, 'esa_afontov_eco_insurrectionist')
  let sabotage = false
  exercise(g.access(t), (d) => {
    if (d.prompt?.startsWith('Sabotage')) {
      sabotage = true
      assert.equal(t.zone, 'other')
      assert.equal(idx(d, t), -1)
    }
    return pick(d, /Suffer 1/, 'Yes', 'Decline')
  })
  assert.ok(sabotage)
  assert.equal(g.runner.core, 1)
  // No core prevention card is in the pool. Supply a one-point interrupt.
  const id = g.runner.identity.id,
    d = registry[id]
  registry[id] = {
    on: {
      beforeDamage: function* (g) {
        g.flags['damage:core']--
      },
    },
  }
  try {
    exercise(g.access(add(g, 'nightmare_archive')), () => 1)
    assert.equal(g.runner.core, 1)
  } finally {
    registry[id] = d
  }
})
test('NRDB 796 797 · Dr. Keeling stacks with core damage and retains counters across derez', () => {
  const g = fixture(),
    p = live(g, 'dr_vientiane_keeling')
  g.runner.core = 1
  assert.equal(g.handSize('runner'), 3)
  p.rezzed = false
  exercise(g.emit('derez', p))
  assert.equal(g.handSize('runner'), 4)
  activate(g, p)
  assert.equal(p.counters.power, 2)
  assert.equal(g.handSize('runner'), 2)
})
test('NRDB 807 · Vera and Azef allow either scoring order', () => {
  for (const veraFirst of [true, false]) {
    const g = fixture(),
      v = live(g, 'vera_ivanovna_shuyskaya'),
      q = install(g, 'nico_campaign', 'new'),
      p = agenda(g, 'azef_protocol')
    let observed = false
    exercise(g.score(p), (d) => {
      if (d.prompt?.includes('which ability')) return idx(d, (veraFirst ? v : p).card.title)
      if (d.focus === v) {
        observed = true
        assert.equal(g.runner.hand.length, veraFirst ? 5 : 3)
        return idx(d, 'No')
      }
      return pick(d, q)
    })
    assert.ok(observed)
  }
})
test('NRDB 810 811 · Superdeep Borehole counters are neither spendable nor part of the run fund', () => {
  const g = fixture(),
    p = live(g, 'superdeep_borehole')
  exercise(g.badPublicity(-1))
  assert.equal(p.counters.badPub, 6)
  g.active = 'runner'
  exercise(g.makeRun('rd'), (d) => {
    assert.equal(g.run!.credits, 0)
    return pick(d, 'Jack out')
  })
})
test('NRDB 718 723 · Ob rezzing another turn-start card during Excavator cannot join the pending window (fixture)', () => {
  const g = fixture()
  identity(g, 'ob_superheavy_logistics_extract_export_excel')
  live(g, 'svyatogor_excavator')
  const t = live(g, 'bass_ch1r180g4')
  const nico = add(g, 'nico_campaign', 'deck')
  const pool = g.corp.credits
  exercise(g.emit('turnStart'), (d) => pick(d, t, 'Yes', nico, /new/i))
  assert.ok(nico.rezzed)
  assert.equal(nico.counters.credit, 9)
  assert.equal(g.corp.credits, pool + 3)
})
test('NRDB 1073 · moving a card to Archives after the turn begins cannot enable a same-window return (fixture)', (t) => {
  const g = fixture()
  live(g, 'cohort_guidance_program')
  const q = add(g, 'petty_cash')
  // Out-of-pool Subliminal Messaging's relevant ability is a return from Archives.
  standIn(t, q, {
    discardTriggers: ['turnStart'],
    on: {
      turnStart: function* (g, p) {
        g.move(p, 'hand')
      },
    },
  })
  exercise(g.emit('turnStart'), (d) => pick(d, q))
  assert.equal(q.zone, 'discard')
  exercise(g.emit('turnStart'), pass)
  assert.equal(q.zone, 'hand')
})
test('NRDB 878 879 880 881 · Wage Workers counts action completions before rez and only the third per action', () => {
  const g = fixture(),
    p = install(g, 'wage_workers', 'new')
  start(g)
  g.corp.clicks = 9
  step(g, 'credit')
  step(g, 'credit')
  step(g, 'rez', p)
  assert.equal(g.corp.clicks, 7)
  step(g, 'credit')
  assert.equal(g.corp.clicks, 7)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  assert.equal(g.corp.clicks, 4)
  for (let i = 0; i < 3; i++) step(g, 'draw')
  assert.equal(g.corp.clicks, 2)
})
test('NRDB 882 883 884 · three copies and a three-click purge never count as three identical actions', () => {
  const g = fixture()
  live(g, 'wage_workers')
  const list = Array.from({ length: 3 }, () => live(g, 'nanoetching_matrix'))
  start(g)
  g.corp.clicks = 6
  for (const p of list) step(g, 'ability', p)
  assert.equal(g.corp.clicks, 3)
  step(g, 'purge')
  assert.equal(g.corp.clicks, 0)
})
test('NRDB 1238 1237 · playing Petty Cash from Archives is distinct from playing an operation', () => {
  const g = fixture()
  identity(g, 'mirrormorph_endless_iteration')
  live(g, 'wage_workers')
  const petty = add(g, 'petty_cash', 'discard'),
    hedge = add(g, 'hedge_fund')
  start(g)
  step(g, 'play', petty)
  step(g, 'play', hedge)
  assert.equal(g.flags.distinct, 2)
  assert.equal(g.flags['action:operation'], 1)
})
test('NRDB 888 891 · Ping leaves priority with Corp, Funhouse opens a new Runner-first window', () => {
  for (const which of ['ping', 'funhouse']) {
    const g = fixture(),
      b = live(g, 'b_1001'),
      ice = install(g, which, 'rd'),
      lunch = install(g, 'no_free_lunch')
    g.active = 'runner'
    g.corp.credits = 20
    let acted = false
    exercise(g.makeRun('rd'), (d) => {
      if (d.prompt === 'Enter Funhouse?') return 1
      if (g.runner.tags && !acted) {
        acted = true
        assert.equal(d.side, which === 'ping' ? 'corp' : 'runner')
        return which === 'ping' ? idx(d, b)
          : d.options.findIndex(a => a.card === lunch.uid && a.abilityMode === 'remove-tag')
      }
      if (d.side === 'corp' && idx(d, ice) >= 0) return idx(d, ice)
      return pick(d, 'Jack out', /^Pass priority|^Continue|^Resolve remaining/, 'Decline')
    })
    assert.ok(acted)
    assert.equal(lunch.zone, which === 'ping' ? 'installed' : 'discard')
  }
})
test('NRDB 895 1057 · abilities resolve with no credits on Harvester or no resources for Working Prototype', () => {
  const g = fixture(),
    h = live(g, 'cybersand_harvester'),
    w = live(g, 'working_prototype')
  use(g, h)
  assert.equal(h.zone, 'discard')
  w.counters.power = 5
  g.corp.clicks = 1
  use(g, w, pass, 1)
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, 11)
})
test('NRDB 919 915 917 · Reality Plus draws away Behold or earlier cards during multi-access', () => {
  for (const n of [0, 2]) {
    const g = fixture()
    identity(g, 'nbn_reality_plus')
    const r = run(g)
    r.extra = n + 1
    const cards = [...Array<string>(n).fill('palisade'), 'behold', 'nico_campaign', 'tithe']
        .reverse()
        .map((id) => add(g, id, 'deck'))
        .reverse(),
      seen: Piece[] = []
    exercise(g.breach('rd'), (d) => {
      if (d.phase === 'access') seen.push(d.focus!)
      return pick(d, 'Yes', 'Draw 2 cards', 'Leave card')
    })
    assert.equal(g.runner.tags, 2)
    assert.deepEqual(seen, n ? cards.slice(0, 4) : [cards[2]])
  }
})
test('NRDB 949 · Front Company stops initial declarations only (fixture)', () => {
  const g = fixture(),
    p = live(g, 'front_company')
  const server = p.server!
  assert.equal(g.runFee(server), Infinity)
  g.active = 'runner'
  g.apply('runner', 'windows')
  exercise(g.makeRun('rd'), (d) => {
    if (d.phase === 'initiation') {
      g.run!.flags.redirected = 1
      g.run!.server = server
    }
    return pass(d)
  })
  assert.ok(g.flags['success:' + server])
})
test('NRDB 1034 · JK can reinstall herself with a fresh object and empty counters', () => {
  const g = fixture(),
    p = live(g, 'janaina_jk_dumont_kindelan'),
    old = p.uid
  exercise(g.emit('turnStart'))
  g.corp.clicks = 1
  use(g, p, (d) => pick(d, p, /new/i))
  assert.equal(p.zone, 'installed')
  assert.equal(g.corp.credits, 8)
  assert.notEqual(old, p.uid)
  const events = g.project('corp').events!
  const returned = events.find(e => e.kind === 'return')
  assert.equal(returned?.uid, old)
  assert.ok(returned?.handUid)
  assert.equal(events.filter(e => e.kind === 'install').at(-1)?.handUid, returned.handUid)
  assert.notEqual(returned.handUid, p.uid)
})
test('NRDB 1046 · Hearts and Minds targets only advanceable cards (fixture)', () => {
  const g = fixture()
  live(g, 'hearts_and_minds')
  const not = install(g, 'nico_campaign', 'new')
  const t = install(g, 'urtica_cipher', 'new')
  exercise(g.emit('turnStart'), (d) => {
    assert.equal(idx(d, not), -1)
    return idx(d, t)
  })
  assert.equal(t.counters.advancement, 1)
})
test('NRDB 1056 · Warm Reception derezzes only after the installation choice', () => {
  const g = fixture(),
    w = live(g, 'warm_reception'),
    q = live(g, 'bass_ch1r180g4'),
    t = add(g, 'nico_campaign')
  exercise(g.emit('turnStart'), (d) => {
    if (idx(d, q) >= 0) {
      assert.equal(t.zone, 'installed')
      return idx(d, q)
    }
    return pick(d, t, /new/i)
  })
  assert.ok(!w.rezzed && !q.rezzed)
  assert.deepEqual(g.project('runner').log.filter(line => line.startsWith('Corp derezzes')), [
    'Corp derezzes ' + w.card.title, 'Corp derezzes ' + q.card.title + ' · ' + w.card.title,
  ])
})
test('NRDB 1072 · Charlotte can spend a counter added by La Costa in the same window', () => {
  const g = fixture(),
    p = live(g, 'charlotte_cacador'),
    q = live(g, 'la_costa_grid', p.server)
  exercise(g.emit('turnStart'), (d) =>
    d.prompt === 'Resolve which ability first?' ? idx(d, q) : pick(d, p, 'Yes'),
  )
  assert.equal(p.counters.advancement, 0)
  assert.equal(g.corp.credits, 9)
  assert.equal(g.corp.hand.length, 6)
})
test('NRDB 1164 1165 · Humanoid Resources can install the Tranquility draw and play first-action Petty Cash', () => {
  const g = fixture(),
    hr = live(g, 'humanoid_resources'),
    grid = live(g, 'tranquility_home_grid')
  const first = add(g, 'nico_campaign'),
    second = add(g, 'otto_campaign', 'deck'),
    op = add(g, 'petty_cash')
  for (let i = 0; i < 3; i++) add(g, 'palisade', 'deck')
  g.flags = {}
  g.corp.clicks = 3
  use(g, hr, (d) =>
    d.prompt?.includes('Where')
      ? pick(d, d.focus === first ? 'Server 2' : /new/i)
      : pick(d, first, second, op, 'Draw 1 card', 'Decline'),
  )
  assert.equal(first.server, grid.server)
  assert.equal(second.zone, 'installed')
  assert.equal(g.corp.credits, 11)
  assert.equal(op.zone, 'discard')
})
test('NRDB 1176 1177 · Phật cannot decline the base damage even if no power is removed', () => {
  for (const n of [0, 1]) {
    const g = fixture(),
      p = live(g, 'phat_gioan_baotixita')
    p.counters.power = n
    let amounts = 0
    exercise(g.access(add(g, 'greenmail')), (d) => {
      if (d.phase === 'access') return pick(d, /Steal/)
      amounts++
      assert.deepEqual(d.options.map((o) => o.label), ['0', '1'])
      return 0
    })
    assert.equal(amounts, n)
    assert.equal(g.runner.hand.length, 4)
  }
})
test('NRDB 1220 1221 1222 · Plutus reveals its cost and plays a transaction directly into removal', () => {
  const g = fixture(),
    p = install(g, 'plutus', 'new')
  g.corp.credits = 20
  exercise(g.rez(p))
  assert.ok(p.rezzed)
  assert.equal(g.corp.discard.length, 3)
  assert.ok(g.corp.discard.every((c) => c.faceup))
  const t = add(g, 'hedge_fund', 'discard'),
    pool = g.corp.credits
  g.flags.addedArchives = 0
  exercise(g.emit('turnStart'), (d) => idx(d, t))
  assert.equal(g.corp.credits, pool + 4)
  assert.equal(g.corp.clicks, 0)
  assert.equal(t.zone, 'other')
  assert.equal(g.flags.addedArchives, 0)
})
test('NRDB 1332 · Synchrocyclotron allows the first double with one click left', () => {
  const g = fixture()
  live(g, 'synchrocyclotron')
  const op = add(g, 'corporate_hospitality')
  start(g)
  step(g, 'credit')
  step(g, 'credit')
  step(g, 'play', op)
  assert.equal(g.corp.clicks, 0)
  assert.ok(g.flags.double)
})
test('NRDB 1351 · Esca resolves from Archives', () => {
  const g = fixture()
  add(g, 'esca', 'discard')
  g.runner.tags = 1
  exercise(g.breach('archives'))
  assert.equal(g.runner.credits, 4)
  assert.equal(g.runner.hand.length, 4)
})
test('NRDB 1361 · no agenda reveal for Magistrate Revontulet on declined or unaffordable R&D theft', () => {
  for (const credits of [2, 4]) {
    const g = fixture()
    live(g, 'magistrate_revontulet')
    const p = add(g, 'offworld_office', 'deck')
    g.runner.credits = credits
    exercise(g.access(p), (d) => idx(d, 'Leave card'))
    assert.ok(!g.project('corp').log.some((s) => s.includes(p.card.title)))
    assert.equal(p.zone, 'deck')
  }
})
test('NRDB 1359 1360 1365 1366 1368 1369 · Luana releases bad publicity only when active, including uniqueness', () => {
  for (const mode of ['return', 'derezzed', 'blank', 'duplicate']) {
    const g = fixture()
    const id = identity(g, 'editorial_division_ad_nihilum'),
      p = live(g, 'luana_campos')
    g.corp.badPub = 1
    exercise(g.emit('turnStart'))
    assert.equal(g.corp.badPub, 0)
    if (mode === 'derezzed') {
      p.rezzed = false
      exercise(g.makeRun('rd'), (d) => {
        assert.equal(g.run!.credits, 0)
        return pick(d, 'Jack out', 'Pass priority')
      })
    }
    if (mode === 'blank') {
      const r = run(g)
      r.server = p.server!
      r.flags.blankRoot = 1
    }
    let offered = false
    const decision = (d: Decision) => {
      if (d.focus === id) offered = true
      return pass(d)
    }
    if (mode === 'return') exercise(g.uninstall(p, 'hand'), decision)
    else if (mode === 'duplicate') exercise(g.rez(install(g, p.id, 'new'), Infinity), decision)
    else exercise(g.trash(p), decision)
    assert.equal(g.corp.badPub, mode === 'duplicate' || mode === 'return' ? 1 : 0)
    assert.equal(offered, !!g.corp.badPub)
  }
})
test('NRDB 795 · rezzing Dr. Keeling after the last action still changes the forced discard', () => {
  const g = fixture(),
    t = install(g, 'dr_vientiane_keeling', 'new')
  g.corp.credits = 30
  start(g)
  while (g.active === 'corp') {
    const v = g.project('corp')
    step(
      g,
      v.phase === 'action'
        ? g.corp.clicks
          ? 'credit'
          : 'end-turn'
        : v.phase === 'choice'
        ? 'select'
        : 'continue',
    )
  }
  while (g.project('runner').phase !== 'action') step(g, 'continue')
  for (let n = 0; n < 3; n++) step(g, 'credit')
  step(g, 'credit')
  g.apply('corp', 'hold')
  assert.equal(g.runner.clicks, 0)
  step(g, 'rez', t)
  while (g.project('runner').phase !== 'action') step(g, 'continue')
  step(g, 'end-turn')
  assert.match(g.project('runner').prompt!, /Discard down to 4/)
})
test('NRDB 872 1096 · Spin Doctor leaves time for SMC and a vanished server costs Hannah no tag', () => {
  for (const event of [true, false]) {
    const g = fixture(),
      doctor = live(g, 'spin_doctor'),
      smc = install(g, 'self_modifying_code'),
      q = add(g, 'leech', 'deck')
    g.active = 'runner'
    g.runner.clicks = 2
    const chooser = (d: Decision) => {
      if (event && doctor.zone === 'other' && idx(d, smc) >= 0) {
        assert.equal(g.money('runner', 'ability', smc), 5)
        assert.ok(!g.run!.ended)
        return idx(d, smc)
      }
      return pick(d, doctor, q, 'Server 1', 'Pass priority', 'Decline')
    }
    if (event) {
      const p = add(g, 'overclock')
      g.runner.credits = p.card.cost!
      exercise(g.play(p), chooser)
      assert.equal(q.zone, 'installed')
      assert.equal(g.runner.credits, 0)
    } else use(g, install(g, 'hannah_wheels_pilintra'), chooser)
    assert.equal(doctor.zone, 'other')
    assert.equal(g.runner.tags, 0)
    assert.ok(!g.flags.success)
  }
})
test('NRDB 432 · preventing the first damage cannot move a first-damage interrupt to Prāna’s later damage (fixture)', () => {
  const g = fixture(),
    p = live(g, 'prana_condenser'),
    id = g.runner.identity.id,
    original = registry[id]
  registry[id] = {
    when: { beforeDamage: (g) => g.flags.damageBatch === 1 },
    on: {
      beforeDamage: function* () {
        assert.fail('irrelevant or later damage')
      },
    },
  }
  try {
    exercise(g.damage(1))
    g.corp.clicks = 2
    use(g, p)
    assert.equal(g.runner.hand.length, 4)
    assert.equal(g.flags.damageBatch, 2)
  } finally {
    registry[id] = original
  }
})
