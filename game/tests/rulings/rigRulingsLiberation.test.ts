import { ask } from '../../engine/effects.ts'
import type { Game, Piece } from '../../engine/api.ts'
import { msg } from '../../engine/messages.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { fixture as F, add, put, rez, use, run, fire, mock, play, label, next, dynamic } from './rigCases.ts'

test('NRDB 398 954 · Rime can rez away from approach but no ice or upgrade rez during Tatu-Bola’s encounter', () => {
  const m = F(),
    rime = put(m, 'rime', 'hq'),
    ice = rez(m, 'tatu_bola')
  put(m, 'manegarm_skunkworks', 'hq')
  put(m, 'cleaver')
  m.apply('corp', 'stop/approach-ice/able')
  let seen = false
  play(m.makeRun('hq'), (d) => {
    if (m.run?.ice === ice && d.phase === 'approach-ice' && d.options.some((o) => o.card === rime.uid))
      seen = true
    if (d.phase === 'encounter-ice') assert.ok(!d.options.some((o) => o.kind === 'rez'))
    return dynamic(d)
  })
  assert.ok(seen)
  assert.ok(!m.subtype(rime, 'bioroid'))
})
test('NRDB 724 · Ob installs a replacement for Envelopment behind the Runner', () => {
  const m = F('ob_superheavy_logistics_extract_export_excel')
  const ice = rez(m, 'envelopment')
  ice.counters.power = 0
  const replacement = add(m, 'karuna', 'deck')
  play(m.makeRun('hq'))
  assert.equal(ice.zone, 'discard')
  assert.ok(replacement.rezzed)
  assert.equal(m.flags.encounters, 1)
  assert.equal(m.flags['success:hq'], 1)
})
test('NRDB 834 · ZATO declares a subroutine before Airblade interrupts the granted ability', () => {
  const m = F(),
    ice = rez(m, 'palisade', 'new')
  rez(m, 'zato_city_grid', ice.server)
  const air = put(m, 'airbladex_jsrf_ed')
  const r = run(m, ice)
  const order: string[] = []
  play(m.encounterIce(ice), (d) => {
    if (d.options[0]?.pickPurpose === 'fireSub') order.push('target')
    if (d.prompt?.startsWith('Prevent the encounter')) {
      assert.equal(r.encounterInstruction?.sub, r.subs[0])
      assert.match(d.prompt, /ZATO City Grid.*#1/)
      order.push('prevent')
    }
    return next(d)
  })
  assert.deepEqual(order, ['target', 'prevent'])
  assert.equal(air.counters.power, 2)
  assert.ok(ice.rezzed)
  assert.ok(r.ended)
})
test('NRDB 837 · LilyPAD and Begemot allow draw before core damage', () => {
  const m = F()
  put(m, 'lilypad')
  let choice = false
  put(m, 'begemot', undefined, (d) => {
    if (d.prompt?.startsWith('Resolve')) {
      assert.ok(label(d, /Begemot/) >= 0)
      choice = true
      return label(d, /LilyPAD/)
    }
    return next(d)
  })
  assert.ok(choice)
  assert.equal(m.runner.core, 1)
  assert.equal(m.runner.hand.length, 0)
})
test('NRDB 838 839 840 841 · Living Mural breaks only the encountered sentry on the host’s server, keeping its install boost', () => {
  const m = F(),
    host = rez(m, 'pharos'),
    ice = rez(m, 'tithe')
  m.corp.points = m.corp.extraPoints = 4
  const b = put(m, 'living_mural')
  m.corp.points = m.corp.extraPoints = 0
  assert.equal(m.strength(b), 4)
  assert.equal(b.host, host)
  const r = run(m, ice)
  play(m.encounterIce(ice), dynamic)
  assert.equal(r.subs[0].by, b)
  m.serial++
  assert.equal(m.strength(b), 1)
  run(m, host)
  play(m.encounterIce(host), (d) => {
    assert.ok(!d.options.some((o) => o.kind === 'dynamic-ability' && o.card === b.uid))
    return next(d)
  })
})
test('NRDB 842 · The second resolved Pichação returns to the grip', () => {
  const m = F(),
    ice = put(m, 'palisade', 'hq'),
    a = put(m, 'pichacao'),
    b = put(m, 'pichacao')
  run(m, ice)
  play(m.emit('passIce', ice))
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'hand')
  assert.equal(m.runner.clicks, 6)
})
test('NRDB 843 · Umbrella asks the active player first and completes both draws before reactions', () => {
  for (const active of ['runner', 'corp'] as const) {
    const m = F(),
      ice = rez(m, 'whitespace'),
      tool = put(m, 'umbrella')
    put(m, 'saci')
    let draws = 0
    put(
      m,
      mock('docklands_pass', {
        on: {
          draw: function* (g) {
            assert.equal(g.runner.hand.length, 1)
            assert.equal(g.corp.hand.length, 1)
            draws++
          },
        },
      }),
    )
    m.active = active
    run(m, ice)
    const order: string[] = []
    play(m.breakSubs(tool, 2, true), (d) => {
      if (d.prompt === 'Draw 1 card?') {
        assert.equal(draws, 0)
        order.push(d.side)
      }
      return next(d)
    })
    assert.equal(order[0], active)
    assert.equal(draws, 2)
  }
})
test('NRDB 857 · Removing a tag with Solidarity Badge costs a power counter', () => {
  const m = F(),
    p = put(m, 'solidarity_badge')
  p.counters.power = 1
  m.runner.tags = 1
  play(m.emit('turnStart'), (d) => label(d, /Remove 1 tag/))
  assert.equal(m.runner.tags, 0)
  assert.equal(p.counters.power, 0)
})
test('NRDB 858 · Audrey can trash Strike Fund outside a run and its boost expires immediately', () => {
  const m = F(),
    b = put(m, 'audrey_v2'),
    e = add(m, 'strike_fund')
  use(m, b)
  assert.equal(e.zone, 'discard')
  assert.equal(m.runner.credits, 32)
  assert.equal(m.strength(b), b.card.strength)
})
const bannerToll = ask({ choose: 'banner-toll' }, ({ g, p }: { g: Game; p: Piece }) => g.yes('runner', msg('Pay 1?'), p),
  function* (_, paid) { return paid })

