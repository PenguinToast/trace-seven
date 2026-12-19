import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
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

test('NRDB 987 · Amanuensis ignores Corp tag removal by B-1001', () => {
  const m = F(),
    p = put(m, 'amanuensis')
  const b = rez(m, 'b_1001', 'new')
  m.runner.tags = 1
  p.counters.power = 1
  play(m.makeRun('hq'), d => {
    const stop = d.options.findIndex(o => o.kind === 'ability' && o.card === b.uid)
    return stop >= 0 ? stop : next(d)
  })
  assert.equal(m.runner.tags, 0)
  assert.equal(p.counters.power, 1)
})
test('NRDB 988 989 990 · Wizard’s Chest shuffles unchosen cards even on a short search; a free X install pays zero (fixture)', () => {
  for (const accept of [true, false]) {
    const m = F(),
      p = put(m, 'the_wizards_chest')
    for (const site of ['rd', 'archives', 'hq']) m.flags['success:' + site] = 1
    const x = add(
      m,
      mock(
        'docklands_pass',
        {
          install: function* (_g, t) {
            t.counters.power = t.marks.installFee
          },
        },
        { cost: null },
      ),
      'deck',
    )
    use(m, p, 'action', (d) => {
      if (d.prompt === 'Install at no cost') {
        assert.equal(m.runner.deck.length, 0)
        return accept ? 0 : label(d, /Decline/)
      }
      return next(d)
    })
    assert.equal(m.runner.deck.length, accept ? 8 : 9)
    assert.equal(x.zone, accept ? 'installed' : 'deck')
    if (accept) assert.equal(x.counters.power, 0)
  }
})
test('NRDB 991 992 · Heliamphora purges short HQ and cannot inspect an Archives card added mid-breach', () => {
  for (const hand of [0, 1]) {
    const m = F(),
      p = put(m, 'heliamphora')
    if (hand) add(m, 'hedge_fund')
    play(m.emit('purge'))
    assert.equal(p.zone, 'discard')
    assert.equal(m.corp.discard.length, hand)
  }
  const m = F(),
    p = put(m, 'heliamphora'),
    secret = add(m, 'offworld_office', 'discard')
  const r = run(m, undefined, 'archives')
  r.flags['breaching:archives'] = 1
  m.flags['breach:archives'] = 1
  play(m.access(secret), (d) => {
    assert.ok(!d.prompt?.includes('Offworld'))
    return next(d)
  })
  assert.deepEqual(m.hosted(p), [secret])
  assert.equal(r.accessed, 0)
})
test('NRDB 999 · Jeitinho’s bypass installation from the heap costs a click and credits', () => {
  const m = F(),
    p = add(m, 'jeitinho', 'discard')
  m.corp.points = m.corp.extraPoints = 4
  const ice = rez(m, 'palisade')
  run(m, ice)
  play(m.emit('bypass', ice))
  assert.equal(p.zone, 'installed')
  assert.equal(m.runner.credits, 29)
  assert.equal(m.runner.clicks, 3)
  // This mid-run install is public even though no one played
  // a card from hand. Both seats and the recording see the same copy.
  for (const viewer of ['corp', 'runner', 'omni'] as const) {
    const view = m.project(viewer)
    const event = view.events!.findLast(e => e.kind === 'install')
    assert.equal(event?.zone, 'discard')
    assert.equal(event?.id, 'jeitinho')
    assert.equal(event?.uid, p.uid)
    assert(view.rig.some(c => c.uid === p.uid && c.id === 'jeitinho' && !c.facedown))
  }
})
test('NRDB 1000 1001 1002 1003 1004 · Cupellation works after ambushes and from Archives without trashing, stealing, or replacing its host (fixture)', () => {
  for (const source of ['remote', 'archives']) {
    const m = F(),
      tool = put(m, 'cupellation')
    const card = source === 'remote' ? put(m, 'urtica_cipher', 'new') : add(m, 'hedge_fund', 'discard')
    play(m.draw('runner', 3))
    const r = run(m, undefined, source === 'remote' ? card.server : 'archives')
    const initialZone = card.zone
    play(m.breach(r.server), (d) => {
      if (d.phase === 'access') {
        assert.equal(m.runner.hand.length, source === 'remote' ? 1 : 3)
        return label(d, /Host on Cupellation/)
      }
      return next(d)
    })
    assert.deepEqual(m.hosted(tool), [card])
    assert.equal(registry.cupellation.accessAbilities!(m, tool, add(m, 'tithe')).length, 0)
    assert.ok(!r.stolen && !m.flags.accessTrash && !m.flags.runnerTrash)
    // Access from outside Archives with no steal/trash remains eligible for a no-trash reward.
    assert.equal(r.accessed > 0 && initialZone !== 'discard' && !m.flags.accessTrash, source === 'remote')
  }
})
test('NRDB 1005 1375 · Hosting Flagship lifts its persistent limit before further R&D accesses', () => {
  const m = F(),
    flag = rez(m, 'flagship', 'rd')
  const tool = put(m, 'cupellation'),
    r = run(m, undefined, 'rd')
  r.extra = 2
  play(m.breach('rd'), (d) => (d.focus === flag ? label(d, /Host on Cupellation/) : next(d)))
  assert.equal(flag.host, tool)
  assert.equal(r.accessed, 4)
})
test('NRDB 1006 · A hosted campaign is inactive when Cupellation trashes itself for two more accesses (fixture)', () => {
  const m = F()
  put(m, 'cupellation')
  const q = rez(
    m,
    mock('nico_campaign', {
      when: { selfTrash: (g, p) => !!p.marks.wasRezzed },
      trash: function* (g, p) {
        g.move(p, 'deck')
      },
    }),
    'new',
  )
  run(m, undefined, q.server)
  play(m.access(q), (d) => label(d, /Host on Cupellation/))
  for (let i = 0; i < 4; i++) add(m, 'hedge_fund')
  const r = run(m)
  play(m.breach('hq'))
  assert.equal(r.accessed, 3)
  assert.equal(q.zone, 'discard')
  assert.ok(q.marks.byGame)
})
test('NRDB 1007 1008 · Physarum bypasses trigger damage and late installs miss the encounter (fixture)', () => {
  const m = F(),
    ice = rez(
      m,
      mock('tithe', {
        subs: [function* () {}],
        on: {
          bypass: function* (g, p) {
            yield* g.damage(3, 'net', p)
          },
        },
      }),
    )
  play(m.draw('runner', 4))
  put(m, 'physarum_entangler')
  run(m, ice)
  play(m.encounterIce(ice))
  assert.equal(m.runner.hand.length, 1)
  const n = F(),
    target = rez(n, 'whitespace'),
    p = add(n, 'physarum_entangler', 'discard')
  put(n, 'simulchip')
  n.flags.trashedProgram = 1
  const r = run(n, undefined, 'rd')
  r.phase = 'movement'
  play(n.encounterIce(target), (d) => {
    const i = d.options.findIndex((o) => o.id === 'simulchip')
    if (i >= 0) {
      assert.equal(d.phase, 'encounter-ice')
      return i
    }
    assert.ok(!d.prompt?.includes('to bypass'))
    return next(d)
  })
  assert.equal(p.host, target)
  assert.equal(n.runner.credits, 27)
})
test('NRDB 1009 · Malandragem sees a static reduction at encounter start (fixture)', () => {
  const m = F(),
    ice = rez(
      m,
      mock(
        'palisade',
        {
          subs: [
            function* (g) {
              g.endRun()
            },
          ],
        },
        { strength: 4 },
      ),
    )
  put(m, mock('red_team', { mod: { strength: (g, p, t) => (g.run?.ice === t ? -1 : 0) } }))
  const b = put(m, 'malandragem')
  const r = run(m, ice)
  play(m.encounterIce(ice), (d) => (d.prompt?.startsWith('Bypass') ? 1 : next(d)))
  assert.equal(b.counters.power, 1)
  assert.ok(!r.ended)
})
test('NRDB 1021 · Cataloguer trashed through World Tree cannot replace the subsequent breach', () => {
  const m = F(),
    p = put(m, 'cataloguer')
  put(m, 'world_tree')
  play(m.makeRun('rd'))
  assert.equal(p.zone, 'discard')
  assert.equal(m.flags['breach:rd'], 1)
})
test('NRDB 1022 · Lobisomem uses one counter to break several barrier subroutines', () => {
  const m = F(),
    ice = rez(m, 'pharos'),
    b = put(m, 'lobisomem')
  const r = run(m, ice)
  r.phase = 'encounter-ice'
  r.boosts[b.uid] = 5
  use(m, b, r.phase, next, 2)
  assert.ok(r.subs.every((s) => s.broken))
  assert.equal(b.counters.power, 0)
  assert.equal(m.runner.credits, 27)
})
test('NRDB 1023 1024 1025 · Muse reuses a program trashed for memory, reserves its own slot and counts hosted memory', () => {
  const m = F(),
    old = put(m, 'unity')
  for (let i = 0; i < 3; i++) put(m, 'gauss')
  const muse = add(m, 'muse')
  play(m.install(muse), (d) => {
    if (d.prompt?.includes('Where should Muse')) return 1
    if (d.prompt?.includes('Free memory') && muse.zone === 'installed') assert.equal(label(d, /Muse/), -1)
    return next(d)
  })
  assert.equal(old.host, muse)
  assert.equal(m.memory(), 4)
})
test('NRDB 1026 1027 · Muse cannot search an uninstallable trojan but can spend Environmental Testing income', () => {
  const m = F(),
    resource = put(m, 'environmental_testing')
  resource.counters.power = 3
  const trojan = add(m, 'hush', 'deck'),
    b = add(m, 'carmen', 'deck')
  m.runner.credits = 0
  const muse = put(m, 'muse', undefined, (d) => {
    if (d.prompt?.startsWith('Resolve')) return label(d, /Environmental Testing/)
    if (d.prompt === 'Choose a non-daemon program') assert.ok(d.options.every((o) => o.card !== trojan.uid))
    return next(d)
  })
  assert.equal(b.host, muse)
  assert.equal(m.runner.credits, 4)
  assert.equal(trojan.zone, 'deck')
})
test('NRDB 1035 · Steelskin redraw from Piranhas damage precedes the grip comparison', () => {
  const m = F(),
    ice = rez(m, 'piranhas')
  add(m, 'steelskin_scarring')
  const r = run(m, ice)
  play(m.encounterIce(ice))
  assert.equal(m.runner.hand.length, 2)
  assert.ok(!r.ended)
})
test('NRDB 1047 1048 · Descent stays in Archives and Hammer’s non-killer limit is shared', () => {
  const m = F(),
    a = add(m, 'descent', 'discard'),
    ice = rez(m, 'hammer')
  m.active = 'corp'
  play(m.emit('turnStart'))
  assert.equal(a.zone, 'discard')
  const tools = ['boomerang', 'botulus', 'carmen'].map((id) => put(m, id))
  const r = run(m, ice)
  for (const b of tools) play(m.breakSubs(b, 1, true))
  assert.equal(r.subs.filter((s) => s.broken).length, 2)
  assert.equal(r.subs[1].by, tools[2])
})
test('NRDB 1058 1059 1060 1061 · Lycian retains chosen subtypes under Hush but loses them before a trashed ice resolves', () => {
  const m = F(),
    p = rez(m, 'lycian_multi_munition', 'hq', () => 0)
  assert.ok(m.subtype(p, 'barrier'))
  assert.equal(m.subs(p).length, 3)
  put(m, 'hush')
  play(m.emit('turnEnd'))
  assert.ok(p.rezzed && m.subtype(p, 'barrier'))
  const r = run(m, p),
    subs = m.subs(p)
  play(m.trash(p))
  const funds = m.corp.credits
  for (const sub of subs) play(sub.effect(m, p))
  assert.equal(m.corp.credits, funds)
  assert.ok(!r.ended)
  assert.ok(!m.subtype(p, 'barrier'))
})
test('NRDB 1062 1063 · Sorocaban Blade forces one Corp trash and allows a separate Runner trash from Thunderbolt', () => {
  const m = F('thunderbolt_armaments_peace_through_power'),
    p = put(m, 'sorocaban_blade', 'hq')
  const resource = put(m, 'red_team'),
    hw = put(m, 'docklands_pass')
  const r = run(m, p)
  play(m.rez(p))
  play(m.encounterIce(p), (d) => {
    if (d.side === 'corp' && d.prompt?.includes('Trash one')) assert.equal(label(d, /Decline/), -1)
    return next(d)
  })
  assert.ok(resource.marks.byCorp)
  assert.equal(hw.zone, 'discard')
  assert.ok(!hw.marks.byCorp && !r.ended)
})
test('NRDB 1075 1076 · Cloud Eater applies after a forced encounter, with the nested choice before the Corp selects a target', () => {
  const m = F(),
    ice = rez(m, 'cloud_eater')
  put(m, 'mayfly')
  put(m, 'docklands_pass')
  const r = run(m, undefined, 'rd')
  r.phase = 'access'
  const steps: string[] = []
  play(m.encounterIce(ice), (d) => {
    if (d.prompt === 'Cloud Eater') steps.push('choose')
    if (d.prompt?.includes('Trash an installed Runner')) steps.push('target')
    return dynamic(d)
  })
  assert.deepEqual(steps, ['choose', 'target'])
})
test('NRDB 1077 · Front Company checks protection after Tributary moves to Archives', () => {
  for (const first of [true, false]) {
    const m = F()
    m.active = 'corp'
    const root = rez(m, 'front_company', 'new'),
      ice = rez(m, 'tributary', root.server)
    m.active = 'runner'
    play(m.draw('runner', 3))
    play(m.makeRun('archives'), (d) => {
      if (d.prompt?.startsWith('Resolve')) return label(d, first ? /Tributary/ : /Front Company/)
      return next(d)
    })
    assert.equal(ice.server, 'archives')
    assert.ok(m.project('runner').log.includes('Tributary moves to Archives · Outermost'))
    assert.equal(m.runner.hand.length, first ? 1 : 3)
  }
})
test('NRDB 1143 1144 · Détente requires its own hosted cards and grants a single direct access without a breach', () => {
  const m = F(),
    hw = put(m, 'detente')
  put(m, 'docklands_pass')
  rez(m, 'palisade')
  put(m, 'hush')
  put(m, 'saci')
  assert.equal(options(m, hw).length, 0)
  for (let i = 0; i < 2; i++) m.host(hw, add(m, 'hedge_fund'))
  const held = m.hosted(hw).map(card => ({ card, slot: card.uid }))
  let n = 0
  use(m, hw, 'action', (d) => {
    if (d.phase === 'access') n++
    return next(d)
  })
  assert.equal(n, 1)
  assert.ok(!m.flags['breach:hq'])
  for (const side of ['runner', 'corp'] as const) {
    const returned = m.project(side).events!.filter(e => e.kind === 'return')
    assert.equal(returned.length, 2)
    for (const { card, slot } of held) {
      const event = returned.find(e => e.uid === slot)
      assert.equal(event?.id, 'hedge_fund')
      assert.equal(event?.handUid, side === 'corp' ? card.uid : undefined)
    }
  }
})
test('NRDB 1166 1167 1168 · Scatter Field loses its bonus even to unrezzed ice and stops firing after a self-replacement', () => {
  const m = F(),
    ice = rez(m, 'scatter_field'),
    other = put(m, 'm_i_c', 'hq')
  assert.equal(m.strength(ice), ice.card.strength)
  play(m.rez(other))
  run(m, ice)
  use(m, other, 'approach-ice')
  assert.equal(m.strength(ice), ice.card.strength! + 4)
  m.run = undefined
  const q = add(m, 'palisade')
  play(m.makeRun('hq'), (d) => (d.prompt?.includes('Trash an existing') ? 0 : next(d)))
  assert.equal(q.zone, 'installed')
  assert.equal(ice.zone, 'discard')
  assert.equal(m.flags['success:hq'], 1)
})
test('NRDB 1178 · Mycoweb can repeatedly target its own sentry subroutine before choosing a different one', () => {
  const m = F(),
    ice = rez(m, 'mycoweb')
  put(m, 'chromatophores')
  let n = 0
  fire(m, ice, 2, (d) => (d.prompt === 'Choose a subroutine' && ++n < 4 ? 2 : next(d)))
  assert.equal(n, 4)
})
test('NRDB 1180 1253 1254 · Semak-samun’s nested damage cost cannot be prevented or attributed to the Corp', () => {
  const m = F(),
    ice = rez(m, 'semak_samun'),
    shield = put(m, 'airbladex_jsrf_ed'),
    p = rez(m, 'prana_condenser', 'new')
  play(m.draw('runner', 3))
  const r = run(m, ice)
  play(m.encounterIce(ice), (d) => (label(d, /Suffer 3 net/) >= 0 ? 1 : next(d)))
  assert.ok(!r.ended && !m.flags.damageByCorp)
  assert.equal(m.runner.hand.length, 0)
  assert.equal(shield.counters.power, 3)
  assert.ok(!p.counters.power)
})
