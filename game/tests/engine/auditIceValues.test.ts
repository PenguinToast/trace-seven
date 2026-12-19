import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { canAdvance } from '../../engine/pieces.ts'
import { rezCost } from '../../engine/rez.ts'
import { add, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'

for (const [id, site, bonus] of [
  ['palisade', 'new', 2], ['turing', 'new', 3], ['bathynomus', 'archives', 3],
  ['crick', 'archives', 3], ['gutenberg', 'rd', 3], ['meru_mati', 'hq', 3],
] as const) test(`${cards[id].title} gains strength only protecting the designated server`, () => {
  const g = fixture()
  for (const server of ['hq', 'rd', 'archives', 'new']) {
    const ice = rez(g, id, server)
    assert.equal(g.strength(ice), ice.card.strength! + (server === site ? bonus : 0))
  }
})

for (const id of ['colossus', 'tree_line', 'logjam', 'hadrians_wall', 'ice_wall', 'shadow', 'fire_wall', 'akhet', 'pharos'])
  test(`${cards[id].title} counts virtual advancement counters toward its strength`, () => {
    const g = fixture()
    const ice = put(g, id, 'hq')
    assert.ok(canAdvance(ice))
    play(g.rez(ice, Infinity))
    const expected = (n: number) => ice.card.strength! +
      (id === 'akhet' ? (n >= 3 ? 3 : 0) : id === 'pharos' ? (n >= 3 ? 5 : 0) : n)
    ice.counters.advancement = 2
    assert.equal(g.strength(ice), expected(2))
    const grid = rez(g, 'satellite_grid')
    assert.equal(g.strength(ice), expected(3))
    play(g.trash(grid))
    assert.equal(g.strength(ice), expected(2))
  })

for (const id of ['wormhole', 'orion', 'asteroid_belt', 'nebula'])
  test(`${cards[id].title} charges three credits less per advancement, including Satellite Grid`, () => {
    const g = fixture()
    const p = put(g, id, 'hq')
    assert.ok(canAdvance(p))
    p.counters.advancement = 1
    assert.equal(rezCost(g, p), p.card.cost! - 3)
    rez(g, 'satellite_grid')
    const before = g.corp.credits
    play(g.rez(p))
    assert.equal(g.corp.credits, before - p.card.cost! + 6)
  })

for (const [id, original, changed] of [
  ['wendigo', 'code gate', 'barrier'], ['changeling', 'barrier', 'sentry'], ['lycan', 'sentry', 'code gate'],
]) test(`${cards[id].title} replaces its subtype on odd advancement counts`, () => {
  const g = fixture(), p = put(g, id, 'hq')
  assert.ok(canAdvance(p))
  play(g.rez(p, Infinity))
  for (const n of [1, 2, 3]) {
    p.counters.advancement = n
    assert.equal(g.subtype(p, changed), n !== 2)
    assert.equal(g.subtype(p, original), n === 2)
  }
})

for (const id of ['trebuchet', 'swarm', 'shinobi', 'checkpoint', 'bulwark', 'grim', 'muckraker', 'fenris', 'grubber'])
  test(`${cards[id].title} gives bad publicity when rezzed, even for free`, () => {
    const g = fixture()
    for (const site of ['hq', 'new']) {
      const before = g.corp.badPub
      rez(g, id, site)
      assert.equal(g.corp.badPub - before, Number(id !== 'grubber' || site === 'hq'))
    }
  })

test('Scatter Field counts unrezzed neighbors, Curtain Wall counts only outer ice, and Seidr includes itself', () => {
  const g = fixture()
  const scatter = rez(g, 'scatter_field')
  assert.equal(g.strength(scatter), scatter.card.strength! + 4)
  const seidr = rez(g, 'seidr_adaptive_barrier')
  assert.equal(g.strength(scatter), scatter.card.strength)
  const wall = rez(g, 'curtain_wall')
  assert.equal(g.strength(wall), wall.card.strength! + 4)
  const other = put(g, 'ice_wall', 'hq')
  assert.equal(g.strength(wall), wall.card.strength)
  assert.equal(g.strength(seidr), seidr.card.strength! + 4)
  play(g.trash(other))
  assert.equal(g.strength(wall), wall.card.strength! + 4)
  assert.equal(g.strength(seidr), seidr.card.strength! + 3)
})

test('Resistor, Information Overload, Capacitor and Hydra count the tag on a connection', () => {
  const g = fixture()
  const connection = put(g, 'kati_jones')
  play(g.play(add(g, 'mca_informant')))
  const overload = rez(g, 'information_overload'), resistor = rez(g, 'resistor')
  const cap = rez(g, 'capacitor'), hydra = rez(g, 'hydra')
  const r = run(g, hydra)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.strength(resistor), 1)
  assert.equal(g.strength(cap), cap.card.strength! + 2)
  assert.equal(g.subs(overload).length, 1)
  const before = g.corp.credits
  play(g.fireSub(cap, g.subs(cap)[0]))
  assert.equal(g.corp.credits, before + 1)
  play(g.fireSub(hydra, r.subs[1]))
  assert.equal(g.corp.credits, before + 6)
  play(g.fireSub(overload, g.subs(overload)[0]))
  assert.equal(connection.zone, 'discard')
  assert.equal(g.strength(resistor), 0)
  assert.equal(g.subs(overload).length, 0)
  play(g.fireSub(hydra, r.subs[1]))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, before + 6)
})

