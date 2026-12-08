import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, label, mock, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'

test('Café quotes the install after reserving its activation cost, including restricted credits', () => {
  const g = fixture()
  const cafe = put(g, 'paules_cafe')
  const cleaver = add(g, 'cleaver')
  g.host(cafe, cleaver)
  g.runner.credits = 3
  assert.match(options(g, cafe)[0].label, /No card can be installed/)
  const paladin = put(g, 'paladin_poemu')
  paladin.counters.credit = 3
  g.runner.credits = 1
  assert.match(options(g, cafe)[0].label, /Cleaver · 1₡ \+ 3₡/)
  use(g, cafe)
  assert.equal(cleaver.zone, 'installed')
  assert.equal(g.runner.credits, 0)
  assert.equal(paladin.counters.credit, 0)
})

test('Cookbook and a virus install trigger place counters in either resolution order', () => {
  for (const virus of ['pelangi', 'cordyceps']) {
    for (const first of ['cookbook', virus]) {
      const g = fixture()
      put(g, 'cookbook')
      let ordered = false
      const p = put(g, virus, undefined, (d) => {
        if (d.prompt === 'Resolve which ability first?') {
          ordered = true
          return d.options.findIndex((o) => o.id === first)
        }
        return next(d)
      })
      assert.ok(ordered)
      assert.equal(p.counters.virus, 3)
      const lines = g.project('corp').log.filter(line => line.includes('virus counter'))
      assert.equal(lines.length, 2)
      assert.equal(lines[first === 'cookbook' ? 0 : 1], 'Cookbook · Runner places 1 virus counter on ' + p.card.title)
    }
  }
})

test('Tranquilizer actually derezzes its host, paying Saci once', () => {
  const g = fixture(), ice = rez(g, 'palisade')
  put(g, 'saci')
  put(g, 'tranquilizer')
  const before = g.runner.credits
  for (let i = 0; i < 3; i++) play(g.emit('turnStart'))
  assert.equal(ice.rezzed, false)
  assert.equal(g.runner.credits, before + 3)
})

test('A late Aniccam and Buffer Drive miss this turn’s first trash, but can act on a multi-card batch next turn', () => {
  const g = fixture()
  play(g.trash(add(g, 'sure_gamble')))
  put(g, 'aniccam')
  put(g, 'buffer_drive')
  const second = add(g, 'overclock')
  play(g.trash(second))
  assert.equal(second.zone, 'discard')
  assert.equal(g.runner.hand.length, 0)

  g.serial++
  g.flags = {}
  const a = add(g, 'overclock'), b = add(g, 'sure_gamble')
  play(g.trashMany([a, b], 'runner'), (d) => d.prompt?.includes('bottom of your stack') ? label(d, /Sure Gamble/) : next(d))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.deck.at(-1), b)
})

test('Cordyceps swaps unrezzed ice without revealing either name during the two picks', () => {
  const g = fixture()
  const from = put(g, 'palisade', 'hq')
  const to = put(g, 'whitespace', 'rd')
  const virus = put(g, 'cordyceps')
  const picks = [from, to]
  play(g.makeRun('hq'), (d) => {
    if (d.focus !== virus) return next(d)
    const target = picks.shift()!
    const i = d.options.findIndex(o => o.card === target.uid)
    assert.equal(d.options[i].id, undefined)
    for (const piece of [from, to]) {
      assert.ok(!d.prompt?.includes(piece.card.title))
      assert.ok(!d.options[i].label.includes(piece.card.title))
    }
    return i
  })
  assert.equal(picks.length, 0)
  assert.equal(from.server, 'rd')
  assert.equal(to.server, 'hq')
  assert.equal(virus.counters.virus, 1)
})

test('The Nihilist counts virus installs before it enters play', () => {
  const g = fixture()
  put(g, 'pelangi')
  const p = put(g, 'the_nihilist')
  put(g, 'cordyceps')
  assert.equal(p.counters.virus ?? 0, 0)
  g.serial++
  g.flags = {}
  put(g, 'fermenter')
  assert.equal(p.counters.virus, 2)
})

test('The Nihilist reports the payment and the Corp’s response without naming the top card of R&D', () => {
  for (const stop of [true, false]) {
    const g = fixture(), nihilist = put(g, 'the_nihilist')
    nihilist.counters.virus = 2
    const top = add(g, 'offworld_office', 'deck')
    play(g.emit('turnStart'), d => d.side === 'corp' ? d.options.findIndex(o => o.answer === stop) : next(d))
    assert.equal(nihilist.counters.virus, 0)
    assert.equal(g.runner.hand.length, stop ? 0 : 2)
    assert.equal(top.zone, stop ? 'discard' : 'deck')
    for (const seat of ['corp', 'runner'] as const) {
      const { log } = g.project(seat)
      assert.ok(log.includes('Runner spends 2 virus counters to draw 2 cards · The Nihilist'))
      assert.equal(log.includes('Corp trashes the top card of R&D to stop the draw · The Nihilist'), stop)
      assert.ok(!log.some(line => line.includes(top.card.title)))
    }
  }
})

test('Pichação recognizes the earlier click gained with Sable during a run', () => {
  const g = fixture(undefined, 'nyusha_sable_sintashta_symphonic_prodigy')
  put(g, 'palisade', 'rd')
  const p = put(g, 'pichacao')
  g.flags['mark:hq'] = 1
  const before = g.runner.clicks
  play(g.makeRun('hq'))
  play(g.makeRun('rd'))
  assert.equal(g.runner.clicks, before + 2)
  assert.equal(p.zone, 'hand')
  assert.equal(p.host, undefined)
})

