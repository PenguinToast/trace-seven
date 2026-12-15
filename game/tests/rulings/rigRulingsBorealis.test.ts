import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { sabotage } from '../../engine/cards/shared/events.ts'
import {
  fixture as F,
  add,
  put,
  rez,
  options,
  use,
  run,
  fire,
  mock,
  play,
  label,
  next,
  dynamic,
} from './rigCases.ts'

test('NRDB 641 642 647 648 · Virtuoso separates Jailbreak and Zahya from HQ while Twinning and Docklands work on the new breach', () => {
  const m = F(undefined, 'zahya_sadeghi_versatile_smuggler')
  put(m, 'virtuoso')
  put(m, 'docklands_pass')
  const twin = put(m, 'the_twinning')
  twin.counters.power = 4
  m.flags['mark:rd'] = 1
  for (let i = 0; i < 7; i++) add(m, 'hedge_fund')
  const servers: string[] = []
  put(
    m,
    mock('docklands_pass', {
      on: {
        access: function* (g) {
          servers.push(g.run!.server)
        },
      },
    }),
  )
  play(m.play(add(m, 'jailbreak')), (d) => {
    if (label(d, /^R&D$/) >= 0) return label(d, /^R&D$/)
    if (d.focus === twin) return d.options.findIndex(a => a.mode === 2)
    return next(d)
  })
  assert.deepEqual(servers, ['rd', 'rd', 'rd', 'rd', 'hq', 'hq', 'hq', 'hq'])
  for (const seat of ['runner', 'corp'] as const) {
    const accesses = m.project(seat).log.filter(row => row.startsWith('Access '))
    // R&D is private. Neither event nor console owns the individual breach accesses.
    assert.deepEqual(accesses, Array(seat === 'runner' ? 8 : 4).fill('Access Hedge Fund'))
  }
  assert.deepEqual(m.project('runner').log.filter(row => /^(Breach |Runner gains .* extra access)/.test(row)), [
    'Runner gains 1 extra access · Jailbreak', 'Breach HQ · Virtuoso', 'Runner gains 1 extra access · Docklands Pass',
  ])
  assert.equal(m.runner.credits, 34)
  assert.equal(twin.counters.power, 0)
})
test('NRDB 643 644 645 · Virtuoso requires success once per turn, even across a replacement breach fixture and reinstall', () => {
  const m = F(),
    ice = rez(m, 'palisade', 'rd')
  put(m, 'virtuoso')
  m.flags['mark:rd'] = 1
  play(m.makeRun('rd'))
  assert.ok(!m.flags['breach:hq'])
  play(m.trash(ice))
  put(
    m,
    mock('red_team', {
      on: {
        success: function* (g) {
          g.gain('runner', 2)
          g.run!.flags.noBreach = 1
        },
      },
    }),
  )
  play(m.makeRun('rd'))
  assert.equal(m.runner.credits, 32)
  assert.equal(m.flags['breach:hq'], 1)
  assert.ok(!m.flags['breach:rd'])
  put(m, 'virtuoso')
  play(m.makeRun('rd'))
  assert.equal(m.flags['breach:hq'], 1)
})
test('NRDB 646 · Ending a forced encounter during Virtuoso’s off-run breach leaves further accesses intact (fixture)', () => {
  const m = F(),
    ice = rez(m, 'palisade')
  put(m, 'virtuoso')
  put(m, 'docklands_pass')
  m.flags['mark:rd'] = 1
  let n = 0
  const force = mock('hedge_fund', {
    access: function* (g) {
      n++
      assert.ok(g.run!.flags.offRun)
      yield* g.encounterIce(ice)
    },
  })
  add(m, force)
  add(m, force)
  play(m.makeRun('rd'))
  assert.equal(n, 2)
})
test('NRDB 651 · Revolver’s power ability pays a counter without triggering a trash reward fixture', () => {
  const m = F(),
    b = put(m, 'revolver')
  put(
    m,
    mock('red_team', {
      on: {
        trash: function* (g) {
          g.gain('runner', 1)
        },
      },
    }),
  )
  const r = run(m, rez(m, 'karuna'))
  r.phase = 'encounter-ice'
  r.boosts[b.uid] = 10
  use(
    m,
    b,
    r.phase,
    next,
    options(m, b, r.phase).findIndex((o) => o.label.includes('counter')),
  )
  assert.equal(b.counters.power, 5)
  assert.equal(m.runner.credits, 30)
  assert.equal(b.zone, 'installed')
})
test('NRDB 667 736 · Rigging Up can charge an on-install counter after the install completes', () => {
  for (const id of ['hyperbaric', 'time_bomb']) {
    const m = F()
    m.flags.success = 1
    m.flags['success:hq'] = 1
    const p = add(m, id)
    play(m.play(add(m, 'rigging_up')))
    assert.equal(p.counters.power, 2)
  }
})
test('NRDB 677 678 688 725 · Run-dependent rez effects work away from approach, Stavka expires outside a run', () => {
  for (const id of ['hakarl_1_0', 'wave', 'anemone', 'stavka']) {
    const m = F(),
      cost = rez(m, 'palisade'),
      p = put(m, id, 'hq')
    add(m, 'hedge_fund')
    const found = add(m, 'karuna', 'deck')
    play(m.draw('runner', 3))
    run(m, cost)
    play(m.rez(p))
    if (id === 'hakarl_1_0') assert.ok(!cost.rezzed && m.blockedIceSubtypes?.has('bioroid'))
    if (id === 'wave') assert.equal(found.zone, 'hand')
    if (id === 'anemone') assert.equal(m.runner.hand.length, 1)
    if (id === 'stavka') {
      assert.equal(m.strength(p), p.card.strength! + 5)
      m.run = undefined
      const other = rez(m, 'stavka')
      assert.equal(p.zone, 'discard')
      assert.equal(m.strength(other), other.card.strength)
    }
  }
})
test('NRDB 689 · Ivik gains code gate but cannot discount its own rez before becoming active (fixture)', () => {
  const m = F(),
    p = put(m, 'ivik', 'hq')
  put(m, 'chromatophores')
  assert.ok(m.subtype(p, 'code gate'))
  play(m.rez(p))
  assert.equal(m.corp.credits, 30 - p.card.cost!)
  assert.equal(registry.ivik.cost!(m, p), -1)
})
test('NRDB 698 · Spending Mestnichestvo’s last advancement prevents an advanced-ice trigger fixture', () => {
  const m = F(),
    ice = rez(m, 'mestnichestvo')
  ice.counters.advancement = 1
  let count = 0
  put(
    m,
    mock('docklands_pass', {
      when: { encounterEnd: (g, p, t) => !!t?.counters.advancement },
      on: {
        encounterEnd: function* () {
          count++
        },
      },
    }),
  )
  run(m, ice)
  play(m.encounterIce(ice))
  assert.equal(ice.counters.advancement, 0)
  assert.equal(count, 0)
})
test('NRDB 737 738 739 740 741 747 748 749 750 751 · Sabotage picks before the simultaneous Corp trash and exhausts whichever pile is short', () => {
  for (const [hand, deck] of [
    [3, 4],
    [1, 2],
    [1, 1],
    [0, 1],
  ]) {
    const m = F()
    put(m, 'demolisher')
    m.corp.deck.length = deck
    for (let i = 0; i < hand; i++) add(m, 'hedge_fund')
    play(sabotage(m, 2), (d) => {
      assert.equal(m.corp.discard.length, 0)
      assert.ok(d.options.every((o) => !o.card || m.corp.hand.some((c) => c.uid === o.card)))
      if (deck === 1) assert.equal(label(d, /Decline/), -1)
      return 0
    })
    assert.equal(m.corp.discard.length, Math.min(2, hand + deck))
    assert.equal(new Set(m.corp.discard.map((p) => p.marks.trashBatch)).size, 1)
    assert.ok(m.corp.discard.every((p) => p.marks.byCorp))
    assert.equal(m.runner.credits, 30)
  }
})
test('NRDB 742 744 940 941 · Hush takes precedence over the host’s blanking effect; Saci uses activity after each change (fixture)', () => {
  const m = F(),
    ice = put(m, mock('palisade', { suppressHosted: true }), 'hq')
  put(m, 'saci')
  play(m.rez(ice))
  assert.equal(m.runner.credits, 30)
  ice.rezzed = false
  play(m.emit('derez', ice))
  assert.equal(m.runner.credits, 33)
  put(m, 'hush')
  play(m.rez(ice))
  assert.equal(m.runner.credits, 36)
})
test('NRDB 743 745 · Hush cannot target prohibited hosts, and blanks variable strength on an eligible host (fixture)', () => {
  const m = F()
  rez(m, mock('palisade', { noHost: true }))
  const h = add(m, 'hush')
  assert.ok(!m.canInstall(h))
  const p = rez(
    m,
    mock(
      'tithe',
      {
        strength: () => 4,
        subs: [
          function* (g, p) {
            g.gain('corp', g.strength(p))
          },
        ],
      },
      { strength: null },
    ),
  )
  assert.equal(m.strength(p), 4)
  play(m.install(h))
  assert.equal(h.host, p)
  assert.equal(m.strength(p), 0)
  fire(m, p)
  assert.equal(m.corp.credits, 30)
})
test('NRDB 759 · Ansel’s click break enables Poison Vial (fixture)', () => {
  const m = F(),
    ice = rez(m, 'ansel_1_0'),
    vial = put(m, 'poison_vial')
  const r = run(m, ice)
  play(m.encounterIce(ice), (d) => {
    const i = d.options.findIndex((o) => o.id === vial.id)
    const click = d.options.findIndex((o) => o.kind === 'runner-ability')
    return i >= 0 ? i : click >= 0 ? click : next(d)
  })
  assert.ok(r.subs.every((s) => s.broken))
  assert.equal(m.runner.clicks, 3)
  assert.equal(vial.counters.power, 2)
})
test('NRDB 760 761 769 · WAKE damage can be prevented; Basilar changes future allotment and Tremolo floors cost at zero (fixture)', () => {
  const m = F()
  put(
    m,
    mock('docklands_pass', {
      on: {
        beforeDamage: function* (g) {
          g.flags['damage:meat'] = 0
        },
      },
    }),
  )
  put(m, 'wake_implant_v2a_jrj')
  play(m.draw('runner', 3))
  put(m, 'basilar_synthgland_2kvj')
  assert.equal(m.runner.clicks, 4)
  assert.equal(m.mod('clicks', undefined, 'runner'), 1)
  put(m, 'hippocampic_mechanocytes')
  put(m, 'pan_weave')
  const b = put(m, 'tremolo'),
    ice = rez(m, 'palisade')
  const r = run(m, ice)
  r.boosts[b.uid] = 5
  m.runner.credits = 0
  play(m.encounterIce(ice), dynamic)
  assert.ok(r.subs[0].broken)
  assert.equal(m.runner.credits, 0)
})
test('NRDB 770 775 · Flux Capacitor and Orca charge cards already holding multiple counters', () => {
  const m = F(),
    ice = rez(m, 'karuna'),
    b = put(m, 'orca'),
    cell = put(m, 'poison_vial')
  put(m, 'flux_capacitor')
  run(m, ice)
  play(m.breakSubs(b, 2, true))
  assert.equal(cell.counters.power, 5)
})
test('NRDB 772 773 774 · A facedown Nanuq stays installed then enters heap; a faceup removal still counts as a trash (fixture)', () => {
  for (const faceup of [true, false]) {
    const m = F(),
      p = put(m, 'nanuq')
    put(
      m,
      mock('docklands_pass', {
        on: {
          trash: function* (g) {
            yield* g.draw('runner', 1)
          },
        },
      }),
    )
    p.faceup = faceup
    assert.ok(m.installed('runner').includes(p))
    play(m.trash(p))
    assert.equal(p.zone, faceup ? 'other' : 'discard')
    assert.equal(m.runner.hand.length, 1)
  }
})
test('NRDB 776 777 779 · World Tree sees success, resolves the trash before searching, and cannot match a facedown type (fixture)', () => {
  for (const facedown of [true, false]) {
    const m = F(),
      old = put(m, 'leech')
    put(m, 'world_tree')
    put(
      m,
      mock('docklands_pass', {
        when: { trash: (g, p, t) => t?.id === 'leech' },
        on: {
          trash: function* (g) {
            yield* g.draw('runner', 1)
          },
        },
      }),
    )
    const replacement = add(m, mock('gauss', { playRestriction: g => g.flags['success:hq'] ? undefined : { key: 'Requires HQ' } }), 'deck')
    const top = add(m, 'gauss', 'deck')
    old.faceup = !facedown
    play(m.makeRun('hq'))
    assert.equal(old.zone, 'discard')
    assert.equal(top.zone, 'hand')
    assert.equal(replacement.zone, facedown ? 'deck' : 'installed')
  }
})
test('NRDB 778 · World Tree checks memory before a console replacement', () => {
  const m = F(),
    console = put(m, 't400_memory_diamond')
  put(m, 'world_tree')
  while (m.memory() < m.maxMemory()) put(m, 'unity')
  const fresh = add(m, 'dzmz_optimizer', 'deck')
  play(m.makeRun('hq'), (d) => (d.prompt?.startsWith('Free memory') ? label(d, /Unity/) : next(d)))
  assert.equal(console.zone, 'discard')
  assert.equal(fresh.zone, 'installed')
  assert.equal(m.memory(), 4)
})
test('NRDB 782 · A hosted Matryoshka is excluded from installed-card costs (fixture)', () => {
  const m = F(),
    host = put(m, 'matryoshka'),
    copy = add(m, 'matryoshka')
  use(m, host)
  assert.deepEqual(m.hosted(host), [copy])
  assert.deepEqual(m.installed('runner'), [host])
})
test('NRDB 798 · Hafrún prevents all breaks by its target, including a bonus break ability fixture', () => {
  const m = F(),
    b = put(m, 'echelon'),
    ice = put(m, 'hafrun', 'hq')
  add(m, 'hedge_fund')
  const r = run(m, ice)
  play(m.rez(ice))
  play(m.breakSubs(b, 1))
  assert.ok(m.run?.flags['noBreak' + b.uid])
  assert.ok(!r.subs.some((s) => s.broken))
})
test('NRDB 799 · Vampyronassa can draw zero', () => {
  const m = F(),
    ice = rez(m, 'vampyronassa')
  const draw = m.subs(ice)[3].effect(m, ice)
  const choice = draw.next()
  assert.ok(!choice.done && choice.value.side === 'corp')
  const none = choice.value.options.findIndex(o => o.mode === 0)
  assert.ok(none >= 0)
  assert.ok(draw.next(none).done)
  assert.equal(m.corp.hand.length, 0)
})
test('NRDB 758 808 · Klevetnik blanks Bankhar’s pending subroutine replacement', () => {
  const m = F(),
    bank = put(m, 'tsakhia_bankhar_gantulga'),
    ice = put(m, 'klevetnik', 'hq')
  play(m.emit('turnStart'))
  const r = run(m, ice)
  play(m.rez(ice))
  play(m.encounterIce(ice))
  assert.ok(bank.marks.muted)
  assert.ok(r.ended)
})