test('Doomscroll, Thoth and Vicsek include additional tags and Vicsek uses the original tag count', () => {
  const g = fixture()
  put(g, 'kati_jones')
  play(g.play(add(g, 'mca_informant')))
  for (let i = 0; i < 8; i++) add(g, 'sure_gamble')
  const doom = rez(g, 'doomscroll'), thoth = rez(g, 'thoth'), vicsek = rez(g, 'vicsek')
  run(g, doom)
  play(g.fireSub(doom, g.subs(doom)[2]))
  assert.equal(g.runner.hand.length, 8)
  g.runner.tags = 1
  play(g.fireSub(doom, g.subs(doom)[2]))
  assert.equal(g.runner.hand.length, 6)
  play(g.fireSub(thoth, g.subs(thoth)[0]))
  assert.equal(g.runner.hand.length, 4)
  const before = g.runner.credits
  play(g.fireSub(thoth, g.subs(thoth)[1]))
  assert.equal(g.runner.credits, before - 2)
  play(g.fireSub(vicsek, g.subs(vicsek)[0]))
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.tags, 3)
})

test('Starlit Knight counts additional tags on encounter and keeps the bonus subroutines for this run', () => {
  const g = fixture()
  put(g, 'kati_jones')
  play(g.play(add(g, 'mca_informant')))
  g.corp.points = 4
  g.runner.tags = 1
  const p = rez(g, 'starlit_knight')
  const r = run(g, p)
  const original = r.subs.length
  play(g.encounterIce(p), d => {
    if (d.phase === 'encounter-ice') {
      assert.equal(r.subs.length, original + 2)
      for (const row of r.subs.slice(0, -1)) row.broken = true
    }
    return next(d)
  })
  assert.ok(r.ended)
  assert.equal(g.subs(p).length, original + 2)
  g.run = undefined
  assert.equal(g.subs(p).length, original)
})

test('Loki copies run-granted nonstandard subtypes and respects Changeling losing barrier', () => {
  const g = fixture()
  const p = rez(g, 'loki'), q = rez(g, 'changeling', 'rd')
  q.counters.advancement = 1
  const r = run(g, p)
  r.flags['runType:grail:' + q.uid] = 1
  play(g.encounterIce(p))
  assert.ok(g.subtype(p, 'grail'))
  assert.ok(g.subtype(p, 'sentry'))
  assert.equal(g.subtype(p, 'barrier'), false)
  assert.ok(r.ended)
  g.run = undefined
  assert.equal(g.subtype(p, 'grail'), false)
})

for (const id of ['swarm', 'masvingo', 'tyrant', 'woodcutter', 'salvage'])
  test(`${cards[id].title} gains functional rows only while rezzed`, () => {
    const g = fixture()
    const ice = put(g, id, 'hq')
    ice.counters.advancement = 2
    assert.equal(canAdvance(ice), id === 'swarm' || id === 'masvingo')
    assert.equal(g.subs(ice).length, 0)
    play(g.rez(ice, Infinity))
    assert.ok(canAdvance(ice))
    assert.equal(g.subs(ice).length, id === 'masvingo' ? 3 : 2)
    const r = run(g, ice)
    const tool = put(g, 'corroder')
    const card = add(g, 'sure_gamble')
    g.runner.credits = 0
    play(g.fireSub(ice, r.subs[1]))
    assert.equal(r.ended, id === 'masvingo' || id === 'tyrant')
    assert.equal(card.zone, id === 'woodcutter' ? 'discard' : 'hand')
    assert.equal(g.runner.tags, Number(id === 'salvage'))
    assert.equal(tool.zone, id === 'swarm' ? 'discard' : 'installed')
  })

test('NEXT counts only rezzed ice, including the piece whose subroutines or strength change', () => {
  const g = fixture(), bronze = rez(g, 'next_bronze')
  const gold = rez(g, 'next_gold', 'rd')
  const silver = put(g, 'next_silver', 'hq'), opal = put(g, 'next_opal', 'archives')
  assert.equal(g.strength(bronze), 2)
  assert.equal(g.subs(opal).length, 0)
  assert.equal(g.subs(silver).length, 0)
  play(g.rez(opal, Infinity))
  play(g.rez(silver, Infinity))
  assert.equal(g.strength(bronze), 4)
  assert.equal(g.subs(opal).length, 4)
  assert.equal(g.subs(silver).length, 4)
  const r = run(g, opal)
  const asset = add(g, 'pad_campaign')
  play(g.fireSub(opal, r.subs[0]))
  assert.equal(asset.zone, 'installed')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  play(g.fireSub(gold, g.subs(gold)[0]))
  assert.equal(g.runner.hand.length, 1)
  play(g.fireSub(silver, g.subs(silver)[3]))
  assert.ok(r.ended)
})

