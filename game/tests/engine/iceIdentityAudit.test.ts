import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { canRez } from '../../engine/rez.ts'
import { registry } from '../../registry.ts'
import { breakers } from '../../engine/breakers.ts'
import { needStrength } from '../../engine/breakRequirements.ts'
import { cardMention, cardName, english } from '../../engine/messages.ts'
import { add, fixture, label, next, play, put, rez, run } from '../rulings/rigCases.ts'

const thunderbolt = 'thunderbolt_armaments_peace_through_power'

test('Brasília and Thunderbolt stack in either order. The granted subroutine exists outside encounters', () => {
  for (const first of ['brasilia_government_grid', thunderbolt]) {
    const g = fixture(thunderbolt)
    const grid = rez(g, 'brasilia_government_grid')
    const other = rez(g, 'palisade', 'rd')
    const ice = put(g, 'tithe', 'hq')
    run(g, ice)
    play(g.rez(ice), d => Math.max(0, d.options.findIndex(a => a.id === first || a.card === other.uid)))
    assert.ok(!other.rezzed)
    assert.equal(g.strength(ice), ice.card.strength! + 4)
    assert.deepEqual(g.project('runner').log.filter(line => line.endsWith(' · ' + grid.card.title)), [
      'Corp derezzes ' + other.card.title + ' · ' + grid.card.title,
      ice.card.title + ' gains 3 strength this run · ' + grid.card.title,
    ])
    play(g.trash(grid))
    g.flags.blank = 1
    const sub = g.subs(ice)[2]
    assert.equal(sub.native, false)
    play(g.fireSub(ice, sub))
    assert.equal(g.run!.ended, true)
    g.run = undefined
    assert.equal(g.strength(ice), ice.card.strength)
    assert.equal(g.subs(ice).length, 2)
  }
})

test('Tributary and ezaM strengthen the existing ice even after both sources leave play', () => {
  const g = fixture()
  const before = rez(g, 'palisade')
  const a = rez(g, 'tributary', 'rd')
  const b = rez(g, 'ezam', 'archives')
  run(g, before)
  play(g.fireSub(a, g.subs(a)[1]))
  play(g.fireSub(b, g.subs(b)[1]))
  play(g.trashMany([a, b]))
  const after = rez(g, 'palisade', 'rd')
  assert.equal(g.strength(before), g.strength(after) + 3)
  const tool = put(g, 'cleaver')
  const reason = needStrength(g, tool)
  for (const source of [a, b]) assert.deepEqual(cardMention(reason, source.card), cardName(source))
  g.run!.ice = after
  assert.equal(cardMention(needStrength(g, tool), a.card), undefined)
  g.run = undefined
  assert.equal(g.strength(before), g.strength(after))
})

test('Run-long strength and live modifiers share one source list even when the same ability resolves twice', () => {
  const g = fixture()
  const ice = rez(g, 'palisade', 'hq'), grant = rez(g, 'tributary', 'hq'), rime = rez(g, 'rime', 'hq')
  const tool = put(g, 'cleaver')
  run(g, ice)
  for (let i = 0; i < 2; i++) play(g.fireSub(grant, g.subs(grant)[1]))
  play(g.trash(grant))
  assert.equal(english(needStrength(g, tool)!), 'Tributary + Rime\nRequires strength 7.')
  assert.equal(g.project('runner').choices, undefined, 'automatic boosts do not create board reminders')
  play(g.trash(rime))
  assert.equal(english(needStrength(g, tool)!), 'Tributary\nRequires strength 6.')
})

test('Unsmiling Tsarevna permits a Thunderbolt break in addition to one printed break', () => {
  const g = fixture(thunderbolt)
  const ice = put(g, 'unsmiling_tsarevna', 'hq')
  const breaker = put(g, 'carmen')
  const r = run(g, ice)
  play(g.rez(ice))
  const flow = g.encounterIce(ice)
  assert.equal(flow.next().value?.phase, 'encounter-ice')
  assert.equal(g.breakLimit(ice, breaker), 2)
  assert.ok(g.project('runner').log.includes('Unsmiling Tsarevna · Runner can break only 1 printed subroutine per encounter this run'))
  play(g.breakSubs(breaker, 4, true))
  assert.deepEqual(r.subs.map(s => s.broken), [true, false, false, true])
})

