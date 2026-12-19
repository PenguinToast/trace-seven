import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { breakers } from '../../engine/breakers.ts'
import { canRez } from '../../engine/rez.ts'
import { runCosts } from '../../engine/run.ts'
import { add, fixture, next, options, play, put, rez, run } from '../rulings/rigCases.ts'

for (const id of ['archangel', 'herald', 'sapper', 'chrysalis']) {
  test(`${cards[id].title} is revealed during R&D access but its encounter does not trigger in Archives`, () => {
    for (const zone of ['discard', 'deck'] as const) {
      const g = fixture(), program = put(g, 'corroder')
      const target = add(g, id, zone)
      for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
      const before = g.corp.credits
      const r = run(g, undefined, zone === 'deck' ? 'rd' : 'archives')
      play(g.access(target), d => {
        if (id === 'archangel' && d.side === 'corp' && /encounter/i.test(d.prompt ?? ''))
          return Math.max(0, d.options.findIndex(o => /^Yes|^Pay/.test(o.label)))
        return next(d)
      })
      const sprung = zone === 'deck'
      if (sprung) assert.ok(g.project('corp').log.some(line => line.includes(target.card.title) && /access/i.test(line)))
      assert.equal(r.flags.encounters ?? 0, Number(sprung))
      if (id === 'archangel') assert.equal(program.zone, sprung ? 'hand' : 'installed')
      if (id === 'sapper') assert.equal(program.zone, sprung ? 'discard' : 'installed')
      if (id === 'herald') assert.equal(g.corp.credits, before + 2 * Number(sprung))
      if (id === 'chrysalis') assert.equal(g.runner.hand.length, 4 - 2 * Number(sprung))
    }
  })
}

for (const id of ['archer', 'enforcer_1_0'])
  test(`${cards[id].title} cannot be rezzed by forfeiting Word on the Street`, () => {
    const g = fixture(), ice = put(g, id, 'hq')
    const protectedCard = put(g, 'word_on_the_street')
    const agenda = put(g, 'project_atlas', 'new')
    play(g.emit('beforeScore', agenda))
    assert.ok(g.corp.scored.includes(protectedCard))
    assert.equal(canRez(g, ice), false)
    g.addToScore(agenda, 'corp')
    assert.equal(canRez(g, ice), true)
    play(g.rez(ice), d => {
      assert.ok(!d.options.some(o => o.card === protectedCard.uid))
      return next(d)
    })
    assert.ok(ice.rezzed)
    assert.ok(g.corp.scored.includes(protectedCard))
    assert.ok(!g.corp.scored.includes(agenda))
  })

for (const id of ['data_raven', 'free_lunch', 'mamba', 'viktor_2_0'])
  test(`${cards[id].title} spends a hosted power counter exactly once`, () => {
    const g = fixture(), ice = rez(g, id)
    const card = add(g, 'sure_gamble')
    const menu = () => options(g, ice, g.run?.phase ?? 'paid')
    assert.equal(menu().length, 0)
    const r = run(g, ice)
    if (id === 'mamba') play(g.fireSub(ice, r.subs[1]), d => Number(d.side === 'corp'))
    else play(g.fireSub(ice, r.subs[0]))
    assert.equal(ice.counters.power, 1)
    g.run = undefined
    if (id === 'mamba') {
      assert.equal(menu().length, 0)
      run(g, ice)
    }
    assert.equal(menu().length, 1)
    play(menu()[0].exec!())
    assert.equal(ice.counters.power ?? 0, 0)
    assert.equal(menu().length, 0)
    assert.equal(g.runner.tags, Number(id === 'data_raven'))
    assert.equal(g.runner.credits, 30 - Number(id === 'free_lunch'))
    assert.equal(g.runner.core, Number(id === 'viktor_2_0'))
    assert.equal(card.zone, ['mamba', 'viktor_2_0'].includes(id) ? 'discard' : 'hand')
  })

for (const id of ['hortum', 'swordsman', 'turing']) test(`${cards[id].title} bars AI programs at the printed threshold`, () => {
  const g = fixture(), ice = rez(g, id)
  const ai = put(g, 'crypsis')
  const specialist = put(g, id === 'swordsman' ? 'ninja' : 'gordian_blade')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  for (const p of [ai, specialist]) g.boost(p, 8)
  const usable = (uid: string) => breakers(g).some(o => o.card === uid && o.breakSelected)
  if (id === 'hortum') {
    ice.counters.advancement = 2
    assert.ok(usable(ai.uid))
    rez(g, 'satellite_grid')
  }
  assert.equal(usable(ai.uid), false)
  assert.ok(usable(specialist.uid))
})

