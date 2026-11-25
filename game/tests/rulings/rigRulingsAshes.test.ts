import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture as F, add, put, rez, options, use, run, fire, mock, play, label, next } from './rigCases.ts'

test('NRDB 361 402 587 · Chisel sees static and simultaneous reductions before a paid Leech or the ice encounter toll (fixture)', () => {
  for (const tool of ['leech', 'devil_charm', 'static']) {
    const m = F(),
      toll = mock(
        'tithe',
        {
          encounter: function* (g) {
            g.gain('runner', -3)
          },
        },
        { strength: 1 },
      )
    const ice = rez(m, toll),
      chisel = put(m, 'chisel')
    const extra = put(
      m,
      tool === 'static'
        ? mock('docklands_pass', { mod: { strength: (g, p, t) => (g.run?.ice === t ? -1 : 0) } })
        : tool,
    )
    if (tool === 'leech') extra.counters.virus = 1
    run(m, ice)
    play(m.encounterIce(ice), (d) => {
      if (d.prompt?.startsWith('Resolve')) return label(d, /Devil Charm/)
      if (d.options.some((o) => o.id === 'leech')) {
        assert.equal(chisel.counters.virus, 1)
        return d.options.findIndex((o) => o.id === 'leech')
      }
      return next(d)
    })
    assert.equal(ice.zone, tool === 'leech' ? 'installed' : 'discard')
    assert.equal(m.runner.credits, tool === 'leech' ? 27 : 30)
  }
})
test('NRDB 362 · Stargate preserves the rest of R&D and expends its use even on failure', () => {
  for (const fail of [true, false]) {
    const m = F(),
      gate = put(m, 'stargate'),
      order = m.corp.deck.slice()
    if (fail) rez(m, 'palisade', 'rd')
    use(m, gate, 'action', (d) => (d.prompt?.startsWith('Trash one of') ? 1 : next(d)))
    assert.deepEqual(m.corp.deck, fail ? order : order.filter((_, i) => i !== 1))
    assert.equal(options(m, gate).length, 0)
  }
})
test('NRDB 369 · Lucky Charm interrupts Corp choices and unless costs, but not Runner effects (fixture)', () => {
  for (const id of ['funhouse', 'gold_farmer', 'runner']) {
    const m = F(),
      p = put(m, 'lucky_charm')
    const ice = rez(m, id === 'runner' ? 'palisade' : id)
    m.flags['success:hq'] = 1
    const r = run(m, ice)
    if (id === 'runner')
      put(
        m,
        mock('docklands_pass', {
          on: {
            encounter: function* (g) {
              g.endRun()
            },
          },
        }),
      )
    play(m.encounterIce(ice), (d) =>
      d.prompt?.includes('end the run')
        ? next(d)
        : label(d, /End the run/) >= 0
        ? label(d, /End the run/)
        : next(d),
    )
    assert.equal(p.zone, id === 'runner' ? 'installed' : 'other')
    if (id === 'runner') assert.ok(r.ended)
  }
})
test('NRDB 370 649 · Masterwork combines Az’s discount and can use Cezve at run start', () => {
  for (const az of [false, true]) {
    const m = F(undefined, az ? 'az_mccaffrey_mechanical_prodigy' : undefined)
    put(m, 'masterwork_v37')
    const bank = put(m, 'cezve')
    const hw = add(m, 'gachapon')
    m.serial++
    m.flags = {}
    m.runner.credits = 0
    if (az) bank.counters.credit = 0
    play(m.makeRun('hq'))
    assert.equal(hw.zone, 'installed')
    assert.equal(bank.counters.credit, az ? 0 : 1)
    assert.equal(m.runner.credits, 0)
  }
})
test('NRDB 1241 · Topán damage and Masterwork draw can be ordered either way', () => {
  for (const drawFirst of [true, false]) {
    const m = F(undefined, 'topan_ormas_leader')
    put(m, 'masterwork_v37')
    m.serial++
    m.flags = {}
    add(m, 'flip_switch')
    let ordered = false
    use(m, m.runner.identity, 'action', (d) => {
      if (!d.prompt?.startsWith('Resolve')) return next(d)
      ordered = true
      return label(d, drawFirst ? /Masterwork/ : /Top.n/)
    })
    assert.ok(ordered)
    const log = m.project('runner').log.join('|')
    assert.equal(log.lastIndexOf('draws') < log.lastIndexOf('suffers'), drawFirst)
  }
})
test('NRDB 371 413 · A strength aid still allows a full-break reward and extra subs cannot pay it twice (fixture)', () => {
  for (const [b, id, gain] of [
    ['bukhgalter', 'karuna', 2],
    ['makler', 'palisade', 1],
  ] as const) {
    const m = F(),
      ice = rez(m, id),
      p = put(m, b),
      leech = put(m, 'leech')
    const r = run(m, ice)
    r.phase = 'encounter-ice'
    leech.counters.virus = 1
    use(m, leech, r.phase)
    play(m.breakSubs(p, r.subs.length, true))
    assert.equal(m.runner.credits, 30 + gain)
    r.subs.push({ ...r.subs[0], broken: false })
    play(m.breakSubs(p, 1, true))
    assert.equal(m.runner.credits, 30 + gain)
  }
})
test('NRDB 376 · Supercorridor compares pools at resolution (fixture)', () => {
  const m = F()
  put(m, 'supercorridor')
  put(
    m,
    mock('rezeki', {
      on: {
        turnEnd: function* (g) {
          g.gain('runner', 1)
        },
      },
    }),
  )
  m.runner.credits = 29
  play(m.emit('turnEnd'), (d) => (d.prompt?.startsWith('Resolve') ? label(d, /Rezeki/) : next(d)))
  assert.equal(m.runner.credits, 32)
})
test('NRDB 377 419 · Gauss refreshes without stacking; Penrose retains fracter after install turn', () => {
  const m = F(),
    a = put(m, 'gauss'),
    b = put(m, 'penrose')
  play(m.uninstall(a, 'hand'))
  play(m.install(a))
  assert.equal(m.strength(a), 4)
  m.serial++
  assert.equal(m.strength(a), 1)
  assert.ok(m.subtype(b, 'fracter'))
  const r = run(m, rez(m, 'palisade'))
  r.phase = 'encounter-ice'
  assert.ok(!options(m, b, r.phase).some((o) => /Break/.test(o.label)))
})
test('NRDB 378 412 939 · Pelangi offers only ice subtypes and is too late to create encounter bypass triggers (fixture)', () => {
  for (const [ice, breaker, type] of [
    ['palisade', 'afterimage', 'sentry'],
    ['funhouse', 'curupira', 'barrier'],
  ]) {
    const m = F(),
      i = rez(m, ice),
      b = put(m, breaker),
      p = put(m, 'pelangi')
    b.counters.power = 3
    const r = run(m, i)
    play(m.encounterIce(i), (d) => {
      assert.ok(!/bypass/i.test(d.prompt ?? ''))
      if (d.prompt === 'Enter Funhouse?') return 1
      if (d.prompt?.startsWith('Which subtype')) {
        assert.equal(label(d, /fracter/), -1)
        return label(d, new RegExp(type))
      }
      const activate = d.options.findIndex((o) => o.id === p.id)
      return activate >= 0 ? activate : next(d)
    })
    assert.equal(p.counters.virus, 1)
    assert.equal(r.flags.bypass, 0)
  }
})
test('NRDB 390 433 · Type selection expires with the encounter and Saisentan’s extra damage does not recurse (fixture)', () => {
  for (const id of ['engram_flush', 'saisentan']) {
    const m = F(),
      ice = rez(m, id)
    for (let i = 0; i < 12; i++) add(m, 'sure_gamble')
    if (id === 'saisentan')
      put(
        m,
        mock('docklands_pass', {
          on: {
            encounter: function* (g) {
              g.run!.subs.push({
                label: 'Added net damage',
                effect: function* (g, p) {
                  yield* g.damage(1, 'net', p)
                },
                fired: false,
                broken: false,
              })
            },
          },
        }),
      )
    run(m, ice)
    play(m.encounterIce(ice))
    assert.equal(m.runner.discard.length, id === 'saisentan' ? 8 : 2)
    fire(m, ice)
    assert.equal(m.runner.discard.length, id === 'saisentan' ? 9 : 2)
  }
})
test('NRDB 393 448 · A copied subroutine reads and trashes the ice that gained it (fixture)', () => {
  const m = F(),
    loot = rez(m, 'loot_box'),
    col = rez(m, 'colossus'),
    copy = rez(m, 'palisade')
  copy.counters.advancement = 3
  play(m.subs(col)[0].effect(m, copy))
  assert.equal(m.runner.tags, 2)
  play(m.subs(loot)[1].effect(m, copy))
  assert.equal(copy.zone, 'discard')
  assert.equal(loot.zone, 'installed')
})
test('NRDB 396 447 1179 · Limits on printed subroutines exclude gained subroutines (fixture)', () => {
  for (const id of ['afshar', 'akhet', 'semak_samun']) {
    const m = F(),
      ice = rez(m, id),
      p = put(m, 'mayfly')
    ice.counters.advancement = 3
    const r = run(m, ice)
    r.subs.push({ ...r.subs[0], native: false })
    play(m.breakSubs(p, 3, true))
    assert.ok(r.subs.at(-1)?.broken)
    assert.equal(r.subs.filter((s) => s.native && s.broken).length, id === 'semak_samun' ? 0 : 1)
  }
})
test('NRDB 397 · Sandstone’s counters cannot pay a Runner virus cost (fixture)', () => {
  const m = F(),
    ice = rez(m, 'sandstone')
  ice.counters.virus = 4
  put(m, 'the_nihilist')
  play(m.emit('turnStart'), () => assert.fail('No spendable virus counters'))
  assert.equal(ice.counters.virus, 4)
})
test('NRDB 403 · Gachapon sets aside faceup before install and shuffles up to three of the remainder', () => {
  for (const size of [2, 6]) {
    const m = F(),
      tool = put(m, 'gachapon')
    m.runner.deck.length = size - 1
    const p = add(m, 'leech', 'deck')
    put(
      m,
      mock('docklands_pass', {
        on: {
          install: function* (g, _q, t) {
            if (t !== p) return
            assert.equal(g.runner.deck.length, 0)
            assert.equal(g.runner.other.filter((t) => t.zone === 'aside' && t.faceup).length, size - 1)
            g.shuffle('runner')
          },
        },
      }),
    )
    use(m, tool)
    assert.equal(m.runner.deck.length, Math.min(3, size - 1))
    assert.equal(p.zone, 'installed')
  }
})
test('NRDB 404 · Keiko sees itself unless a companion paid for the install', () => {
  for (const spend of [true, false]) {
    const m = F(),
      poemu = put(m, 'paladin_poemu')
    m.serial++
    m.flags = {}
    poemu.counters.credit = +spend
    const p = add(m, 'keiko')
    play(m.install(p))
    assert.equal(m.runner.credits, 31 - p.card.cost!)
    assert.equal(poemu.counters.credit, 0)
  }
})
test('NRDB 408 · Boomerang tracks an installed object and returns any heap copy on success (fixture)', () => {
  const m = F(),
    ice = rez(m, 'palisade'),
    tool = put(m, 'boomerang')
  ice.rezzed = false
  play(m.rez(ice))
  const r = run(m, ice)
  r.phase = 'encounter-ice'
  assert.ok(options(m, tool, r.phase).length)
  play(m.uninstall(ice, 'hand'))
  play(m.install(ice, 'rd'))
  play(m.rez(ice))
  assert.equal(options(m, tool, r.phase).length, 0)
  // Turning faceup without an install trigger leaves no chosen ice.
  tool.marks = {}
  use(m, tool, r.phase)
  m.move(tool, 'other')
  const copy = add(m, 'boomerang', 'discard')
  r.successful = true
  play(m.emit('runEnd'))
  assert.equal(copy.zone, 'deck')
})
test('NRDB 409 · Safecracker adds just one access with two stealth credits available', () => {
  const m = F()
  put(m, 'mu_safecracker')
  const pool = put(m, 'mantle')
  pool.counters.credit = 2
  const r = run(m)
  play(m.emit('success'))
  assert.equal(r.flags['bonus:hq'], 1)
  assert.equal(pool.counters.credit, 1)
})
test('NRDB 410 411 · Q-Loop charges the install cost and Swift awards the click before run start', () => {
  const m = F(),
    q = put(m, 'prognostic_q_loop'),
    p = add(m, 'swift', 'deck')
  use(m, q)
  assert.equal(m.runner.credits, 29 - p.card.cost!)
  const before = m.runner.clicks
  let checked = false
  play(m.play(add(m, 'jailbreak')), (d) => {
    if (m.run) {
      assert.equal(m.runner.clicks, before + 1)
      checked = true
    }
    return next(d)
  })
  assert.ok(checked)
})
test('NRDB 417 1123 · Simulchip can activate without a target and reinstall the program trashed to pay (fixture)', () => {
  const m = F(),
    p = put(m, 'simulchip'),
    b = put(m, 'gauss')
  use(m, p)
  assert.equal(b.zone, 'installed')
  assert.equal(p.zone, 'discard')
  const second = put(m, 'simulchip')
  use(m, second)
  assert.equal(second.zone, 'discard')
  assert.equal(b.zone, 'installed')
})
test('NRDB 422 · Buffer Drive skips played and discarded events, but may recycle a grip loss before its payout (fixture)', () => {
  const m = F()
  put(m, 'buffer_drive')
  const e = add(m, 'sure_gamble'),
    discard = add(m, 'sure_gamble')
  play(m.play(e))
  m.move(discard, 'discard')
  assert.deepEqual(m.runner.discard, [e, discard])
  const fund = add(m, 'strike_fund'),
    pool = m.runner.credits
  play(m.trash(fund), (d) => (d.prompt?.startsWith('Resolve') ? label(d, /Buffer Drive/) : next(d)))
  assert.equal(m.runner.deck.at(-1), fund)
  assert.equal(m.runner.credits, pool)
})
test('NRDB 428 · Týr grants a click before the last break trashes it (fixture)', () => {
  const m = F(),
    ice = rez(m, 'tyr')
  put(
    m,
    mock('docklands_pass', {
      on: {
        fullBreak: function* (g) {
          yield* g.trash(ice)
        },
      },
    }),
  )
  run(m, ice)
  play(m.encounterIce(ice), (d) => {
    const i = d.options.findIndex((o) => o.kind === 'runner-ability')
    return i >= 0 ? i : next(d)
  })
  assert.equal(ice.zone, 'discard')
  assert.equal(m.flags.nextClicks, 3)
})
test('NRDB 434 · A forced encounter ending the run also ends Konjin at the original position', () => {
  const m = F(),
    psi = rez(m, 'konjin')
  rez(m, 'palisade', 'rd')
  const r = run(m, psi)
  play(m.encounterIce(psi), (d) => (d.prompt?.startsWith('Psi game') ? +(d.side === 'corp') : next(d)))
  assert.equal(r.ice, psi)
  assert.equal(r.position, 1)
  assert.ok(r.ended)
  assert.ok(!r.flags.passed)
})
test('NRDB 440 · Gold Farmer resolves per broken subroutine unless the active Runner trashes it first (fixture)', () => {
  for (const batch of [1, 2])
    for (const active of ['corp', 'runner'] as const) {
      const m = F(),
        ice = rez(m, 'gold_farmer'),
        p = put(m, 'gauss')
      put(
        m,
        mock('docklands_pass', {
          on: {
            fullBreak: function* (g) {
              yield* g.trash(ice)
            },
          },
        }),
      )
      run(m, ice)
      m.active = active
      for (let i = 0; i < 2; i += batch) play(m.breakSubs(p, batch, true))
      assert.equal(ice.zone, 'discard')
      assert.equal(m.runner.credits, 30 - (active === 'corp' ? 2 : 2 - batch))
    }
})

test('NRDB 418 · Cordyceps can swap into a restricted bioroid slot only with a currently rezzed bioroid (fixture)', () => {
  for (const id of ['unrezzed', 'ansel_1_0', 'palisade']) {
    const m = F(),
      slot = rez(m, mock('regolith_mining_license', { iceSlot: 'bioroid' }), 'new')
    const hosted = add(m, 'bran_1_0')
    m.host(slot, hosted, false)
    hosted.zone = 'installed'
    const from = id === 'unrezzed' ? put(m, 'ansel_1_0', 'hq') : rez(m, id)
    put(m, 'cordyceps')
    run(m, from)
    play(m.emit('success'))
    if (id === 'ansel_1_0') {
      assert.ok(from.rezzed)
      assert.equal(from.host, slot)
      assert.equal(m.servers[0].ice[0], hosted)
    } else {
      assert.equal(hosted.host, slot)
      assert.equal(m.servers[0].ice[0], from)
    }
  }
})
