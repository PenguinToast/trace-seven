import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { add, fire, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'
import { pick, scored } from '../rulings/corpRulingsHelpers.ts'

test('Printed ice subroutines match the card in order, including on ice with granted lines', () => {
  for (const card of Object.values(cards)) {
    if (card.type !== 'ice') continue
    const printed = [...card.text.matchAll(/^\[subroutine\] *(.+)$/gm)].map(m => m[1])
    const g = fixture(), ice = put(g, card.id, 'hq')
    for (const active of [false, true]) {
      ice.rezzed = active
      const actual = g.subs(ice).filter(s => s.native !== false).map(s => s.label)
      assert.deepEqual(actual, printed, card.id)
    }
  }
})

test('At threat three, Ablative Barrier can install ice from Archives on another server', () => {
  for (const points of [2, 3]) {
    const g = fixture(), barrier = put(g, 'ablative_barrier', 'hq')
    const ice = add(g, 'palisade', 'discard')
    g.runner.points = points
    run(g, barrier)
    play(g.rez(barrier), d => pick(d, ice, /^R&D/))
    assert.equal(ice.server, points === 3 ? 'rd' : undefined)
    assert.equal(ice.zone, points === 3 ? 'installed' : 'discard')
  }
})

test('Bumi can trash a hosted trojan as it turns on, before firing any subroutines', () => {
  const g = fixture(), ice = put(g, 'bumi_1_0', 'hq')
  const trojan = put(g, 'botulus'), ordinary = put(g, 'cleaver')
  run(g, ice)
  play(g.rez(ice), d => pick(d, trojan))
  assert.equal(trojan.zone, 'discard')
  assert.equal(ordinary.zone, 'installed')
})

test('Klevetnik pays the Runner to suppress Daily Casts through the next Corp turn', () => {
  const g = fixture(), ice = put(g, 'klevetnik', 'hq'), card = put(g, 'daily_casts')
  run(g, ice)
  play(g.rez(ice), d => pick(d, card))
  assert.equal(g.runner.credits, 32)
  assert.equal(card.marks.muted, g.serial + 1)
  g.move(ice, 'discard')
  const status = () => g.project('runner').rig.find(f => f.uid === card.uid)?.suppressed
  assert.deepEqual(status(), { source: ice.id, until: 'nextCorpTurn' })
  g.serial++
  g.active = 'corp'
  assert.deepEqual(status(), { source: ice.id, until: 'corpTurn' })
  g.move(card, 'hand')
  play(g.install(card, undefined, Infinity))
  assert.equal(status(), undefined)
})

test('Ansel and Trebuchet can trash installed hardware, and Trebuchet gives bad publicity on rez', () => {
  for (const id of ['ansel_1_0', 'trebuchet']) {
    const g = fixture(), p = put(g, 'pennyshaver'), ice = rez(g, id)
    assert.equal(g.corp.badPub, Number(id === 'trebuchet'))
    run(g, ice)
    fire(g, ice)
    assert.equal(p.zone, 'discard', id)
  }
})

test('Ansel can trash a facedown installed Runner card without identifying it before the choice', () => {
  const g = fixture(), ice = rez(g, 'ansel_1_0')
  const hidden = put(g, 'unity'), other = put(g, 'daily_casts')
  hidden.faceup = false
  run(g, ice)
  fire(g, ice, 0, d => {
    const i = d.options.findIndex(o => o.card === hidden.uid)
    assert.ok(i >= 0)
    assert.equal(d.options[i].id, undefined)
    assert.ok(!d.options[i].label.includes(hidden.card.title))
    return i
  })
  assert.equal(hidden.zone, 'discard')
  assert.equal(hidden.faceup, true)
  assert.equal(other.zone, 'installed')
})

test('Ansel 2.0 pays to install ice over another piece while Mycoweb ignores that cost', () => {
  for (const [id, index, cost] of [['ansel_2_0', 2, 1], ['mycoweb', 0, 0]] as const) {
    const g = fixture(), ice = rez(g, id)
    put(g, 'tithe', 'rd')
    const fromArchives = add(g, 'palisade', 'discard')
    run(g, ice)
    fire(g, ice, index, d => pick(d, fromArchives, /^R&D/, 'Decline'))
    assert.equal(fromArchives.server, 'rd')
    assert.equal(g.corp.credits, 30 - cost)
  }
})

test('Biawak can trash an installed program or end the run if there is none', () => {
  for (const installed of [true, false]) {
    const g = fixture(), ice = rez(g, 'biawak')
    const target = installed ? put(g, 'cleaver') : undefined
    const r = run(g, ice)
    fire(g, ice, 0, d => target ? pick(d, target) : next(d))
    assert.equal(r.ended, !installed)
    if (target) assert.equal(target.zone, 'discard')
  }
})

test('Doomscroll counts its own tag before the conditional damage fires', () => {
  for (const tags of [0, 1]) {
    const g = fixture()
    g.runner.tags = tags
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    rez(g, 'doomscroll')
    play(g.makeRun('hq'))
    assert.equal(g.runner.tags, tags + 1)
    assert.equal(g.runner.hand.length, tags ? 0 : 2)
    assert.ok(!g.winner)
  }
})

test('Funhouse charges 4 credits to avoid the subroutine tag', () => {
  for (const credits of [3, 4]) {
    const g = fixture(), ice = rez(g, 'funhouse')
    run(g, ice)
    g.runner.credits = credits
    fire(g, ice, 0, d => pick(d, /^Pay/))
    assert.equal(g.runner.credits, credits === 4 ? 0 : 3)
    assert.equal(g.runner.tags, Number(credits < 4))
  }
})

test('Each unbroken Gold Farmer subroutine charges separately', () => {
  for (const credits of [5, 6]) {
    const g = fixture()
    g.runner.credits = credits
    rez(g, 'gold_farmer')
    play(g.makeRun('hq'))
    assert.equal(!!g.flags.success, credits === 6)
    assert.equal(g.runner.credits, credits === 6 ? 0 : 2)
  }
})

test('Knowledge Seeker privately reorders only the first four cards of R&D', () => {
  const g = fixture(), ice = rez(g, 'knowledge_seeker')
  for (const id of ['greenmail', 'tithe', 'palisade', 'offworld_office']) add(g, id, 'deck')
  const first = g.corp.deck.slice(0, 4).reverse(), rest = g.corp.deck.slice(4)
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  play(g.fireSub(ice, r.subs[1]), d => pick(d, ...first))
  assert.deepEqual(g.corp.deck, [...first, ...rest])
  assert.ok(!g.project('runner').log.some(s => s.includes('Greenmail')))
})

test('Lycian Multi-Munition with all three subtypes drains, trashes, then pays and ends the run', () => {
  const g = fixture(), card = put(g, 'leech')
  rez(g, 'lycian_multi_munition', 'hq', d => d.options.findIndex(o => o.label.split(' + ').length === 3))
  play(g.makeRun('hq'))
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.credits, 29)
  assert.equal(card.zone, 'discard')
  assert.equal(g.corp.credits, 31)
  assert.ok(!g.flags.success)
})