test('Anvil locks printed subroutines only. Its second subroutine makes the Runner trash their own card', () => {
  const g = fixture()
  const ice = rez(g, 'anvil')
  const payment = put(g, 'palisade', 'rd')
  const extra = put(g, 'stick_and_poke')
  const dec = put(g, 'unity')
  const r = run(g, ice)
  const flow = g.encounterIce(ice)
  let step = flow.next()
  while (!step.done && step.value.phase !== 'encounter-ice')
    step = flow.next(Math.max(0, step.value.options.findIndex(a => a.card === payment.uid)))
  assert.equal(payment.zone, 'discard')
  assert.equal(g.breakLimit(ice, dec), 1)
  const log = g.project('runner').log
  assert.ok(log.includes('Anvil · Runner can’t break printed subroutines this encounter'))
  assert.ok(!log.some(line => line.includes(payment.card.title)))
  play(g.breakSubs(dec, 3, true))
  assert.deepEqual(r.subs.map(s => s.broken), [true, false, false])
  play(g.fireSub(ice, r.subs[2]), d => d.options.findIndex(o => o.card === extra.uid))
  assert.equal(g.flags.trashedOwn, 1)
})

test('Gold Farmer ignores Stick and Poke and gives GameNET two separate printed losses', () => {
  const g = fixture('gamenet_where_dreams_are_real')
  const ice = rez(g, 'gold_farmer')
  const breaker = put(g, 'gauss')
  put(g, 'stick_and_poke')
  run(g, ice)
  const flow = g.encounterIce(ice)
  assert.equal(flow.next().value?.phase, 'encounter-ice')
  play(g.breakSubs(breaker, 3, true))
  assert.equal(g.runner.credits, 28)
  assert.equal(g.corp.credits, 32)
})

test('Hafrún expires even if it is trashed before run end', () => {
  const g = fixture()
  const blocker = put(g, 'hafrun', 'hq')
  const barrier = rez(g, 'palisade', 'rd')
  const breaker = put(g, 'cleaver')
  add(g, 'hedge_fund')
  const r = run(g, blocker)
  play(g.rez(blocker))
  assert.ok(g.project('corp').log.includes('Hafrún · Cleaver · Can’t break subroutines this run'))
  play(g.trash(blocker))
  assert.ok(r.flags['noBreak' + breaker.uid])
  const second = run(g, barrier)
  play(g.breakSubs(breaker, 1, true))
  assert.equal(second.subs[0].broken, true)
})

test('Hafrún keeps both the HQ payment and a facedown Runner target private', () => {
  const g = fixture()
  const ice = put(g, 'hafrun', 'hq')
  const tool = put(g, 'cleaver')
  tool.faceup = false
  const cost = add(g, 'offworld_office')
  run(g, ice)
  const start = g.project('corp').log.length
  play(g.rez(ice, Infinity))
  assert.equal(cost.zone, 'discard')
  assert.ok(g.run!.flags['noBreak' + tool.uid])
  for (const seat of ['corp', 'runner'] as const) {
    const lines = g.project(seat).log.slice(start)
    assert.ok(lines.includes('Hafrún · A facedown card · Can’t break subroutines this run'))
    assert.ok(!lines.some(line => /Cleaver|Offworld Office/.test(line)))
  }
})

test('Encounter type declarations identify the actual choice before any subroutine fires', () => {
  for (const id of ['saisentan', 'engram_flush']) {
    const g = fixture()
    const ice = rez(g, id)
    run(g, ice)
    const flow = g.encounterIce(ice)
    const choice = flow.next().value!
    const window = flow.next(label(choice, /^Hardware$/)).value!
    assert.equal(window.phase, 'encounter-ice')
    assert.equal(g.project('runner').choices?.find(c => c.source === ice.uid)?.value, 'hardware')
    assert.equal(g.project('runner').log.at(-1), 'Corp chooses Hardware · ' + ice.card.title)
  }
})

test('Bloop distinguishes ignoring all costs from ignoring only the credit cost', () => {
  const g = fixture()
  const ice = put(g, 'bloop', 'rd')
  assert.equal(canRez(g, ice, 999), false)
  play(g.rez(ice, 999))
  assert.equal(ice.rezzed, false)
  play(g.rez(ice, Infinity))
  assert.equal(ice.rezzed, true)
})

test('Colossus selects both trash targets before any card leaves play', () => {
  const g = fixture()
  const ice = rez(g, 'colossus')
  ice.counters.advancement = 3
  const a = put(g, 'cleaver')
  const b = put(g, 'penumbral_toolkit')
  play(g.fireSub(ice, g.subs(ice)[1]), () => {
    assert.equal(a.zone, 'installed')
    assert.equal(b.zone, 'installed')
    return 0
  })
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(a.marks.trashBatch, b.marks.trashBatch)
})