test('Stoneship Chart Room’s charge mode must add power if there is a legal target', () => {
  const g = fixture(), room = put(g, 'stoneship_chart_room')
  const first = put(g, 'poison_vial'), other = put(g, 'endurance')
  use(g, room, 'paid', (d) => {
    assert.deepEqual(new Set(d.options.map((o) => o.card)), new Set([first.uid, other.uid]))
    return d.options.findIndex((o) => o.card === other.uid)
  }, 1)
  assert.equal(room.zone, 'discard')
  assert.equal(other.counters.power, 4)
})

test('Ásmund searches for distinct titles before either selected card becomes hosted', () => {
  const g = fixture()
  add(g, 'cordyceps', 'deck')
  add(g, 'pelangi', 'deck')
  const first = add(g, 'pelangi', 'deck')
  let picks = 0
  const host = put(g, 'asmund_pudlat', undefined, (d) => {
    if (!d.prompt?.startsWith('Host a virus')) return next(d)
    picks++
    if (picks === 1) return d.options.findIndex((o) => o.card === first.uid)
    if (picks === 2) {
      assert.equal(first.host, undefined)
      assert.ok(d.options.every((o) => o.id !== first.id))
    }
    return 0
  })
  assert.equal(picks, 2)
  assert.deepEqual(g.hosted(host).map((t) => t.id).sort(), ['cordyceps', 'pelangi'])
})

test('Installing Hush mid-encounter drops the added subroutines, preserving the broken printed one', () => {
  const g = fixture(), ice = rez(g, 'envelopment')
  put(g, 'stick_and_poke')
  const endurance = put(g, 'endurance'), smc = put(g, 'self_modifying_code')
  add(g, 'hush', 'deck')
  const r = run(g, ice)
  play(g.encounterIce(ice), (d) => {
    if (d.phase === 'encounter-ice' && d.side === 'runner') {
      if (endurance.counters.power === 3) {
        assert.equal(r.subs.length, 6)
        return d.options.findIndex((o) => o.card === endurance.uid)
      }
      if (smc.zone === 'installed') return d.options.findIndex((o) => o.card === smc.uid)
    }
    if (d.prompt?.startsWith('Break a subroutine')) return label(d, /Trash this ice|Done/)
    return next(d)
  })
  assert.equal(smc.zone, 'discard')
  assert.equal(ice.zone, 'installed')
  assert.equal(r.ended, false)
  assert.equal(r.flags.lastFullyBroken, 1)
  assert.equal(r.subs.length, 1)
  assert.equal(r.subs[0].by, endurance)
})

test('A forced encounter checks the ice’s server for Living Mural and Tunnel Vision', () => {
  for (const id of ['living_mural', 'tunnel_vision']) {
    const g = fixture(), ice = rez(g, 'karuna', 'rd')
    const breaker = put(g, id)
    g.flags['mark:rd'] = 1
    const r = run(g, undefined, 'hq')
    let used = false
    play(g.encounterIce(ice), (d) => {
      const i = d.options.findIndex((o) => o.kind === 'dynamic-ability' && o.card === breaker.uid)
      if (i === -1) return next(d)
      used = true
      return i
    })
    assert.ok(used, id)
    assert.equal(r.server, 'hq')
    assert.equal(r.ended, false)
  }
})

test('A full break never redirects a payment to a new subroutine inserted between activations', () => {
  const g = fixture(), ice = rez(g, 'envelopment')
  ice.counters.power = 1
  const breaker = put(g, 'marjanah')
  // Exercise a changing subroutine count during a multi-activation plan.
  put(g, mock('red_team', {
    on: { break: function* (g) {
      if (ice.counters.power === 1) {
        ice.counters.power++
        yield* g.emit('powerAdded', ice)
      }
    } },
  }))
  const r = run(g, ice)
  let once = false
  play(g.encounterIce(ice), (d) => {
    if (d.side !== 'runner' || d.phase !== 'encounter-ice' || once) return next(d)
    once = true
    return d.options.findIndex((o) => o.kind === 'dynamic-ability' && o.card === breaker.uid)
  })
  // The original targets were ETR and Trash this ice. The new ETR still fires.
  assert.deepEqual(r.subs.map((s) => s.broken), [true, false, true])
  assert.equal(r.ended, true)
  assert.equal(r.flags.lastFullyBroken, 0)
})

test('The Back recognizes choosing to spend prevention or access counters, including the final counter', () => {
  for (const id of ['wake_implant_v2a_jrj', 'airbladex_jsrf_ed']) {
    const g = fixture()
    const back = put(g, 'the_back')
    add(g, 'sure_gamble')
    const h = put(g, id)
    h.counters.power = 1
    const r = run(g)
    r.flags['breaching:rd'] = 1
    const effect = () => id === 'wake_implant_v2a_jrj' ? g.emit('breach') : g.damage(1, 'net')
    play<unknown>(effect(), () => 0)
    assert.equal(back.counters.power ?? 0, 0)
    play<unknown>(effect(), () => 1)
    assert.equal(back.counters.power, 1)
  }
})

test('Talut’s bonus outlives the resource and expires when the turn ends', () => {
  const g = fixture(), talut = put(g, 'cybertrooper_talut'), breaker = put(g, 'cleaver')
  const base = breaker.card.strength!
  assert.equal(g.strength(breaker), base + 2)
  play(g.trash(talut))
  assert.equal(g.strength(breaker), base + 2)
  g.serial++
  assert.equal(g.strength(breaker), base)
})