test('N-Pot’s third subroutine and Starlit Knight’s extra line turn on at threat four', () => {
  for (const points of [3, 4]) {
    const g = fixture(), ice = rez(g, 'n_pot')
    g.corp.points = points
    const r = run(g, ice)
    fire(g, ice, 2)
    assert.equal(r.ended, points === 4)
    for (const tags of [0, 1]) {
      const h = fixture()
      scored(h, 'send_a_message')
      if (points === 4) scored(h, 'greenmail')
      h.runner.tags = tags
      rez(h, 'starlit_knight')
      play(h.makeRun('hq'), d => {
        if (d.phase === 'encounter-ice') {
          const labels = h.run!.subs.map(s => s.label)
          assert.deepEqual(labels.slice(0, 2), ['Give the Runner 1 tag.', 'Give the Runner 1 tag.'])
          assert.deepEqual(labels.slice(2), points === 4 && tags ? ['End the run.'] : [])
        }
        return next(d)
      })
      assert.equal(h.runner.tags, tags + 2)
      assert.equal(!!h.flags.success, points < 4 || tags === 0)
    }
  }
})

test('Piranhas checks the hand counts after the draw and damage, and a tie lets the run through', () => {
  for (const size of [1, 2]) {
    const g = fixture()
    for (let i = 0; i < size; i++) add(g, 'sure_gamble')
    rez(g, 'piranhas')
    play(g.makeRun('hq'))
    assert.equal(g.corp.hand.length, 1)
    assert.equal(g.runner.hand.length, size - 1)
    assert.equal(!!g.flags.success, size === 2)
  }
})

test('Sorocaban Blade can trash one card per encounter, then a different type next time', () => {
  const g = fixture(), hardware = put(g, 'docklands_pass'), program = put(g, 'leech')
  rez(g, 'sorocaban_blade')
  play(g.makeRun('hq'))
  assert.equal(hardware.zone, 'discard')
  assert.equal(program.zone, 'installed')
  play(g.makeRun('hq'))
  assert.equal(program.zone, 'discard')
})

test('Vampyronassa offers a two-card draw', () => {
  const g = fixture(), ice = rez(g, 'vampyronassa')
  run(g, ice)
  fire(g, ice, 3, d => pick(d, /2/))
  assert.equal(g.corp.hand.length, 2)
})

test('Wave counts itself and rezzed harmonics on other servers, excluding unrezzed ones', () => {
  const g = fixture(), ice = rez(g, 'wave')
  rez(g, 'echo', 'rd')
  put(g, 'echo', 'archives')
  run(g, ice)
  fire(g, ice)
  assert.equal(g.corp.credits, 32)
})