test('Cloud Eater and Seraph damage costs cannot be prevented and do not pay AU Co.', () => {
  for (const id of ['cloud_eater', 'seraph']) {
    const g = fixture('au_co_the_gold_standard_in_clones')
    const ice = rez(g, id)
    const tool = put(g, 'airbladex_jsrf_ed')
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    const r = run(g, ice)
    // Let the encounter ability fire, then break the actual subroutines.
    play(g.encounterIce(ice), d => {
      if (d.prompt === ice.card.title) return label(d, /^Suffer/)
      if (d.phase === 'encounter-ice') for (const s of r.subs) s.broken = true
      if (d.focus === tool) return d.options.findIndex(a => a.answer === false)
      return next(d)
    })
    assert.equal(tool.counters.power, 3)
    assert.equal(g.runner.hand.length, id === 'seraph' ? 2 : 1)
    assert.ok(!g.corp.identity.counters.power)
  }
})

// Read the expected type, amount and price from the catalog independently
// of the implementation. Start with a neutral rig and match strength.
test('single fixed-price interfaces break only their printed type and charge once per activation', () => {
  const targets = { barrier: 'boto', 'code gate': 'attini', sentry: 'lionsmane' }
  for (const c of Object.values(cards)) {
    const text = c.text
    if (text.split('Interface →').length !== 2 || text.includes('can only interface') || text.includes('instead break')) continue
    const match = /Interface → (\d+)\[credit\]: Break (?:up to )?(\d+) (barrier|code gate|sentry) subroutine/.exec(text)
    if (!match) continue
    for (const [kind, id] of Object.entries(targets)) {
      const g = fixture()
      const p = put(g, c.id)
      const ice = rez(g, id)
      const r = run(g, ice)
      r.phase = 'encounter-ice'
      g.boost(p, Math.max(0, g.strength(ice) - g.strength(p)))
      const abilities = () => breakers(g).filter(o => o.card === p.uid)
      const stop = abilities().find(o => o.breakSelected)
      if (kind !== match[3]) {
        assert.equal(stop, undefined, c.title + ' vs ' + kind)
        continue
      }
      const count: number = +match[2]
      assert.ok(stop?.breakSelected, c.title)
      assert.equal(stop.breakQuote!.per, count, c.title)
      const money = g.runner.credits
      play(stop.breakSelected(r.subs.map((_, i) => i).slice(-count)))
      assert.equal(g.runner.credits, money - +match[1], c.title)
      assert.deepEqual(r.subs.map(s => s.broken), r.subs.map((_, i) => i >= r.subs.length - count), c.title)

      const pump = /^(\d+)\[credit\]: \+(\d+) strength\./m.exec(text)
      if (!pump || text.includes('Spend credits only from stealth')) continue
      const strength = g.strength(p), credits = g.runner.credits
      const boost = abilities().find(o => o.dynamic === 'pump')
      assert.ok(boost, c.title)
      play(boost.exec!())
      assert.equal(g.strength(p), strength + +pump[2], c.title)
      assert.equal(g.runner.credits, credits - +pump[1], c.title)
    }
  }
})

// Independent printed-text oracle for basic subroutines in every slot.
test('basic printed ice subroutines resolve the printed amount from every position', () => {
  for (const c of Object.values(cards).filter(c => c.type === 'ice' && Array.isArray(registry[c.id].subs))) {
    const printed = c.text.split('\n').filter(line => line.startsWith('[subroutine]'))
    for (const [i, line] of printed.entries()) {
      const text = line.slice('[subroutine] '.length)
      const match = /^(End the run|Gain (\d+)\[credit\]|The Runner loses (\d+)\[credit\]|Give the Runner (\d+) tags?|Do (\d+) (core|net) damage)\.$/.exec(text)
      if (!match) continue
      const g = fixture()
      const ice = rez(g, c.id)
      const r = run(g, ice)
      for (let k = 0; k < 5; k++) add(g, 'sure_gamble')
      const credits = g.corp.credits
      play(g.fireSub(ice, r.subs[i]))
      assert.deepEqual(
        [r.ended, g.corp.credits - credits, 30 - g.runner.credits, g.runner.tags, 5 - g.runner.hand.length, g.runner.core],
        [text === 'End the run.', +(match[2] ?? 0), +(match[3] ?? 0), +(match[4] ?? 0), +(match[5] ?? 0), match[6] === 'core' ? +match[5] : 0],
        c.title + ' #' + (i + 1) + ' ' + text,
      )
    }
  }
})