test('NRDB 859 865 1074 · Banner stops only end-the-run instructions, leaving unless costs, Corp gains and HQ trashes intact (fixture)', () => {
  const m = F(),
    b = put(m, 'banner'),
    ice = rez(m, 'boto')
  const r = run(m, ice)
  r.phase = 'encounter-ice'
  use(m, b, r.phase)
  add(m, 'hedge_fund')
  add(m, 'hedge_fund')
  play(m.fireSub(ice, r.subs[1]))
  play(m.fireSub(ice, r.subs[2]))
  assert.equal(m.corp.discard.length, 2)
  assert.ok(!r.ended)
  const unless = mock('palisade', {
    subs: [
      function* (g, p) {
        if (yield* bannerToll({ g, p })) yield* g.fund('runner', 1)
        else {
          g.gain('corp', 4)
          g.endRun()
        }
      },
    ],
  })
  const e = rez(m, unless)
  const second = run(m, e)
  second.phase = 'encounter-ice'
  use(m, b, second.phase)
  play(m.fireSub(e, second.subs[0]), () => 1)
  play(m.fireSub(e, second.subs[0]))
  assert.equal(m.runner.credits, 25)
  assert.equal(m.corp.credits, 34)
  assert.ok(!second.ended)
})
test('NRDB 885 886 · M.I.C. can interrupt after the end-the-run breaks before Envelopment trashes itself', () => {
  const m = F(),
    mic = rez(m, 'm_i_c'),
    ice = rez(m, 'envelopment'),
    b = put(m, 'marjanah')
  ice.counters.power = 1
  const r = run(m, ice)
  r.boosts[b.uid] = 10
  m.runner.clicks = 0
  play(m.encounterIce(ice), (d) => {
    if (d.phase === 'encounter-ice') {
      const i = r.subs[0].broken ? d.options.findIndex(o => o.kind === 'ability' && o.card === mic.uid) : label(d, /^Break 1/)
      if (i >= 0) return i
    }
    return next(d)
  })
  assert.ok(r.ended)
  assert.ok(r.subs[0].broken)
  assert.equal(mic.zone, 'discard')
  assert.ok(ice.rezzed)
})
test('NRDB 890 892 · Ping leaves Corp priority for B-1001; Funhouse gives the active Runner the first response', () => {
  for (const id of ['ping', 'funhouse']) {
    const m = F()
    const b1001 = rez(m, 'b_1001', 'new')
    put(m, id, 'hq')
    const lunch = put(m, 'no_free_lunch')
    let first = ''
    play(m.makeRun('hq'), (d) => {
      if (d.prompt === 'Enter Funhouse?') return 1
      const i = d.options.findIndex((o) => o.kind === 'rez' && o.id === id)
      if (i >= 0) return i
      if (m.runner.tags > 0 && !first) {
        const remove = d.options.findIndex(o => o.kind === 'ability' &&
          (o.card === b1001.uid || (o.card === lunch.uid && o.abilityMode === 'remove-tag')))
        if (remove >= 0) {
          first = d.side
          return remove
        }
      }
      return next(d)
    })
    assert.equal(first, id === 'ping' ? 'corp' : 'runner')
    assert.equal(lunch.zone, id === 'ping' ? 'installed' : 'discard')
  }
})
test('NRDB 896 897 · Tree Line expends without an installed copy and Valentão compares pools without bad publicity', () => {
  const m = F(),
    ice = rez(m, 'valentao'),
    line = add(m, 'tree_line')
  play(registry.tree_line.handAbilities!(m, line, 'corp', 'action')[0].exec!())
  assert.equal(ice.counters.advancement, 3)
  const r = run(m, ice)
  r.credits = 10
  m.runner.credits = m.corp.credits - 1
  fire(m, ice, 2)
  assert.ok(r.ended)
})
test('NRDB 921 923 · Bypass and Bankhar replacement both leave Virtual Service Agent’s tag active', () => {
  for (const bypass of [true, false]) {
    const m = F()
    rez(m, 'virtual_service_agent')
    if (bypass) play(m.play(add(m, 's_dobrado')))
    else {
      put(m, 'tsakhia_bankhar_gantulga')
      play(m.emit('turnStart'))
      add(m, 'sure_gamble')
      play(m.makeRun('hq'))
      assert.equal(m.runner.hand.length, 0)
    }
    assert.equal(m.runner.tags, 1)
  }
})
test('NRDB 930 932 · Capybara derez cancels the ice’s bypass damage but preserves pending observer triggers (fixture)', () => {
  const m = F(),
    ice = rez(
      m,
      mock('ansel_1_0', {
        on: {
          bypass: function* (g, p) {
            yield* g.damage(3, 'net', p)
          },
        },
      }),
    )
  let triggered = false
  rez(
    m,
    mock('regolith_mining_license', {
      when: { bypass: (g, p, t) => !!t?.rezzed && g.subtype(t, 'bioroid') },
      on: {
        bypass: function* () {
          triggered = true
        },
      },
    }),
    'new',
  )
  put(m, 'capybara')
  play(m.play(add(m, 's_dobrado')))
  assert.ok(triggered)
  assert.ok(!ice.rezzed)
})
test('NRDB 934 937 · On a Corp score Hybrid Release installs before mandatory Hermes, with no intervening rez', () => {
  const m = F(),
    p = put(m, 'hybrid_release', 'new')
  put(m, 'hermes')
  const fresh = add(m, 'palisade', 'discard')
  m.active = 'corp'
  p.counters.advancement = m.advancement(p)
  let seen = false
  play(m.score(p), (d) => {
    assert.ok(!d.options.some((o) => o.kind === 'rez'))
    if (d.prompt?.includes('unrezzed card')) {
      seen = true
      assert.equal(label(d, /Decline/), -1)
    }
    return next(d)
  })
  assert.ok(seen)
  assert.equal(fresh.zone, 'hand')
})
test('NRDB 936 · A card returned by Hermes can be accessed later in the same HQ breach', () => {
  const m = F()
  put(m, 'hermes')
  put(m, 'docklands_pass')
  const q = put(m, 'offworld_office', 'new')
  add(m, 'offworld_office')
  const r = run(m)
  play(m.breach('hq'))
  assert.equal(r.accessed, 2)
  assert.equal(q.zone, 'scored')
})
test('NRDB 945 968 · Tatu-Bola swaps without trashing other ice and triggers A Teia', () => {
  const m = F('a_teia_ip_recovery', undefined, true),
    ice = rez(m, 'tatu_bola', 'new'),
    publicUid = ice.uid,
    server = ice.server!
  const other = put(m, 'tithe', server)
  m.serial++
  m.flags = {}
  const extra = add(m, 'regolith_mining_license'),
    fresh = add(m, 'palisade')
  run(m, ice)
  play(m.emit('passIce', ice), (d) => {
    assert.ok(!d.prompt?.includes('Trash an existing'))
    if (d.prompt?.includes('other remote')) return label(d, /Regolith/)
    return next(d)
  })
  assert.equal(ice.zone, 'hand')
  assert.notEqual(ice.uid, publicUid)
  for (const seat of ['runner', 'spectator'] as const) {
    const gain = m.resources.project(seat)?.find(r => r.amount === 4 && r.sourceId === 'tatu_bola')
    assert.equal(gain?.sourceUid, publicUid, 'The payout must not reveal the new handle in HQ')
  }
  assert.equal(fresh.server, server)
  assert.ok(other.zone === 'installed')
  assert.equal(extra.zone, 'installed')
  assert.notEqual(extra.server, server)
})
test('NRDB 952 953 · Attini allows paid breaks at threat three but blocks paid prevention (fixture)', () => {
  const m = F(),
    ice = rez(m, 'attini'),
    b = put(m, 'mayfly')
  m.corp.points = m.corp.extraPoints = 3
  put(
    m,
    mock('docklands_pass', {
      when: { beforeDamage: (g) => g.money('runner') > 0 },
      on: {
        beforeDamage: function* () {
          assert.fail('paid prevention')
        },
      },
    }),
  )
  const r = run(m, ice)
  play(m.encounterIce(ice), dynamic)
  assert.ok(r.subs.every((s) => s.by === b))
  add(m, 'sure_gamble')
  play(m.fireSub(ice, m.subs(ice)[0]))
  assert.equal(m.runner.hand.length, 0)
  assert.ok(m.money('runner') > 0)
})
test('NRDB 955 · Trashing Tatu-Bola on the break removes its pass ability (fixture)', () => {
  const m = F(),
    ice = rez(m, 'tatu_bola')
  put(m, 'cleaver')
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
  add(m, 'hedge_fund')
  const replacement = add(m, 'palisade')
  play(m.makeRun('hq'), dynamic)
  assert.equal(ice.zone, 'discard')
  assert.equal(replacement.zone, 'hand')
})
test('NRDB 966 1321 1323 · Pass triggers follow the original ice to its new location after Sipa (fixture)', () => {
  for (const id of ['virtual_service_agent', 'tatu_bola']) {
    const m = F(),
      ice = rez(m, id),
      other = put(m, 'tithe', 'rd')
    put(m, 'sipa')
    put(m, 'mayfly')
    const fresh = add(m, 'palisade')
    play(m.makeRun('hq'), dynamic)
    assert.equal(other.server, 'hq')
    if (id === 'tatu_bola') {
      assert.equal(fresh.server, 'rd')
      assert.equal(ice.zone, 'hand')
    } else {
      assert.equal(ice.server, 'rd')
      assert.equal(m.runner.tags, 1)
    }
  }
})
test('NRDB 1320 1322 · Sipa tracks the first fully broken outermost pass across servers and ignores old breaks', () => {
  const m = F(),
    first = rez(m, 'tithe'),
    second = rez(m, 'tithe', 'rd')
  put(m, 'sipa')
  put(m, 'carmen')
  let swaps = 0
  const answer = (d: Parameters<typeof dynamic>[0]) => {
    if (d.prompt?.startsWith('Swap the outermost')) {
      swaps++
      return label(d, /Decline/)
    }
    return dynamic(d)
  }
  play(m.makeRun('hq'), answer)
  play(m.makeRun('rd'), answer)
  assert.equal(swaps, 1)
  m.serial++
  m.flags = {}
  const outer = put(m, 'palisade', 'hq')
  play(m.makeRun('hq'), answer)
  play(m.trash(outer))
  play(m.draw('runner', 2))
  play(m.makeRun('hq'), next)
  assert.ok(!m.flags.breakOuter)
  assert.equal(first.server, 'hq')
  assert.equal(second.server, 'rd')
})
test('NRDB 1389 · Two Sipa swaps move the same original ice twice', () => {
  const m = F(),
    ice = rez(m, 'whitespace', 'rd'),
    a = put(m, 'palisade', 'new'),
    b = put(m, 'tithe', 'hq')
  const remote = a.server
  put(m, 't400_memory_diamond')
  put(m, 'sipa')
  put(m, 'sipa')
  put(m, 'unity')
  let count = 0
  play(m.makeRun('rd'), (d) => {
    if (d.prompt?.startsWith('Swap the outermost')) {
      const t = count++ ? b : a
      return d.options.findIndex((o) => o.card === t.uid)
    }
    return dynamic(d)
  })
  assert.equal(count, 2)
  assert.equal(ice.server, 'hq')
  assert.equal(a.server, 'rd')
  assert.equal(b.server, remote)
})

test('Urban Art Vernissage returns Living Mural and trashes hardware still hosted on it', () => {
  const m = F()
  const ice = rez(m, 'pharos')
  const mural = put(m, 'living_mural')
  const hardware = put(m, 'gamedragon_pro')
  const exhibition = put(m, 'urban_art_vernissage')
  assert.equal(mural.host, ice)
  assert.equal(hardware.host, mural)
  play(m.emit('turnStart'), (d) => {
    if (/which ability/.test(d.prompt ?? '')) return label(d, /GAMEDRAGON/)
    if (d.focus === hardware) return label(d, /Decline/)
    if (d.focus === exhibition) return label(d, /Living Mural/)
    return next(d)
  })
  assert.equal(ice.zone, 'installed')
  assert.ok(m.runner.hand.includes(mural))
  assert.ok(m.runner.discard.includes(hardware))
  assert.ok(m.project('runner').log.includes('Trashed ' + hardware.card.title))
  assert.equal(hardware.host, undefined)
  assert.equal(exhibition.counters.credit, 2)
})
