import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { programLocked } from '../../engine/pieces.ts'
import {
  add,
  live,
  install,
  agenda,
  scored,
  exercise,
  use,
  run,
  pass,
  pick,
  idx,
  board,
  yes,
} from './legacyBoardHelpers.ts'
test('NRDB 112 · Manta checks credits before Laundry resolves and survives removal', () => {
  const g = board(),
    grid = live(g, 'manta_grid', 'rd')
  g.runner.credits = 7
  exercise(g.play(add(g, 'dirty_laundry')), d => (idx(d, 'R&D') >= 0 ? pick(d, 'R&D') : pass(d)))
  assert.equal(g.runner.credits, 10)
  exercise(g.trash(grid))
  assert.equal(g.flags.nextClicks, 1)
})
test('NRDB 119 · Stinson removes a resolved terminal before discard', () => {
  const g = board(),
    p = live(g, 'bryan_stinson')
  g.active = 'corp'
  g.runner.credits = 5
  g.corp.credits = 0
  const v = add(g, 'violet_level_clearance', 'discard')
  use(g, p, d => pick(d, v))
  assert.equal(g.corp.credits, 8)
  assert.equal(g.corp.hand.length, 4)
  assert.equal(g.corp.clicks, 0)
  assert.ok(v.marks.removed)
})
test('NRDB 135 1090 · Virtual Tour only forces trash while installed, including with Ghost Runner credits', () => {
  const g = board()
  for (const zone of ['hand', 'deck'] as const) {
    const t = add(g, 'mumbad_virtual_tour', zone)
    exercise(g.access(t), d => {
      assert.equal(d.side, 'runner')
      assert.ok(!/influence/i.test(d.prompt ?? ''))
      return pass(d)
    })
    assert.equal(t.zone, zone)
  }
  const t = install(g, 'mumbad_virtual_tour', 'new'),
    ghost = install(g, 'ghost_runner')
  g.runner.credits = 2
  const before = ghost.counters.credit
  exercise(g.makeRun(t.server!), pass)
  assert.equal(t.zone, 'discard')
  assert.ok((ghost.counters.credit || 0) <= before - 3)
})
test('NRDB 148 · Swapping passed ice keeps the position. The Twins can still encounter that ice from its new position', () => {
  for (const gridFirst of [false, true]) {
    const g = board(),
      grid = live(g, 'mumbad_city_grid', 'rd'),
      twins = live(g, 'the_twins', 'rd')
    const a = live(g, 'pop_up_window', 'rd'),
      b = live(g, 'ice_wall', 'rd'),
      copy = add(g, a.id)
    const r = run(g)
    r.ice = a
    r.phase = 'movement'
    r.position = 1
    const before = g.corp.credits
    exercise(g.emit('passIce', a), d => pick(d, gridFirst ? grid : twins, b, copy, /Pay/))
    assert.equal(r.position, 1)
    assert.equal(g.servers.find(s => s.id === 'rd')!.ice[0], b)
    assert.equal(copy.zone, 'discard')
    assert.equal(g.corp.credits, before + 1)
  }
})
test('False Echo can remove the passed ice before Mumbad City Grid resolves', () => {
  const g = board()
  const grid = live(g, 'mumbad_city_grid', 'rd')
  install(g, 'ice_wall', 'rd')
  const passed = install(g, 'enigma', 'rd')
  const echo = install(g, 'false_echo')
  g.corp.credits = 0
  run(g)
  exercise(g.emit('passIce', passed), d => {
    assert.ok(d.focus !== grid)
    return yes(d)
  })
  assert.equal(passed.zone, 'hand')
  assert.equal(echo.zone, 'discard')
})
test('NRDB 155 · Disposable HQ in Archives lets the Corp choose bottom order', () => {
  const g = board(),
    a = add(g, 'ice_wall'),
    b = add(g, 'enigma')
  exercise(g.access(add(g, 'disposable_hq', 'discard')), d => pick(d, a, b, /Done/))
  assert.deepEqual(g.corp.deck.slice(-2), [a, b])
})
test('NRDB 195 · Navi Mumbai leaves bioroid click breaks and E3 conditional breaks available', () => {
  const g = board()
  live(g, 'navi_mumbai_city_grid', 'rd')
  const ice = live(g, 'eli_1_0', 'rd'),
    e = install(g, 'e3_feedback_implants')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  assert.ok(!programLocked(g, ice))
  assert.ok(programLocked(g, e))
  exercise(g.breakSubs(ice, 1), yes)
  assert.ok(r.subs.every(s => s.broken))
})
test('NRDB 218 · Core damage leaves the other clearance pending. Jacking out after success gives no Masanori tag', () => {
  const g = board()
  const copies = [live(g, 'black_level_clearance', 'rd'), live(g, 'black_level_clearance', 'rd')]
  add(g, 'sure_gamble')
  install(g, 'john_masanori')
  exercise(g.makeRun('rd'), d =>
    idx(d, /core damage/) >= 0 ? pick(d, g.runner.core ? 'Jack out' : /core damage/) : pass(d),
  )
  assert.equal(g.runner.core, 1)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.credits, 35)
  assert.ok(copies.some(p => p.zone === 'installed'))
})
test('NRDB 230 · Ben’s additional damage cost cannot be prevented by Deus X', () => {
  const g = board()
  live(g, 'ben_musashi', 'rd')
  const t = install(g, 'deus_x'),
    a = add(g, 'hostile_takeover', 'deck')
  run(g)
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  exercise(g.access(a), d => {
    assert.ok(idx(d, t) < 0)
    return pick(d, /Steal/)
  })
  assert.ok(g.runner.scored.includes(a))
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 232 · Phillips pays per subroutine even when two break together', () => {
  const g = board()
  live(g, 'henry_phillips', 'rd')
  const ice = live(g, 'eli_1_0', 'rd'),
    b = install(g, 'berserker')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  g.runner.tags = 1
  exercise(g.breakSubs(b, 2, true))
  assert.equal(g.corp.credits, 34)
})
test('NRDB 240 · Warroid counts separate trash batches including its own, but not removal from game', () => {
  for (const mode of ['selfFirst', 'last', 'together', 'keyhole', 'slums']) {
    const g = board(),
      a = live(g, 'adonis_campaign'),
      w = live(g, 'warroid_tracker', mode === 'keyhole' ? 'rd' : a.server)
    for (let i = 0; i < 5; i++) install(g, 'daily_casts')
    if (mode === 'together') exercise(g.trashMany([a, w], 'runner'))
    if (mode === 'last' || mode === 'selfFirst')
      for (const p of mode === 'last' ? [a, w] : [w, a]) exercise(g.trashMany([p], 'runner'))
    if (mode === 'keyhole')
      use(g, install(g, 'keyhole'), d => (idx(d, g.corp.deck[0]) >= 0 ? pick(d, g.corp.deck[0]) : pass(d)))
    if (mode === 'slums') {
      install(g, 'salsette_slums')
      exercise(g.access(a), d => pick(d, /Remove from game/))
      assert.ok(a.marks.removed)
    }
    assert.equal(g.runner.discard.length, mode === 'slums' ? 0 : mode === 'last' ? 4 : 2, mode)
  }
})
test('NRDB 254 · Helheim can pay on a bare server and applies to later ice', () => {
  const g = board(),
    p = live(g, 'helheim_servers', 'hq'),
    h = add(g, 'hedge_fund'), ice = add(g, 'ice_wall')
  run(g).server = 'hq'
  use(g, p, d => pick(d, h))
  assert.equal(h.zone, 'discard')
  assert.equal(ice.zone, 'hand')
  exercise(g.install(ice, 'hq'))
  exercise(g.rez(ice))
  assert.equal(g.strength(ice), 3)
})
test('NRDB 268 272 · Troll triggers Fractal and Cyberdelia only if the encounter reaches its paid window', () => {
  for (const clicks of [0, 2]) {
    const g = board()
    live(g, 'fractal_threat_matrix', 'rd')
    install(g, 'cyberdelia')
    const troll = live(g, 'troll', 'rd'),
      n = g.runner.deck.length
    run(g)
    g.runner.clicks = clicks
    exercise(g.encounterIce(troll), d => (d.traceBid ? 0 : idx(d, /Lose/) >= 0 ? pick(d, /Lose/) : pass(d)))
    assert.equal(g.runner.deck.length, n - (clicks ? 2 : 0))
    assert.equal(g.runner.credits, clicks ? 31 : 30)
  }
})
test('NRDB 275 · Calibration offers only installed targets and cannot be installed on HQ', () => {
  const g = board(),
    h = add(g, 'hostile_takeover'),
    t = install(g, 'project_atlas', 'new')
  const p = live(g, 'calibration_testing', t.server)
  assert.ok(!g.installServers(add(g, p.id)).some(site => site.id === 'hq'))
  use(g, p, d => {
    assert.ok(idx(d, h) < 0)
    return pick(d, t)
  })
  assert.equal(t.counters.advancement, 1)
})
test('NRDB 282 974 · A single batch yields ordered Jinja installs that Daily Business Show can no longer bury', () => {
  for (const show of [false, true]) {
    const g = board()
    g.active = 'corp'
    const grid = live(g, 'jinja_city_grid', 'rd')
    if (show) live(g, 'daily_business_show')
    const a = add(g, 'enigma', 'deck'),
      b = add(g, 'ice_wall', 'deck')
    const choose = (d: Parameters<typeof pick>[0]) => pick(d, 'Decline', /Enigma/, grid, 'Yes')
    if (show) exercise(g.draw('corp', 1), choose)
    else exercise(g.play(add(g, 'anonymous_tip')), choose)
    assert.deepEqual(
      g.servers.find(s => s.id === 'rd')!.ice.map(t => t.id),
      [a.id, b.id],
    )
  }
})
test('NRDB 282 · Hopper draws before the run position is set so Jinja installs outermost', () => {
  const g = board()
  scored(g, 'advanced_concept_hopper')
  live(g, 'jinja_city_grid', 'rd')
  install(g, 'ice_wall', 'rd')
  const t = add(g, 'enigma', 'deck')
  let saw = false
  exercise(g.makeRun('rd'), d => {
    if (g.run?.ice && !saw) {
      assert.equal(g.run.ice, t)
      saw = true
    }
    if (idx(d, 'Draw') >= 0) return pick(d, 'Draw')
    if (d.focus?.id === 'jinja_city_grid') return yes(d)
    return pass(d)
  })
  assert.ok(saw)
})
test('NRDB 291 · Replicator explicitly allows jacking out even at the outermost ice', () => {
  const g = board(),
    ice = live(g, 'ice_wall', 'rd'),
    p = live(g, 'code_replicator', 'rd')
  const r = run(g)
  r.ice = ice
  r.phase = 'movement'
  exercise(g.emit('passIce', ice), yes)
  assert.ok(r.ended)
  assert.equal(p.zone, 'discard')
})
test('NRDB 300 · Tempus forces core damage below two clicks and permits prevention', () => {
  for (const clicks of [0, 1, 2]) {
    const g = board()
    g.runner.clicks = clicks
    const t = add(g, 'tempus'),
      shield = install(g, 'feedback_filter')
    add(g, 'sure_gamble')
    exercise(g.access(t), d => (d.traceBid ? 0 : pick(d, /Lose/, /Prevent/, shield, 'Yes')))
    assert.equal(g.runner.clicks, clicks === 1 ? 1 : 0)
    assert.equal(g.runner.core, 0)
    assert.equal(shield.zone, clicks < 2 ? 'discard' : 'installed')
  }
})
test('NRDB 315 · Mwanza counts four R&D accesses and both trashed roots in a single NASX payout', () => {
  const g = board(),
    p = live(g, 'mwanza_city_grid', 'rd'),
    q = live(g, 'product_placement', 'rd'),
    nasx = live(g, 'nasx')
  const r = run(g)
  let gains = 0
  const choose = (d: Parameters<typeof pick>[0]) => {
    if (d.focus === nasx) {
      gains++
      return pick(d, '0')
    }
    return pick(d, /^Trash/, p, q)
  }
  exercise(g.breach('rd'), choose)
  exercise(g.payments.settle(g), choose)
  assert.equal(p.zone, 'discard')
  assert.equal(q.zone, 'discard')
  assert.equal(r.accessed, 6)
  assert.equal(g.corp.credits, 44)
  assert.equal(gains, 2) // Product Placement also gains two
})
test('NRDB 345 · Giordano ends a successful run before breach', () => {
  const g = board()
  live(g, 'giordano_memorial_field', 'rd')
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  const a = add(g, 'project_atlas', 'deck')
  g.runner.credits = 0
  exercise(g.makeRun('rd'), pass)
  assert.ok(g.flags['success:rd'])
  assert.equal(a.zone, 'deck')
})
test('NRDB 350 829 · Daruma preserves hosted cards and counters in play and trashes them on returning to HQ', () => {
  for (const fromHand of [false, true]) {
    const g = board(),
      p = live(g, 'daruma', fromHand ? 'rd' : 'new'),
      old = live(g, 'awakening_center', p.server)
    old.counters.power = 2
    const t = add(g, 'eli_1_0')
    exercise(g.install(t, 'host/' + old.uid))
    const next = fromHand ? add(g, 'red_herrings') : install(g, 'red_herrings', 'hq')
    const r = run(g)
    r.server = p.server!
    r.phase = 'approach-server'
    r.position = 0
    exercise(g.emit('approachServer'), d => pick(d, old, next, 'Yes'))
    assert.equal(old.zone, fromHand ? 'hand' : 'installed')
    assert.equal(old.counters.power ?? 0, fromHand ? 0 : 2)
    assert.equal(t.zone, fromHand ? 'discard' : 'installed')
    if (!fromHand) {
      assert.equal(t.host, old)
      assert.equal(old.server, 'hq')
    }
    assert.equal(next.server, r.server)
  }
})
test('NRDB 350 · Daruma cannot add a second asset, agenda or region', () => {
  const g = board(),
    p = live(g, 'daruma'),
    s = p.server!,
    a = live(g, 'red_herrings', s)
  live(g, 'sansan_city_grid', s)
  live(g, 'pad_campaign', s)
  const forbidden = [add(g, 'crisium_grid'), add(g, 'hostile_takeover'), add(g, 'adonis_campaign')]
  const next = add(g, 'awakening_center')
  const r = run(g)
  r.server = s
  r.phase = 'approach-server'
  r.position = 0
  exercise(g.emit('approachServer'), d => {
    assert.ok(!forbidden.some(t => idx(d, t) >= 0))
    return pick(d, a, next, 'Yes')
  })
  assert.equal(next.server, s)
})
test('NRDB 462 · Cyberdex gets no priority inside Fermenter’s payout', () => {
  const g = board(),
    v = live(g, 'cyberdex_virus_suite'),
    f = install(g, 'fermenter')
  f.counters.virus = 3
  use(g, f, d => {
    assert.ok(idx(d, v) < 0)
    return pass(d)
  })
  assert.equal(g.runner.credits, 36)
  use(g, v)
  assert.equal(g.runner.credits, 36)
})
test('NRDB 481 1272 · Tāo swaps only a visible bioroid onto Awakening Center. Rezzed hosts cannot be chosen', () => {
  const g = board('tao_salonga_telepresence_magician'),
    host = live(g, 'awakening_center', 'rd')
  const t = add(g, 'eli_1_0'),
    outside = live(g, 'viktor_1_0', 'hq'),
    hidden = install(g, 'eli_1_0', 'archives')
  live(g, 'ice_wall', 'hq')
  exercise(g.install(t, 'host/' + host.uid))
  g.revealCards('runner', [hidden])
  exercise(g.emit('score'), d => {
    if (idx(d, t) >= 0) return pick(d, t)
    assert.deepEqual(
      d.options.map(o => o.card),
      [outside.uid],
    )
    return 0
  })
  assert.equal(outside.host, host)
  assert.ok(outside.rezzed)
  run(g)
  exercise(g.emit('passAllIce'), d => {
    assert.ok(idx(d, outside) < 0)
    return pass(d)
  })
  assert.equal(g.run?.deferred, undefined)
})
test('NRDB 1272 · Oversight can rez hosted ice, but Center can only force its own rez. Tyr cannot protect hosted ice', () => {
  const g = board(),
    p = live(g, 'awakening_center', 'rd'),
    tyr = live(g, 'tyrs_hand', 'rd')
  const a = add(g, 'eli_1_0'),
    b = add(g, 'eli_1_0'),
    c = add(g, 'eli_1_0')
  for (const t of [a, b, c]) exercise(g.install(t, 'host/' + p.uid))
  exercise(g.play(add(g, 'oversight_ai')), d => pick(d, a))
  assert.ok(a.rezzed)
  const r = run(g)
  exercise(g.emit('passAllIce'), d => {
    assert.ok(idx(d, a) < 0)
    return idx(d, b) >= 0 ? pick(d, b) : pass(d)
  })
  assert.ok(b.rezzed)
  assert.ok(!c.rezzed)
  assert.equal(r.deferred?.length, 1)
  assert.ok(!registry[tyr.id].when!.beforeBreak(g, tyr, b))
})
test('NRDB 1110 · Self-destruct counts the ice but not its own cost', () => {
  const g = board(),
    p = live(g, 'self_destruct'),
    w = install(g, 'ice_wall', p.server)
  run(g).server = p.server!
  add(g, 'sure_gamble')
  let base
  use(g, p, d => {
    if (d.traceBid) base = d.traceBid.base
    return 0
  })
  assert.equal(w.zone, 'discard')
  assert.equal(base, 1)
})
test('NRDB 1120 · First net hit respects active player interrupt priority. Later hits cannot trigger Tori', () => {
  for (const side of ['runner', 'corp'] as const) {
    const g = board(),
      p = live(g, 'tori_hanzo', 'rd')
    install(g, 'net_shield')
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    g.active = side
    run(g)
    exercise(g.damage(1, 'net', p), yes)
    assert.equal(g.runner.core, side === 'corp' ? 1 : 0)
    assert.equal(g.runner.hand.length, side === 'corp' ? 3 : 4)
    exercise(g.damage(1, 'net', p), yes)
    assert.equal(g.runner.core, side === 'corp' ? 1 : 0)
  }
})
test('NRDB 1244 · SanSan makes a third advancement on Ingatan excess', () => {
  const g = board(),
    p = live(g, 'sansan_city_grid'),
    a = agenda(g, 'project_ingatan', p.server)
  assert.equal(a.counters.advancement, 2)
  a.counters.advancement++
  exercise(g.score(a), pass)
  assert.equal(a.counters.agenda, 1)
})
test('NRDB 1258 · Caprice checks at the pass, including after initiation with no ice', () => {
  for (const window of ['initiation', 'approach-ice', 'approach-server']) {
    const g = board(),
      p = install(g, 'caprice_nisei', 'rd')
    if (window !== 'initiation') install(g, 'ice_wall', 'rd')
    let bids = 0
    exercise(g.makeRun('rd'), d => {
      if (d.psiBid) {
        bids++
        return d.side === 'corp' ? 1 : 0
      }
      if (d.side === 'corp' && g.run?.phase === window && idx(d, p) >= 0) return pick(d, p)
      return pass(d)
    })
    assert.ok(p.rezzed, window)
    assert.equal(bids, window === 'approach-server' ? 0 : 2, window)
  }
})
test('NRDB 1392 · Declining or failing Red Herrings does not reveal the R&D agenda to the Corp', () => {
  for (const credits of [0, 10]) {
    const g = board()
    live(g, 'red_herrings', 'rd')
    const a = add(g, 'hostile_takeover', 'deck')
    g.runner.credits = credits
    exercise(g.makeRun('rd'), d => (idx(d, /Leave/) >= 0 ? pick(d, /Leave/) : pass(d)))
    assert.equal(a.zone, 'deck')
    assert.ok(g.project('runner').log.some(l => l.includes(a.card.title)))
    assert.ok(!g.project('corp').log.some(l => l.includes(a.card.title)))
  }
})
test('NRDB 1405 · Midori swaps the outermost ice for free after Snitch and Amazon can rez it, unless Snitch ends the run', () => {
  for (const jack of [false, true]) {
    const g = board()
    const m = live(g, 'midori', 'rd')
    for (let i = 0; i < 3; i++) install(g, 'ice_wall', 'rd')
    const az = live(g, 'amazon_industrial_zone', 'rd'),
      snitch = install(g, 'snitch')
    const fresh = add(g, 'enigma')
    let snitchPrompts = 0
    exercise(g.makeRun('rd'), d => {
      if (d.focus === snitch) return ++snitchPrompts === 1 || jack ? yes(d) : pass(d)
      if (d.focus === m && idx(d, fresh) >= 0) return pick(d, fresh)
      if (d.focus === az) return yes(d)
      return pass(d)
    })
    assert.equal(snitchPrompts, 2)
    assert.equal(fresh.zone, jack ? 'hand' : 'installed')
    assert.equal(g.corp.credits, 30)
    if (!jack) assert.ok(fresh.rezzed)
  }
})