test('Guard defeats Femme Fatale even when it is the named target', () => {
  const g = fixture(), ice = rez(g, 'guard')
  put(g, 'femme_fatale')
  const r = run(g, ice)
  play(g.encounterIce(ice), d => {
    assert.doesNotMatch(d.prompt ?? '', /bypass/i)
    return next(d)
  })
  assert.ok(r.ended)
})

test('Tithonium trashes a hosted program on rez and cannot receive a new Parasite', () => {
  const g = fixture(), ice = put(g, 'tithonium', 'hq')
  const hosted = put(g, 'rook')
  g.rehost(ice, hosted)
  play(g.rez(ice, Infinity))
  assert.equal(hosted.zone, 'discard')
  const other = rez(g, 'palisade', 'rd')
  const parasite = put(g, 'parasite', undefined, d => {
    assert.ok(!d.options.some(o => o.card === ice.uid))
    return next(d)
  })
  assert.equal(parasite.host, other)
})

test('Ice Carver lowers ordinary ice but neither Lotus Field nor Self-Adapting Code Wall', () => {
  const g = fixture()
  put(g, 'ice_carver')
  for (const id of ['lotus_field', 'self_adapting_code_wall', 'palisade']) {
    const p = rez(g, id)
    run(g, p).phase = 'encounter-ice'
    assert.equal(g.strength(p), p.card.strength! - Number(id === 'palisade'))
  }
})

test('Thimblerig can exchange servers at the beginning of the Corp turn, preserving counters', () => {
  const g = fixture(), p = rez(g, 'thimblerig'), q = put(g, 'ice_wall', 'rd')
  q.counters.advancement = 1
  play(g.emit('turnStart'))
  assert.equal(p.server, 'hq')
  g.active = 'corp'
  play(g.emit('turnStart'), d => Math.max(0, d.options.findIndex(o => o.card === q.uid)))
  assert.equal(p.server, 'rd')
  assert.equal(q.server, 'hq')
  assert.equal(q.counters.advancement, 1)
})

test('Snoop publicly reveals the grip on encounter before making its trace', () => {
  const g = fixture(), ice = rez(g, 'snoop')
  const grip = [add(g, 'sure_gamble'), add(g, 'corroder')]
  run(g, ice)
  play(g.encounterIce(ice))
  assert.equal(ice.counters.power, 1)
  const log = g.project('corp').log.join('\n')
  for (const p of grip) {
    assert.ok(log.includes(p.card.title))
    assert.equal(p.zone, 'hand')
  }
})

test('Uroboros blocks subsequent runs only if the first trace succeeds', () => {
  const g = fixture(), p = rez(g, 'uroboros')
  const r = run(g, p)
  play(g.fireSub(p, r.subs[0]), d => d.side === 'runner' ? 4 : 0)
  assert.ok(!runCosts(g, 'rd').restriction)
  play(g.fireSub(p, r.subs[0]))
  assert.equal(r.ended, false)
  g.run = undefined
  assert.ok(runCosts(g, 'rd').restriction)
})

for (const [id, i, n] of [['zed_1_0', 0, 1],['zed_1_0', 1, 1],['zed_2_0', 2, 2]] as const)
  test(`${cards[id].title} row ${i + 1} checks for a click spent on a different bioroid this run`, () => {
    const g = fixture(), zed = rez(g, id), eli = rez(g, 'eli_1_0')
    const r = run(g, eli)
    r.phase = 'encounter-ice'
    for (let k = 0; k < n; k++) add(g, 'sure_gamble')
    play(g.fireSub(zed, g.subs(zed)[i]))
    assert.equal(g.runner.core, 0)
    const offer = breakers(g).find(o => o.card === eli.uid && o.breakSelected)
    assert.ok(offer)
    play(offer.breakSelected!([0]))
    assert.equal(g.runner.clicks, 3)
    play(g.fireSub(zed, g.subs(zed)[i]))
    assert.equal(g.runner.core, n)
  })