test('IQ and Ashigaru track HQ, including cards drawn after rez', () => {
  const g = fixture()
  const a = rez(g, 'ashigaru'), b = put(g, 'iq', 'hq')
  add(g, 'hedge_fund')
  const before = g.corp.credits
  play(g.rez(b))
  assert.equal(g.corp.credits, before - 1)
  assert.equal(g.strength(b), 1)
  play(g.draw('corp', 2))
  assert.equal(g.strength(b), 3)
  const r = run(g, a)
  assert.equal(r.subs.length, 3)
  play(g.fireSub(a, r.subs[2]))
  assert.ok(r.ended)
})

test('Tour Guide counts rezzed assets across servers and omits upgrades', () => {
  const g = fixture(), ice = rez(g, 'tour_guide')
  const asset = put(g, 'pad_campaign', 'new')
  rez(g, 'satellite_grid')
  assert.equal(g.subs(ice).length, 0)
  play(g.rez(asset))
  const r = run(g, ice)
  assert.equal(r.subs.length, 1)
  play(g.fireSub(ice, r.subs[0]))
  assert.ok(r.ended)
})

test('Hive loses rows and Ireress gains credit losses only after rez', () => {
  const g = fixture(), hive = put(g, 'hive', 'hq'), ire = put(g, 'ireress', 'hq')
  g.corp.points = 3
  g.corp.badPub = 2
  assert.equal(g.subs(hive).length, 5)
  assert.equal(g.subs(ire).length, 0)
  play(g.rez(hive))
  play(g.rez(ire))
  assert.equal(g.subs(hive).length, 2)
  assert.equal(g.subs(ire).length, 2)
  const r = run(g, ire)
  for (const s of r.subs) play(g.fireSub(ire, s))
  assert.equal(g.runner.credits, 28)
})

test('Blockchain gains one leading transfer per pair of faceup transactions', () => {
  const g = fixture(), ice = put(g, 'blockchain', 'hq')
  for (let i = 0; i < 4; i++) add(g, 'hedge_fund', 'discard').faceup = i > 0
  assert.equal(g.subs(ice).length, 2)
  play(g.rez(ice, Infinity))
  const r = run(g, ice)
  assert.equal(r.subs.length, 3)
  const before = g.corp.credits
  for (let i = 0; i < 2; i++) {
    play(g.fireSub(ice, r.subs[i]))
    assert.equal(g.corp.credits, before + i + 1)
    assert.equal(g.runner.credits, 29 - i)
  }
  play(g.fireSub(ice, r.subs[2]))
  assert.ok(r.ended)
})

test('An active current grants News Hound its final subroutine only while rezzed', () => {
  const g = fixture(), ice = put(g, 'news_hound', 'hq')
  play(g.play(add(g, 'enhanced_login_protocol')))
  assert.equal(g.subs(ice).length, 1)
  play(g.rez(ice))
  const r = run(g, ice)
  assert.equal(r.subs.length, 2)
  play(g.fireSub(ice, r.subs[1]))
  assert.ok(r.ended)
})

test('Surveyor counts unrezzed ice on the same server for strength and both traces', () => {
  const g = fixture(), ice = rez(g, 'surveyor')
  put(g, 'ice_wall', 'hq')
  put(g, 'ice_wall', 'rd')
  assert.equal(g.strength(ice), 4)
  const r = run(g, ice)
  for (const [i, s] of r.subs.entries()) {
    play(g.fireSub(ice, s), d => d.side === 'runner' ? 4 : 0)
    assert.equal(g.runner.tags, i * 2)
    assert.equal(r.ended, false)
    play(g.fireSub(ice, s), d => d.side === 'runner' ? 3 : 0)
    assert.equal(g.runner.tags, 2)
    assert.equal(r.ended, i === 1)
  }
})

test('Hagen, Wraparound and Conundrum track the installed types of programs', () => {
  const g = fixture(), a = rez(g, 'hagen'), b = rez(g, 'wraparound'), c = rez(g, 'conundrum')
  const bonuses = () => [a, b, c].map(p => g.strength(p) - p.card.strength!)
  assert.deepEqual(bonuses(), [0, 7, 0])
  const ai = put(g, 'crypsis')
  assert.deepEqual(bonuses(), [-1, 7, 3])
  put(g, 'corroder')
  assert.deepEqual(bonuses(), [-2, 0, 3])
  play(g.fireSub(a, g.subs(a)[0]))
  assert.equal(ai.zone, 'discard')
  assert.deepEqual(bonuses(), [-1, 0, 0])
})
