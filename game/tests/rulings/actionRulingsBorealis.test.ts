import {
  test,
  assert,
  cards,
  registry,
  fixture,
  create,
  advance,
  installed,
  label,
  choose,
  chooseAbility,
  play,
  pile,
  inRun,
  proxy,
  use,
} from './actionCases.ts'
import { mark, sabotage } from '../../engine/cards/shared/events.ts'

test('NRDB 443 523 · Ganked stays at the server and Karunā can interrupt the remaining breach', () => {
  const g = fixture(),
    a = installed(g, 'offworld_office', 'new'),
    q = installed(g, 'ganked', a.server)
  const t = installed(g, 'karuna', a.server)
  const r = inRun(g, a.server!, { successful: true })
  pile(g, 'sure_gamble', 4, 'hand')
  advance(g.breach(r.server), (d) => {
    if (d.prompt?.includes('Jack out')) {
      assert.equal(r.position, 0)
      assert.equal(q.zone, 'discard')
      return 0
    }
    return label(d, 'Ganked') ?? label(d, t.card.title)
  })
  assert.equal(r.ended, true)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(a.zone, 'installed')
})
test('NRDB 596 598 604 606 607 612 · Sabotage exhausts available sources in one blind Corp trash batch', () => {
  for (const [hq, rd] of [
    [1, 1],
    [0, 1],
    [1, 4],
    [4, 1],
  ]) {
    const g = fixture()
    installed(g, 'demolisher')
    pile(g, 'hedge_fund', hq, 'hand')
    pile(g, 'palisade', rd)
    advance(sabotage(g, 2), (d) => {
      assert.equal(g.corp.discard.length, 0)
      assert.ok(!d.options.some((o) => o.id === 'palisade'))
      if (hq === 1) return 0
    })
    assert.equal(g.corp.discard.length, Math.min(2, hq + rd))
    assert.equal(new Set(g.corp.discard.map((q) => q.marks.trashBatch)).size, 1)
    assert.equal(g.runner.credits, 20)
  }
  const g = fixture()
  installed(g, 'demolisher')
  installed(g, 'avgustina_ivanovskaya')
  pile(g, 'hedge_fund', 5)
  installed(g, 'conduit')
  assert.equal(g.corp.discard.length, 1)
  play(g, 'chastushka')
  assert.equal(g.corp.discard.length, 5)
  assert.equal(g.runner.credits, 17)
})
test('NRDB 597 603 605 608 · Running Hot is legal even at lethal hand sizes and core payment cannot be prevented', () => {
  const g = fixture(),
    q = create(g, 'cleaver')
  proxy(g, 'runner', {
    on: {
      beforeDamage: function* () {
        assert.fail('prevention window')
      },
    },
  })
  g.runner.core = 5
  const p = play(g, 'running_hot')
  assert.equal(q.marks.damage, 1)
  assert.ok(!p.marks.damage)
  assert.equal(g.runner.core, 6)
  const hot = create(g, 'running_hot')
  assert.ok(g.canPlay(hot))
  assert.throws(() => advance(g.play(hot)))
  assert.equal(g.reason, 'Flatline')
})
test('NRDB 610 670 · Labor Rights fixture draws from Scarring between trash and shuffle instructions, unlike discard', () => {
  const g = fixture(),
    q = create(g, 'steelskin_scarring')
  pile(g, 'sure_gamble', 4)
  g.move(q, 'discard')
  advance(g.emit('discard'))
  assert.equal(g.runner.hand.length, 0)
  g.move(q, 'deck')
  advance(g.trashMany(g.runner.deck.slice(0, 3), 'runner'))
  assert.equal(g.runner.hand.length, 2)
  assert.ok(g.runner.discard.includes(q))
  g.move(q, 'deck')
  g.shuffle('runner')
  advance(g.draw('runner', 1))
  assert.ok(g.runner.hand.includes(q))
})
test('NRDB 613 614 615 618 1334 1335 · Light the Fire trashes hidden blocked agendas and blanks root abilities before any breach replacement fixture', () => {
  for (const replace of [true, false]) {
    const g = fixture(),
      a = installed(g, 'bellona', 'new'),
      s = a.server!,
      ask = installed(g, 'manegarm_skunkworks', s)
    advance(g.install(create(g, 'palisade'), s))
    const p = installed(g, 'light_the_fire')
    create(g, 'sure_gamble')
    proxy(g, 'runner', {
      on: {
        runStart: function* (g) {
          assert.ok(!g.activeCards('corp').includes(ask))
          g.run!.protectedTitles = new Map([['bellona', 'perfect_recall']])
        },
        replaceBreach: function* (g) {
          if (replace) {
            assert.equal(a.zone, 'discard')
            g.run!.flags.noBreach = 1
            g.gain('runner', 2)
          }
        },
      },
    })
    use(g, p)
    assert.ok(a.marks.runnerTrash)
    assert.ok(!g.runner.scored.length)
    assert.equal(!!g.flags['breach:' + s], !replace)
    assert.equal(g.runner.credits, replace ? 22 : 20)
  }
})
test('NRDB 616 1367 · Light the Fire suppresses Luana through uninstall and removes hosted root cards too (host fixture)', () => {
  const g = fixture(),
    host = installed(g, 'luana_campos', 'new')
  host.counters.hostedBadPub = 2
  const q = installed(g, 'manegarm_skunkworks', host.server)
  q.host = host
  const p = installed(g, 'light_the_fire')
  create(g, 'sure_gamble')
  use(g, p)
  assert.equal(g.corp.badPub, 0)
  assert.equal(q.zone, 'discard')
  assert.ok(q.marks.runnerTrash)
  assert.equal(q.marks.trashBatch, host.marks.trashBatch)
})
test('NRDB 617 1350 · Light the Fire follows the attacked server and checks current location continuously', () => {
  const g = fixture(),
    a = installed(g, 'manegarm_skunkworks', 'new'),
    b = installed(g, 'increased_drop_rates', 'hq')
  const s = g.servers.at(-1)!
  proxy(g, 'corp', {
    on: {
      runStart: function* (g) {
        assert.ok(!g.activeCards('corp').includes(a))
        s.root.splice(s.root.indexOf(a), 1)
        g.servers[1].root.push(a)
        a.server = 'rd'
        assert.ok(g.activeCards('corp').includes(a))
        g.run!.server = 'hq'
        g.run!.flags.redirected = 1
      },
    },
  })
  const t = create(g, 'offworld_office'),
    p = installed(g, 'light_the_fire')
  create(g, 'sure_gamble')
  use(g, p)
  assert.equal(b.zone, 'discard')
  assert.ok(g.runner.scored.includes(t))
})
test('NRDB 619 620 621 622 625 · Twinning looks at the source zone when paying, including out-of-run boosts (recurring credit fixture)', () => {
  for (const zone of ['identity', 'installed', 'event', 'install-cost']) {
    const g = fixture()
    if (zone === 'install-cost') {
      const p = installed(g, 'paladin_poemu')
      p.counters.credit = 3
      const tw = create(g, 'the_twinning')
      advance(g.install(tw))
      assert.ok(!tw.counters.power)
      assert.equal(p.counters.credit, 0)
      continue
    }
    const tw = installed(g, 'the_twinning'),
      b = installed(g, 'hyperbaric')
    if (zone === 'event') {
      installed(g, 'manegarm_skunkworks', 'hq')
      play(g, 'overclock', choose('Pay 5'))
      assert.ok(g.flags.success)
      assert.equal(g.runner.credits, 20 - cards.overclock.cost!)
    } else {
      const q = zone === 'identity' ? g.runner.identity : installed(g, 'touchstone')
      q.id = 'test:recurring'
      registry[q.id] = { creditFor: () => true }
      q.counters.credit = 2
      use(g, b)
      assert.equal(q.counters.credit, 0)
      assert.equal(b.counters.power, 2)
    }
    assert.equal(tw.counters.power || 0, +(zone === 'installed'))
  }
})
test('NRDB 623 · Each of two Virtuoso breaches gets a separate Twinning allocation', () => {
  const g = fixture(),
    t = installed(g, 'the_twinning')
  installed(g, 'virtuoso')
  g.flags['mark:rd'] = 1
  t.counters.power = 4
  pile(g, 'hedge_fund', 5)
  pile(g, 'hedge_fund', 5, 'hand')
  let accessed = 0
  proxy(g, 'runner', {
    on: {
      access: function* () {
        accessed++
      },
    },
  })
  advance(g.makeRun('rd'), (d) => (d.prompt?.startsWith('Spend power') ? d.options.length - 1 : undefined))
  assert.equal(accessed, 6)
  assert.equal(t.counters.power, 0)
})
test('NRDB 630 631 632 652 653 654 · Marks persist through uninstall and ignore successes before identification', () => {
  const g = fixture()
  installed(g, 'virtuoso')
  const p = installed(g, 'backstitching')
  assert.ok(!Object.keys(g.flags).some((k) => k.startsWith('mark:')))
  advance(g.makeRun('rd'))
  g.random = () => 1
  play(g, 'carpe_diem')
  assert.equal(g.flags['success:rd'], 2)
  assert.equal(g.flags.markSuccess, 1)
  assert.equal(g.flags['breach:hq'], 1)
  advance(g.trash(p))
  g.random = () => 0
  assert.equal(mark(g), 'rd')
})
test('NRDB 655 · Backstitching can bypass an off-server encounter on a marked run', () => {
  const g = fixture(),
    p = installed(g, 'backstitching'),
    t = installed(g, 'palisade', 'rd')
  g.flags['mark:hq'] = 1
  const r = inRun(g)
  advance(g.encounterIce(t))
  assert.equal(p.zone, 'discard')
  assert.equal(r.ended, false)
})
test('NRDB 633 634 635 636 · Pinhole access and Ganked encounter preserve the attacked server without a breach (server ability fixture)', () => {
  const g = fixture(),
    p = installed(g, 'ganked', 'new'),
    ice = installed(g, 'palisade', p.server)
  let encountered = false
  proxy(g, 'corp', {
    on: {
      encounter: function* (g, _, t) {
        assert.equal(g.run!.server, 'archives')
        assert.equal(t, ice)
        assert.notEqual(g.run!.server, t!.server)
        encountered = true
      },
      breach: function* () {
        assert.fail('unexpected breach')
      },
    },
  })
  play(g, 'pinhole_threading', (d) => label(d, 'Archives') ?? label(d, 'Palisade'))
  assert.ok(encountered)
  assert.ok(g.flags.accessed)
  const log = g.project('runner').log
  assert.ok(log.includes('Access Ganked! · Pinhole Threading'))
  assert.ok(log.includes('Encounter Palisade · Ganked!'))
})
test('NRDB 637 · Cezve pays a remote trash cost during Pinhole on a central', () => {
  const g = fixture(),
    p = installed(g, 'nico_campaign', 'new'),
    b = installed(g, 'cezve')
  play(g, 'pinhole_threading', choose('Trash'))
  assert.equal(p.zone, 'discard')
  assert.equal(b.counters.credit, 0)
})
test('NRDB 656 889 · No Free Lunch cannot interrupt Ping or take priority before B-1001', () => {
  const g = fixture(),
    p = installed(g, 'no_free_lunch')
  const stop = chooseAbility(installed(g, 'b_1001', 'new'))
  advance(g.install(create(g, 'ping'), 'hq'))
  let paid = false
  advance(g.makeRun('hq'), (d) => {
    if (g.runner.tags) {
      assert.equal(d.side, 'corp')
      paid = true
      return stop(d)
    }
    return label(d, 'Rez Ping')
  })
  assert.ok(paid)
  assert.ok(!g.flags.success)
  assert.equal(p.zone, 'installed')
})
test('NRDB 658 · Deep Dive offers one extra access even with clicks left', () => {
  const g = fixture()
  for (const s of g.servers) g.flags['success:' + s.id] = 1
  pile(g, 'offworld_office', 8)
  play(g, 'deep_dive', choose('Offworld'))
  assert.equal(g.runner.scored.length, 2)
  assert.equal(g.corp.deck.length, 6)
  assert.equal(g.runner.clicks, 2)
})
test('NRDB 659 660 661 662 · Into the Depths counts repeated passes including unrezzed and later removed ice', () => {
  const g = fixture(),
    p = installed(g, 'hyperbaric')
  p.counters.power = 2
  installed(g, 'letheia_nisei', 'hq')
  const ice = create(g, 'palisade')
  advance(g.install(ice, 'hq'))
  proxy(g, 'runner', {
    on: {
      passIce: function* (g) {
        if (g.run!.flags.passed === 2) yield* g.trash(ice)
      },
    },
  })
  const e = play(g, 'into_the_depths', (d) => {
    if ((d.options[0]?.pickPurpose === 'psiBid' && d.side === 'corp') || d.options[0]?.pickPurpose === 'jackOut') return 1
    return label(d, 'Charge') ?? label(d, 'Hyperbaric') ?? label(d, 'Gain 4')
  })
  assert.equal(ice.zone, 'discard')
  assert.equal(p.counters.power, 3)
  assert.equal(g.runner.credits, 24 - e.card.cost!)
})
test('NRDB 663 664 665 668 669 771 · Charge after install requires an existing counter and permits multiple counters', () => {
  const g = fixture(),
    h = create(g, 'hyperbaric')
  play(g, 'rigging_up')
  assert.equal(h.counters.power, 2)
  const q = create(g, 'cleaver')
  play(g, 'rigging_up')
  assert.ok(!q.counters.power)
  use(g, installed(g, 'stoneship_chart_room'), choose('Hyperbaric'), 1)
  assert.equal(h.counters.power, 3)
  installed(g, 'daeg_first_net_cat')
  advance(g.emit('steal'), choose('Hyperbaric'))
  assert.equal(h.counters.power, 4)
  const room = installed(g, 'stoneship_chart_room')
  pile(g, 'sure_gamble', 5, 'hand')
  pile(g, 'cleaver', 2)
  advance(g.window('end-window'), chooseAbility(room, 'draw'))
  assert.equal(g.runner.hand.length, 7)
})
test('NRDB 679 · Big Deal can score before terminal closes the action phase, subject to eligibility', () => {
  for (const eligible of [true, false]) {
    const g = fixture('corp'),
      a = installed(g, 'offworld_office', 'new')
    g.flags.noScore = +!eligible
    const p = play(g, 'big_deal')
    assert.equal(g.corp.scored.includes(a), eligible)
    assert.equal(g.project('runner').log.includes('Corp scores Offworld Office · 2 points · Big Deal'), eligible)
    assert.equal(g.corp.clicks, 0)
    assert.equal(p.zone, 'other')
  }
})
test('NRDB 690 691 692 947 · Mitosis permits zero installs and respects A Teia between instructions', () => {
  for (const teia of [true, false]) {
    const g = fixture('corp')
    if (teia) g.corp.identity.id = 'a_teia_ip_recovery'
    const p = create(g, 'mitosis')
    // CR 25.04 removed the no-change restriction cited by the earlier ruling.
    assert.ok(g.canPlay(p))
    const list = pile(g, 'nico_campaign', 3, 'hand')
    advance(g.play(p))
    assert.ok(list.every((q) => q.zone === 'hand'))
    play(g, 'mitosis', choose('Nico'))
    const added = list.filter((t) => t.zone === 'installed')
    assert.equal(new Set(added.map((t) => t.server)).size, 2)
    assert.equal(added.filter((t) => t.counters.advancement === 2).length, teia ? 1 : 2)
    const card = added.find((t) => t.counters.advancement)!
    advance(g.rez(card))
    assert.ok(!card.rezzed)
    g.serial++
    advance(g.rez(card))
    assert.ok(card.rezzed)
  }
})
test('NRDB 916 918 922 · S-Dobrado checks current threat on the second encounter, including Ganked (Archer forfeiture fixture)', () => {
  for (const lower of [true, false]) {
    const g = fixture()
    installed(g, 'ganked', 'hq')
    installed(g, 'palisade', 'hq')
    g.corp.extraPoints = 4
    let bypassed = 0
    proxy(g, 'corp', {
      on: {
        bypass: function* (g) {
          bypassed++
          if (lower) g.corp.extraPoints = 2
        },
      },
    })
    play(g, 's_dobrado', choose('Palisade'))
    assert.equal(bypassed, lower ? 1 : 2)
    assert.equal(g.runner.clicks, lower ? 3 : 2)
  }
})
test('NRDB 728 729 · Katorga can run with an empty heap but cannot return itself', () => {
  const g = fixture(),
    p = play(g, 'katorga_breakout')
  assert.equal(g.flags.success, 1)
  assert.deepEqual(g.runner.discard, [p])
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 730 731 732 · Raindrops counts only resolved subs but always pays three (Eli fixture)', () => {
  for (const n of [0, 1, 2]) {
    const g = fixture()
    pile(g, 'sure_gamble', 4)
    if (n === 1) installed(g, 'logjam', 'hq')
    if (n === 2) installed(g, 'engram_flush', 'hq')
    play(g, 'raindrops_cut_stone')
    assert.equal(g.runner.hand.length, n)
    assert.equal(g.runner.credits, 22)
  }
})
test('NRDB 733 734 · Raindrops counts nested subroutine calls, including a mutual chain (Ravana fixture)', () => {
  const g = fixture(),
    a = installed(g, 'palisade', 'hq'),
    b = installed(g, 'palisade', 'rd')
  pile(g, 'sure_gamble', 6)
  let depth = 0
  a.id = b.id = 'test:ravana'
  registry[a.id] = {
    subs: [
      function* (g, p) {
        const other = p === a ? b : a
        if (++depth < 6) yield* g.fireSub(other, g.subs(other)[0])
      },
    ],
  }
  play(g, 'raindrops_cut_stone')
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.credits, 22)
})
test('NRDB 735 756 819 817 · ZATO counts for Raindrops, bypasses Bankhar, and checks Colossus after counters are gone', () => {
  const g = fixture(),
    z = installed(g, 'zato_city_grid', 'new'),
    t = installed(g, 'colossus', z.server)
  t.counters.advancement = 3
  installed(g, 'tsakhia_bankhar_gantulga')
  advance(g.emit('turnStart'), choose('Server 1'))
  pile(g, 'sure_gamble', 3)
  play(g, 'raindrops_cut_stone', choose('Server 1'))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(t.zone, 'discard')
})
test('NRDB 752 753 754 755 · Bankhar applies for the first encounter, even if bypassed, and the Corp causes its damage (Inside Job fixture)', () => {
  for (const bypass of [false, true]) {
    const g = fixture(),
      p = installed(g, 'tsakhia_bankhar_gantulga')
    installed(g, 'palisade', 'hq')
    installed(g, 'palisade', 'hq')
    pile(g, 'sure_gamble', 1, 'hand')
    advance(g.emit('turnStart'), choose('HQ'))
    assert.equal(g.project('corp').choices?.find(c => c.source === p.uid)?.server, 'hq')
    if (bypass) play(g, 's_dobrado')
    else advance(g.makeRun('hq'))
    assert.ok(!g.flags.success)
    assert.equal(g.runner.hand.length, +bypass)
    if (!bypass) assert.equal(g.flags.damageByCorp, 1)
    assert.ok(!g.project('runner').choices?.some(c => c.source === p.uid))
    advance(g.makeRun('hq'))
    assert.equal(g.runner.hand.length, +bypass)
  }
})
test('NRDB 757 · Bankhar remains active during Konjin’s nested encounter with another server’s ice', () => {
  const g = fixture()
  installed(g, 'tsakhia_bankhar_gantulga')
  installed(g, 'konjin', 'hq')
  installed(g, 'palisade', 'rd')
  create(g, 'sure_gamble')
  advance(g.emit('turnStart'), choose('HQ'))
  advance(g.makeRun('hq'), (d) => (d.prompt?.includes('Psi') && d.side === 'corp' ? 1 : label(d, 'Palisade')))
  assert.equal(g.flags.encounters, 2)
  assert.equal(g.flags.success, 1)
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 765 766 · Asmund may host mixed subtypes or nothing, and trashes when empty on a later turn', () => {
  for (const host of [true, false]) {
    const g = fixture(),
      a = create(g, 'asmund_pudlat')
    pile(g, 'conduit', 2)
    pile(g, 'revolver')
    advance(g.install(a), host ? () => 0 : undefined)
    assert.equal(new Set(g.hosted(a).map((p) => p.id)).size, host ? 2 : 0)
    assert.equal(a.zone, 'installed')
    for (let i = 0; i < 2; i++) advance(g.emit('turnStart'), () => 0)
    assert.equal(a.zone, 'discard')
    assert.equal(g.runner.hand.length, host ? 2 : 0)
  }
})
test('NRDB 767 · Info Bounty cannot pay if the first marked run replaces the breach (Security Testing fixture)', () => {
  const g = fixture()
  installed(g, 'info_bounty')
  g.flags['mark:hq'] = 1
  proxy(g, 'runner', {
    on: {
      replaceBreach: function* (g) {
        g.run!.flags.noBreach = 1
        g.gain('runner', 2)
      },
    },
  })
  advance(g.makeRun('hq'))
  assert.equal(g.runner.credits, 22)
  assert.ok(!g.flags['breach:hq'])
})
test('NRDB 768 · Declined Spark of Inspiration returns the program and every set-aside card', () => {
  const g = fixture(),
    p = create(g, 'cleaver', 'deck')
  pile(g, 'sure_gamble', 3)
  play(g, 'spark_of_inspiration')
  assert.equal(g.runner.deck.length, 4)
  assert.ok(g.runner.deck.includes(p))
})
test('NRDB 789 · Nightmare entering the score area creates no theft for Distributed Tracing', () => {
  const g = fixture(),
    p = create(g, 'nightmare_archive')
  advance(g.access(p))
  assert.equal(p.zone, 'scored')
  g.flags.lastSteal = g.flags.steal
  assert.equal(g.canPlay(create(g, 'distributed_tracing')), false)
})
test('NRDB 790 812 · End of the Line needs a removable tag and Hypoxia stacks click losses (informant fixture)', () => {
  const g = fixture('corp')
  proxy(g, 'corp', { mod: { tagged: () => 1 } })
  assert.ok(!g.canPlay(create(g, 'end_of_the_line')))
  g.runner.tags = 1
  g.flags.nextClicks = -1
  create(g, 'cleaver')
  play(g, 'hypoxia')
  assert.equal(g.flags.nextClicks, -2)
})
test('NRDB 791 · Mr. Hendrik can exhaust clicks to prevent only the first of two paid core damage instances', () => {
  const g = fixture()
  const p = installed(g, 'mr_hendrik', 'hq'),
    q = installed(g, 'mr_hendrik', 'hq')
  create(g, 'sure_gamble')
  advance(g.access(p))
  advance(g.access(q))
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.core, 1)
  assert.equal(g.corp.credits, 16)
})
test('NRDB 800 · Zero-card Simulation Reset still shuffles R&D', () => {
  const g = fixture('corp'),
    p = create(g, 'hedge_fund', 'deck'),
    before = p.uid
  play(g, 'simulation_reset')
  assert.equal(g.corp.discard.length, 0)
  assert.notEqual(p.uid, before)
})
test('NRDB 801 802 803 804 805 806 · Nanisivik uses inactive ice in Archives without a pass or position (Knowledge Seeker, Tributary and X fixtures)', () => {
  for (const id of ['knowledge_seeker', 'tributary', 'bran_1_0', 'drafter', 'palisade']) {
    const g = fixture(),
      q = pile(g, id, 1, 'discard')[0],
      candidate = create(g, 'palisade')
    installed(g, 'nanisivik_grid', 'rd')
    if (id === 'palisade') {
      q.id = 'test:archive-ice'
      registry[q.id] = {
        mod: { archiveX: () => 7 },
        subs: [
          function* (g, p) {
            g.run!.flags['jackTax'] = 1
            g.gain('corp', g.mod('archiveX', p))
          },
        ],
        on: {
          passIce: function* () {
            assert.fail('uninstalled ice passed')
          },
        },
      }
    }
    const r = inRun(g, 'rd')
    advance(g.emit('approachServer'), (d) => {
      if (d.prompt?.includes('another server')) assert.ok(!d.options.some((o) => o.label === 'Archives'))
      if (d.prompt?.includes('raw')) return label(d, 'No')
      return 0
    })
    assert.equal(r.server, 'rd')
    assert.ok(!r.flags.passed)
    if (id === 'knowledge_seeker') assert.ok(!q.counters.virus)
    if (id === 'tributary') assert.equal(candidate.server, 'hq')
    if (id === 'bran_1_0') assert.equal(candidate.zone, 'hand')
    if (id === 'drafter') assert.equal(q.zone, 'hand')
    if (id === 'palisade') {
      assert.equal(r.flags.jackTax, 1)
      assert.equal(g.corp.credits, 20)
    }
  }
})
test('NRDB 809 · Nonequivalent Exchange pays both sides or neither on the bonus', () => {
  for (const bonus of [0, 2]) {
    const g = fixture('corp'),
      p = play(g, 'nonequivalent_exchange', choose(bonus ? 'Yes' : 'No'))
    assert.equal(g.corp.credits, 25 + bonus - p.card.cost!)
    assert.equal(g.runner.credits, 20 + bonus)
  }
})
test('NRDB 815 816 818 · ZATO remembers the chosen granted sub and unbroken count but drops encounter-end text (Anansi and Chief Slee fixtures)', () => {
  const g = fixture(),
    z = installed(g, 'zato_city_grid', 'new'),
    t = installed(g, 'envelopment', z.server)
  t.id = 'test:end'
  registry[t.id] = {
    ...registry.envelopment,
    on: {
      encounterEnd: function* () {
        assert.fail('inactive encounter-end text')
      },
    },
  }
  let unbroken = 0
  proxy(g, 'corp', {
    on: {
      encounterEnd: function* (g) {
        unbroken = g.run!.subs.filter((s) => !s.broken).length
      },
    },
  })
  advance(g.makeRun(z.server!))
  assert.equal(t.zone, 'discard')
  assert.equal(unbroken, 5)
  assert.ok(!g.flags.success)
})
test('NRDB 820 821 822 823 · ZATO removes the original object before evaluating live modifiers or installing new outer ice (Meridian, X, Ob fixtures)', () => {
  for (const mode of ['meridian', 'wave', 'x']) {
    const g = fixture(),
      z = installed(g, 'zato_city_grid', 'new'),
      t = installed(g, 'wave', z.server)
    if (mode !== 'wave') {
      t.id = 'test:zato' + mode
      registry[t.id] = {
        mod: { activeX: () => 8 },
        subs: [
          function* (g, p) {
            if (mode === 'meridian') {
              if (g.installed('corp').includes(p)) g.move(p, 'scored', 'runner')
              else {
                g.gain('corp', 4)
                g.endRun()
              }
            } else g.gain('corp', g.mod('activeX'))
          },
        ],
      }
    }
    const added = create(g, 'palisade')
    proxy(g, 'corp', {
      on: {
        trash: function* (g, _, q) {
          if (q?.id === t.id) {
            yield* g.install(added, z.server, Infinity)
            yield* g.rez(added, Infinity)
          }
        },
      },
    })
    advance(g.makeRun(z.server!))
    assert.equal(g.flags.encounters, 1)
    assert.ok(added.rezzed)
    assert.equal(g.corp.credits, mode === 'meridian' ? 24 : 20)
    assert.equal(!!g.flags.success, mode !== 'meridian')
    assert.equal(t.zone, 'discard')
  }
})
test('NRDB 832 · Joy Ride draws on success and still breaches R&D', () => {
  const g = fixture(),
    q = create(g, 'offworld_office', 'deck')
  pile(g, 'sure_gamble', 5)
  play(g, 'joy_ride')
  assert.equal(g.runner.hand.length, 5)
  assert.equal(q.zone, 'scored')
})