test('Both Interrupt 0 taxes stack on each use of an icebreaker', () => {
  const g = fixture(), tax = rez(g, 'interrupt_0'), ice = rez(g, 'ice_wall')
  const p = put(g, 'corroder')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  for (const s of g.subs(tax)) play(g.fireSub(tax, s))
  const offer = breakers(g).find(o => o.card === p.uid && o.breakSelected)
  assert.ok(offer)
  play(offer.breakSelected!([0]))
  assert.ok(r.subs[0].broken)
  assert.equal(g.runner.credits, 27)
})

test('Vikram locks programs, but the Runner can still use paid abilities printed on ice', () => {
  const g = fixture(), ice = rez(g, 'vikram_1_0')
  const ai = put(g, 'crypsis')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  g.boost(ai, 8)
  assert.ok(breakers(g).some(o => o.card === ai.uid && o.breakSelected))
  play(g.fireSub(ice, r.subs[0]))
  assert.equal(breakers(g).some(o => o.card === ai.uid), false)
  assert.ok(breakers(g).some(o => o.card === ice.uid && o.breakSelected))
})

test('Inazuma prevents jacking out until the next encounter and protects that encounter from breaking', () => {
  const g = fixture(), p = rez(g, 'inazuma'), nextIce = rez(g, 'pop_up_window')
  const decoder = put(g, 'gordian_blade')
  const r = run(g, p)
  for (const s of r.subs) play(g.fireSub(p, s))
  play(g.jackOut())
  assert.equal(r.ended, false)
  r.ice = nextIce
  let seen = false
  play(g.encounterIce(nextIce), d => {
    if (d.phase === 'encounter-ice') {
      seen = true
      assert.equal(breakers(g).some(o => o.card === decoder.uid && o.breakSelected), false)
    }
    return next(d)
  })
  assert.ok(seen)
  assert.equal(r.ended, false)
  play(g.jackOut())
  assert.ok(r.ended)
})

test('Loki copies the three Sorocaban Blade subroutines without copying its trash limit', () => {
  const g = fixture(), p = rez(g, 'loki')
  rez(g, 'sorocaban_blade', 'rd')
  const targets = ['kati_jones', 'desperado', 'corroder'].map(id => put(g, id))
  run(g, p)
  play(g.encounterIce(p))
  assert.deepEqual(targets.map(q => q.zone), ['discard', 'discard', 'discard'])
})

test('Preventing a Sorocaban Blade trash leaves its limit available for the next row', () => {
  const g = fixture(), p = rez(g, 'sorocaban_blade')
  const resource = put(g, 'kati_jones'), guard = put(g, 'fall_guy')
  const hardware = put(g, 'desperado'), program = put(g, 'corroder')
  run(g, p)
  play(g.encounterIce(p), d => {
    const target = d.options.findIndex(o => o.card === resource.uid)
    return target < 0 ? next(d) : target
  })
  assert.equal(resource.zone, 'installed')
  assert.equal(guard.zone, 'discard')
  assert.equal(hardware.zone, 'discard')
  assert.equal(program.zone, 'installed')
})

for (const [copy, target] of [['ravana_1_0', 'eli_1_0'], ['upayoga', 'snowflake']])
  test(`Loki keeps ${cards[copy].title}’s target restrictions when resolving its copied subroutine`, () => {
    const g = fixture(), p = rez(g, 'loki')
    const source = rez(g, copy, 'rd'), other = rez(g, target, 'archives')
    rez(g, 'palisade')
    const r = run(g, p)
    let choices = 0
    play(g.encounterIce(p), d => {
      if (d.prompt === 'Choose ice') {
        if (++choices === 1) return d.options.findIndex(o => o.card === source.uid)
        // Ravana specifies another bioroid. Upayoga can use any psi
        // ice, including Loki, which has itself gained the psi subtype.
        const expected = copy === 'upayoga' ? [p, source, other] : [source, other]
        assert.deepEqual(new Set(d.options.map(o => o.card)), new Set(expected.map(q => q.uid)))
        return d.options.findIndex(o => o.card === other.uid)
      }
      if (choices === 2 && /psi/i.test(d.prompt ?? '') && d.side === 'corp') return 1
      return next(d)
    })
    assert.equal(choices, 2)
    assert.ok(r.ended)
  })
