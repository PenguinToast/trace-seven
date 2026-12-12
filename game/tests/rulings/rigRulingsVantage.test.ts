import { ask } from '../../engine/effects.ts'
import type { Game } from '../../engine/api.ts'
import { msg } from '../../engine/messages.ts'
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

const jackOutCost = ask({ choose: 'jack-out-cost' }, ({ g }: { g: Game }) =>
  g.pick('runner', msg('Trash a program to jack out'), g.rig.filter(t => t.card.type === 'program'), true),
  function* (_, program) { return program })

test('NRDB 368 · Flip Switch pays extra jack-out costs and its trace interrupt is a trash ability (fixture)', () => {
  const m = F()
  rez(
    m,
    mock('manegarm_skunkworks', {
      on: {
        jackOut: function* (g) {
          const p = yield* jackOutCost({ g })
          if (p) yield* g.trash(p)
          else g.run!.flags.stopJack = 1
        },
      },
    }),
  )
  const r = run(m)
  use(m, put(m, 'flip_switch'))
  assert.ok(!r.ended)
  const p = put(m, 'leech')
  use(m, put(m, 'flip_switch'))
  assert.equal(p.zone, 'discard')
  assert.ok(r.ended)
  put(
    m,
    mock('red_team', {
      when: { trash: (g, p, t) => t?.id === 'flip_switch' },
      on: {
        trash: function* (g) {
          yield* g.draw('runner', 1)
        },
      },
    }),
  )
  put(m, 'flip_switch')
  m.flags.trace = 4
  play(m.emit('beforeTrace'))
  assert.equal(m.flags.trace, 0)
  assert.equal(m.runner.hand.length, 1)
})
test('NRDB 1198 1201 1202 · Bling counts hosted install payments but not Paule’s activation; hosted Steelskin is not a grip loss', () => {
  const m = F(),
    bank = put(m, 'open_market'),
    cafe = put(m, 'paules_cafe'),
    bling = add(m, 'bling')
  play(m.install(bling))
  play(m.install(add(m, 'red_team')))
  assert.equal(bank.counters.credit, 1)
  assert.equal(m.hosted(bling).length, 0)
  const event = add(m, 'steelskin_scarring', 'deck')
  m.host(cafe, add(m, 'gachapon'))
  use(m, cafe)
  assert.equal(event.host, bling)
  assert.equal(m.runner.credits, 27)
  play(m.emit('turnEnd'))
  assert.equal(event.zone, 'discard')
  assert.equal(m.runner.hand.length, 0)
})
test('NRDB 1203 · Magdalene’s free discard install hosts a card only until turn end', () => {
  const m = F(undefined, 'magdalene_keino_chemutai_cryptarchitect'),
    p = add(m, 'bling')
  play(m.install(p))
  const q = add(m, 'gachapon', 'discard')
  q.marks.discarded = m.serial
  const top = m.runner.deck[0]
  play(m.emit('discard', m.runner.identity))
  assert.equal(q.zone, 'installed')
  assert.equal(top.host, p)
  play(m.emit('turnEnd'))
  assert.equal(top.zone, 'discard')
})
test('NRDB 1204 · Hostile Architecture resolves both damage before Gourmand draws', () => {
  const m = F(),
    p = rez(m, 'hostile_architecture', 'new')
  put(m, 'gourmand')
  play(m.draw('runner', 2))
  const top = m.runner.deck[0]
  run(m, undefined, p.server)
  play(m.access(p), (d) => (d.phase === 'access' ? label(d, /Gourmand/) : next(d)))
  assert.deepEqual(m.runner.hand, [top])
})
test('NRDB 1223 1224 1225 1226 · Biawak requires four credits before Greenmail pays out, has printed cost fourteen, and may select a nonexistent program', () => {
  const m = F('ob_superheavy_logistics_extract_export_excel'),
    ice = add(m, 'biawak', 'deck')
  const agenda = add(m, 'greenmail')
  m.move(agenda, 'scored')
  const p = rez(m, 'envelopment')
  play(m.trashMany([p], 'corp'), (d) => {
    assert.equal(label(d, /Biawak/), -1)
    return next(d)
  })
  play(m.install(ice, 'hq'))
  m.corp.credits = 0
  play(m.rez(ice))
  assert.ok(!ice.rezzed)
  assert.equal(agenda.zone, 'scored')
  m.corp.credits = 4
  play(m.rez(ice))
  assert.ok(ice.rezzed)
  assert.equal(m.corp.credits, 4)
  const r = run(m, ice)
  fire(m, ice, 0, (d) => label(d, /Trash 1 installed program/))
  assert.ok(!r.ended)
})
test('NRDB 1227 · Tucana must forfeit to complete a discounted Biawak rez if necessary', () => {
  const m = F(),
    t = rez(m, 'tucana', 'new'),
    q = put(m, 'offworld_office', t.server)
  const ice = add(m, 'biawak', 'deck'),
    agenda = add(m, 'greenmail')
  m.move(agenda, 'scored')
  m.corp.credits = 1
  run(m, undefined, t.server)
  play(m.access(q), (d) => {
    if (d.prompt?.includes('Forfeit')) assert.equal(label(d, /Decline/), -1)
    return next(d)
  })
  assert.ok(ice.rezzed)
  assert.equal(agenda.zone, 'other')
})
test('NRDB 1229 · Flyswatter purge is mandatory on rez', () => {
  const m = F(),
    p = put(m, 'fermenter'),
    ice = put(m, 'flyswatter', 'hq')
  run(m, ice)
  play(m.rez(ice), () => assert.fail('unexpected prompt'))
  assert.equal(p.counters.virus ?? 0, 0)
})
test('NRDB 1230 1231 · Only active Lamplighter trashes itself and the empty server is gone before Ob searches', () => {
  for (const active of [false, true]) {
    const m = F('ob_superheavy_logistics_extract_export_excel'),
      q = put(m, 'offworld_office', 'new'),
      server = q.server!
    const ice = put(m, 'lamplighter', server),
      reward = add(m, 'amaze_amusements', 'deck')
    if (active) play(m.rez(ice))
    run(m, undefined, server)
    let checked = false
    play(m.breach(server), (d) => {
      if (d.prompt?.includes('Search, install')) {
        checked = true
        assert.ok(!m.servers.some((s) => s.id === server))
      }
      return next(d)
    })
    assert.equal(checked, active)
    assert.equal(ice.zone, active ? 'discard' : 'installed')
    if (active) {
      assert.ok(reward.rezzed)
      assert.notEqual(reward.server, server)
    }
  }
})
test('NRDB 1285 1286 · Corsair cannot reduce strength outside encounters; Lampades cannot price an agenda', () => {
  const m = F(),
    corsair = put(m, 'corsair'),
    lamp = put(m, 'lampades')
  put(m, 'mantle')
  assert.equal(options(m, corsair, 'outside-pump').length, 0)
  assert.equal(registry.lampades.accessAbilities!(m, lamp, add(m, 'greenmail')).length, 0)
})
test('NRDB 1294 1295 1296 1297 · Baker redirects after paid windows even if trashed, applying only destination defenses', () => {
  for (const target of ['archives', 'hq', 'flagship']) {
    const m = F(),
      b = put(m, 'baker')
    put(m, 'mantle')
    put(m, 'knickknack_obrian')
    put(m, 'docklands_pass')
    put(m, 'amaze_amusements', 'hq')
    if (target === 'flagship') rez(m, 'flagship', 'hq')
    else rez(m, 'manegarm_skunkworks', target)
    add(m, 'hedge_fund')
    add(m, 'hedge_fund')
    let changed = false,
      check = false,
      accesses = 0
    use(m, b, 'action', (d) => {
      if (d.prompt?.includes('redirect the run')) {
        changed = true
        return label(d, /HQ/)
      }
      // A pending redirect leaves the Corp's pre-approach priority intact.
      if (changed && m.run?.server === 'hq') assert.ok(!d.options.some((o) => o.kind === 'rez'))
      if (d.prompt?.includes('Manegarm')) check = true
      if (d.focus?.id === 'hedge_fund' && d.phase === 'access') accesses++
      if (d.options[0].pickPurpose === 'access' && label(d, /Random card/) >= 0)
        return label(d, /Random card/)
      return next(d)
    })
    assert.equal(b.zone, 'discard')
    assert.ok(changed)
    assert.ok(m.project('runner').log.includes('Run redirected to HQ · Baker'))
    assert.equal(check, target === 'hq')
    assert.equal(!!m.flags['success:hq'], target === 'archives')
    if (target === 'flagship') assert.equal(accesses, 1)
  }
})
test('NRDB 1309 1310 1311 1312 · Beta Build and Mayfly resolve in either order, while uninstalling Nanuq removes it', () => {
  for (const outcome of ['discard', 'deck', 'other']) {
    const m = F()
    rez(m, 'palisade')
    const b = add(m, outcome === 'other' ? 'nanuq' : 'mayfly', 'deck')
    let order = false
    play(m.play(add(m, 'beta_build')), (d) => {
      if (d.prompt?.startsWith('Resolve') && label(d, /Mayfly/) >= 0) {
        order = true
        return label(d, outcome === 'deck' ? /Beta Build/ : /Mayfly/)
      }
      return dynamic(d)
    })
    assert.equal(order, outcome !== 'other')
    assert.equal(b.zone, outcome)
    const returned = m.project('corp').events!.find(e => e.kind === 'return')
    if (outcome === 'deck') {
      assert.equal(m.runner.deck[0], b)
      assert.equal(returned?.source, 'beta_build')
      assert.equal(returned?.destination, 'deck')
      assert.equal(returned?.id, b.id)
      assert.notEqual(returned?.uid, b.uid)
      assert.equal(returned?.handUid, undefined)
    } else assert.equal(returned, undefined)
  }
})
test('NRDB 1313 · Touchstone installed by a first event cannot charge on the second', () => {
  const m = F(),
    p = add(m, 'touchstone')
  play(m.play(add(m, 'rigging_up')))
  play(m.play(add(m, 'sure_gamble')))
  assert.equal(p.zone, 'installed')
  assert.ok(!p.counters.credit)
})
test('NRDB 1314 1315 1316 · Read-Write Share hosts at most four, even with an empty stack, and returns cards unseen', () => {
  const m = F(),
    p = put(m, 'read_write_share')
  m.runner.deck = []
  for (let i = 0; i < 5; i++) {
    add(m, 'sure_gamble')
    play(m.emit('turnStart'))
  }
  assert.equal(m.runner.hand.length, 1)
  assert.equal(m.hosted(p).length, 4)
  assert.ok(m.project('corp').rig[0].hosted!.every((q) => !q.id))
  const slots = m.hosted(p).map(q => q.uid)
  use(m, p)
  assert.deepEqual(m.runner.discard, [p])
  assert.equal(m.runner.deck.length, 4)
  const { events, log } = m.project('corp')
  const returned = events!.filter(e => e.kind === 'return')
  assert.equal(log.at(-1), p.card.title + ' shuffled 4 hosted cards into the stack')
  assert.deepEqual(returned.map(e => e.uid), slots)
  assert.ok(returned.every(e => e.destination === 'deck' && !e.id && !e.handUid && e.offset))
})
test('NRDB 1317 1319 · Game trash of hosted cards can trigger Aniccam but not Hiram', () => {
  const m = F(undefined, 'hiram_0mission_svensson_shadow_of_the_past')
  put(m, 'aniccam')
  const p = put(m, 'read_write_share')
  for (const id of ['sure_gamble', 'docklands_pass']) m.host(p, add(m, id), false)
  play(m.trash(p), (d) => {
    assert.ok(!/R&D/.test(d.prompt ?? ''))
    return next(d)
  })
  assert.equal(m.runner.hand.length, 1)
  assert.equal(m.runner.discard.filter((t) => t.marks.byGame).length, 2)
})
test('NRDB 1324 · Stowaway installed by Illumination misses that run’s success trigger', () => {
  const m = F(),
    ice = put(m, 'palisade', 'rd'),
    p = add(m, 'stowaway')
  play(m.play(add(m, 'illumination')))
  assert.equal(p.host, ice)
  assert.equal(m.runner.credits, 30)
  play(m.makeRun('rd'))
  assert.equal(m.runner.credits, 32)
})
test('NRDB 1352 · Knowledge Seeker derezzes before Sisyphus can force a second encounter', () => {
  const m = F(),
    p = rez(m, 'knowledge_seeker')
  p.counters.virus = 2
  m.move(add(m, 'sisyphus_protocol'), 'scored')
  put(m, 'unity')
  let broken = false
  play(m.makeRun('hq'), (d) => {
    assert.ok(!d.prompt?.includes('again?'))
    if (d.phase === 'encounter-ice' && !broken) {
      const i = label(d, /^Break 1/)
      if (i < 0) return label(d, /strength/)
      broken = true
      return i
    }
    if (d.prompt?.startsWith('Break a')) return label(d, /End the run/)
    return next(d)
  })
  assert.ok(!p.rezzed)
  assert.ok(broken)
  assert.equal(m.flags.encounters, 1)
})
test('NRDB 1354 · Lionsmane offers an effective jack out outside a run', () => {
  const m = F(),
    p = rez(m, 'lionsmane')
  fire(m, p, 2, (d) => label(d, /Yes/))
  assert.ok(!m.winner)
})
test('NRDB 1362 · Lethe returns a fresh Ganked to R&D, but previously accessed neighbors remain visited', () => {
  for (const repeat of [true, false]) {
    const m = F()
    rez(m, 'lethe', 'rd')
    add(m, 'seamless_launch', 'deck')
    add(m, 'ganked', 'deck')
    add(m, 'hedge_fund', 'deck')
    const r = run(m, undefined, 'rd')
    r.extra = 3
    let seen = 0,
      last = ''
    play(m.breach('rd'), (d) => {
      if (d.prompt?.startsWith('Trash Ganked')) {
        seen++
        return seen === 1 || (repeat && seen === 2) ? 0 : label(d, /Decline/)
      }
      if (d.phase === 'access') last = d.focus!.id
      return next(d)
    })
    assert.equal(seen, repeat ? 3 : 2)
    assert.equal(last, repeat ? 'ganked' : 'seamless_launch')
    assert.equal(r.accessed, 4)
  }
})
test('NRDB 1370 · Tocsin may count dual-subtype ice in either slot and find a second card (fixture)', () => {
  const dual = mock('palisade', {}, { subtypes: ['barrier', 'sentry'] })
  for (const other of ['tithe', 'palisade']) {
    const m = F(),
      a = add(m, dual, 'deck'),
      b = add(m, other, 'deck'),
      p = add(m, 'tocsin')
    play(registry.tocsin.handAbilities!(m, p, 'corp', 'action')[0].exec!(), (d) => {
      if (d.prompt?.includes('barrier'))
        return d.options.findIndex((o) => o.card === (other === 'tithe' ? a : b).uid)
      return next(d)
    })
    assert.equal(a.zone, 'hand')
    assert.equal(b.zone, 'hand')
  }
})
