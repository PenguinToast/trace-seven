import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { choose, type Memory } from '../../ai.ts'
import type { Decision, Piece } from '../../engine/api.ts'
import { createRun } from '../../engine/state.ts'
import { english } from '../../engine/messages.ts'
import { add, exercise as play } from '../rulings/corpRulingsHelpers.ts'

function position() {
  const m = new Match('interaction', decks['starter-corp'], decks['starter-runner'])
  m.active = 'runner'
  m.serial = 2
  m.turn = 1
  m.runner.credits = m.corp.credits = 20
  return m
}
function put(m: Match, id: string, server?: string, free = true) {
  const p = add(m, id)
  play(m.install(p, server, free ? Infinity : 0), (d) =>
    d.prompt?.includes('Trash an existing') ? d.options.length - 1 : 0,
  )
  return p
}
function run(m: Match, ice?: Piece) {
  return (m.run = createRun(ice?.server ?? 'rd', { ice, phase: 'approach-ice', position: 1 }))
}
const index = (d: Decision, kind: string) => d.options.findIndex((t) => t.kind === kind)
function fullBreak(d: Decision) {
  const i = index(d, 'dynamic-ability')
  return i >= 0 ? i : index(d, 'continue')
}

test('Gold Farmer drains once per broken subroutine, even across consecutive encounters with AirbladeX installed', () => {
  const m = position(),
    ice = put(m, 'gold_farmer', 'rd')
  play(m.rez(ice))
  put(m, 'gauss')
  const air = put(m, 'airbladex_jsrf_ed')
  for (const balance of [16, 12]) {
    run(m, ice)
    play(m.encounterIce(ice), fullBreak)
    assert.equal(m.runner.credits, balance)
    assert.ok(!m.run!.ended)
  }
  // A break trigger is not a preventable "when encountered" ability.
  assert.equal(air.counters.power, 3)
})
test('NRDB 833 835 · AirbladeX prevents Saisentan before type selection, then prevents multiple damage', () => {
  const m = position(),
    ice = put(m, 'saisentan', 'rd')
  const tool = put(m, 'airbladex_jsrf_ed')
  play(m.rez(ice))
  run(m, ice)
  const hand = m.runner.hand.length
  play(m.encounterIce(ice), (d) => {
    assert.notEqual(d.side, 'corp')
    return d.phase === 'encounter-ice' ? index(d, 'continue') : 0
  })
  assert.equal(tool.counters.power, 2)
  assert.equal(m.runner.hand.length, hand - 3)
  play(m.damage(2), () => 2)
  assert.equal(tool.zone, 'discard')
  assert.equal(m.runner.hand.length, hand - 3)
})
test('NRDB 676 787 788 · Echo gains a counter on its own rez and keeps it when paying for Bloop', () => {
  const m = position(),
    echo = put(m, 'echo', 'rd'),
    bloop = put(m, 'bloop', 'hq')
  play(m.rez(echo))
  assert.equal(echo.counters.power, 1)
  play(m.rez(bloop))
  assert.ok(!echo.rezzed && bloop.rezzed)
  const view = m.project('runner')
  const receipt = view.boardReceipts?.findLast(r => r.kind === 'price')
  assert.ok(receipt?.extra)
  assert.equal(english(receipt.extra), 'Derezzed Echo')
  assert.match(view.log[receipt.at - 1], /^Corp rezzes Bloop/)
  assert.ok(view.log.slice(0, receipt.at - 1).every(line => !line.includes('Bloop')))
  assert.equal(echo.counters.power, 1)
  play(m.rez(echo))
  assert.equal(m.subs(echo).length, 2)
})
test('NRDB 746 · Hush removes a rez requirement and leaves printed subroutines', () => {
  const m = position(),
    b = put(m, 'bloop', 'rd')
  play(m.rez(b))
  assert.ok(!b.rezzed)
  const h = put(m, 'hush')
  assert.equal(h.host, b)
  play(m.rez(b))
  assert.ok(b.rezzed)
  assert.equal(m.subs(b).length, 3)
  play(m.trash(h))
  assert.equal(b.marks.suppressHost, 0)
})
test('NRDB 1156 · Chromatophores grants code gate to unrezzed Palisade, raising its rez cost with Cat’s Cradle', () => {
  const m = position(),
    ice = put(m, 'palisade', 'hq')
  put(m, 'cats_cradle')
  put(m, 'chromatophores')
  assert.ok(m.subtype(ice, 'code gate'))
  const before = m.corp.credits
  play(m.rez(ice))
  assert.equal(before - m.corp.credits, 4)
  const price = m.project('runner').boardReceipts?.findLast(r => r.kind === 'price')
  assert.deepEqual(price?.parts.map(p => [english(p.label), p.amount]), [["Cat's Cradle", 1]])
  run(m, ice)
  play(m.encounterIce(ice), fullBreak)
  assert.ok(!m.run!.ended)
})
test('NRDB 1154 1155 · GameDragon extends current pumps only while hosted', () => {
  const m = position(),
    ice = put(m, 'karuna', 'rd'),
    b = put(m, 'echelon')
  play(m.rez(ice))
  run(m, ice)
  const base = m.strength(b)
  const sources = () => m.project('runner').rig.find(f => f.uid === b.uid)!.strengthSources!
    .map(s => [english(s.label), s.amount])
  const before = sources()
  let pumped = false,
    tool: Piece | undefined
  play(m.encounterIce(ice), (d) => {
    if (!pumped) {
      pumped = true
      return d.options.findIndex((o) => o.label.startsWith('+2 strength'))
    }
    if (!tool) {
      assert.deepEqual(sources(), [...before, ['This encounter', 2]])
      tool = put(m, 'gamedragon_pro')
    }
    return fullBreak(d)
  })
  assert.equal(m.strength(b), base + 3)
  assert.deepEqual(sources(), [...before, ['This run', 2], [tool!.card.title, 1]])
  play(m.trash(tool!))
  assert.equal(m.strength(b), base)
  assert.deepEqual(sources(), before)
})
test('Stealth and trash-only sources cannot be spent as pool credits', () => {
  const m = position(),
    stealth = put(m, 'mantle'),
    trash = put(m, 'azimat'),
    breaker = put(m, 'corsair')
  const funds = m.runner.credits
  run(m)
  m.run!.credits = 3
  assert.equal(m.money('runner', 'stealth', breaker), 1)
  assert.equal(m.money('runner', 'play', breaker), funds + 3)
  assert.equal(m.money('runner', 'trash'), funds + 5)
  assert.throws(() => play(m.fund('runner', 2, { purpose: 'stealth', target: breaker })), /Unpayable/)
  play(m.fund('runner', 1, { purpose: 'stealth', target: breaker }))
  assert.equal(stealth.counters.credit, 0)
  assert.equal(trash.counters.credit, 2)
  assert.equal(m.run!.credits, 3)
  assert.equal(m.runner.credits, funds)
})
test('NRDB 1199 1200 · Bling only trashes cards on itself at the end of the Runner turn', () => {
  const m = position(),
    bling = put(m, 'bling')
  const read = put(m, 'read_write_share')
  const hold = m.hosted(read)[0]
  assert.ok(hold)
  const visible = m.project('corp').rig.find((f) => f.id === 'read_write_share')!
  assert.equal(visible.hosted![0].id, undefined)
  m.active = 'corp'
  put(m, 't400_memory_diamond')
  const blingHold = m.hosted(bling).slice()
  play(m.emit('turnEnd'))
  assert.ok(m.hosted(bling).length)
  m.active = 'runner'
  play(m.emit('turnEnd'))
  assert.ok(blingHold.every((q) => q.zone === 'discard'))
  assert.deepEqual(m.hosted(read), [hold])
})
test('Konjin collects secret bids before payment and resumes the enclosing encounter', () => {
  for (const [corp, runner] of [[0, 0], [1, 2]]) {
    const m = position(),
      psi = put(m, 'konjin', 'rd'),
      target = put(m, 'doomscroll', 'hq')
    play(m.rez(psi))
    play(m.rez(target))
    run(m, psi)
    const c = m.corp.credits,
      r = m.runner.credits
    const bids: number[] = []
    play(m.encounterIce(psi), (d) => {
      if (d.options[0]?.pickPurpose === 'psiBid') {
        assert.equal(m.corp.credits, c)
        assert.equal(m.runner.credits, r)
        assert.ok(!m.project('runner').log.some((t) => t.includes('bid')))
        for (const side of ['corp', 'runner'] as const) {
          assert.ok(!m.project(side).events?.some(e => e.kind === 'psi'))
        }
        const n = d.side === 'corp' ? corp : runner
        bids.push(n)
        return n
      }
      return d.phase === 'encounter-ice' ? index(d, 'continue') : 0
    })
    assert.deepEqual(bids, [corp, runner])
    for (const side of ['corp', 'runner'] as const) {
      const result = m.project(side).events?.filter(e => e.kind === 'psi')
      assert.deepEqual(result?.map(e => [e.id, e.corp, e.runner]), [['konjin', corp, runner]])
    }
    assert.equal(m.runner.tags, corp === runner ? 0 : 1)
    assert.equal(m.project('runner').log.includes('Encounter Doomscroll · Konjin'), corp !== runner)
    assert.equal(m.corp.credits, c - corp)
    assert.equal(m.runner.credits, r - runner)
    assert.equal(m.run!.ice, psi)
    assert.ok(!m.run!.ended)
  }
})
test('NRDB 1134 · N-Pot always has three subroutines; lower threat makes two inert', () => {
  const m = position(),
    ice = put(m, 'n_pot', 'rd')
  play(m.rez(ice))
  const subs = m.subs(ice)
  assert.equal(subs.length, 3)
  const r = run(m, ice)
  play(subs[1].effect(m, ice))
  play(subs[2].effect(m, ice))
  assert.ok(!r.ended)
  m.corp.points = 2
  play(subs[1].effect(m, ice))
  assert.ok(r.ended)
})
test('NRDB 861 862 863 864 · Banner prevents Tree Line ending the run but does not break the subroutine', () => {
  const m = position(),
    ice = put(m, 'tree_line', 'rd'),
    b = put(m, 'banner')
  play(m.rez(ice))
  const r = run(m, ice),
    before = m.corp.credits
  r.flags['noBreak' + b.uid] = 1
  play(m.encounterIce(ice), (d) => {
    const idx = d.options.findIndex((o) => o.id === 'banner')
    return idx >= 0 ? idx : index(d, 'continue')
  })
  assert.equal(m.corp.credits, before + 1)
  assert.ok(!r.ended && r.subs[0].fired && !r.subs[0].broken)
})
test('NRDB 638 639 640 762 763 764 · mark identification is shared, persists when cards leave, and waits for turn start', () => {
  const m = position(),
    p = put(m, 'virtuoso'),
    q = put(m, 'tunnel_vision')
  const marks = () => Object.keys(m.flags).filter((t) => t.startsWith('mark:'))
  assert.equal(marks().length, 0)
  play(m.emit('turnStart'))
  assert.equal(marks().length, 1)
  const assigned = marks()
  play(m.trash(p))
  play(m.trash(q))
  assert.deepEqual(marks(), assigned)
})
test('NRDB 920 · Starlit Knight counts tags before the subroutines resolve', () => {
  const m = position(),
    p = put(m, 'starlit_knight', 'hq')
  m.corp.points = m.corp.extraPoints = 4
  play(m.rez(p))
  const r = run(m, p)
  play(m.encounterIce(p), (d) => index(d, 'continue'))
  assert.equal(m.runner.tags, 2)
  assert.ok(!r.ended)
  assert.equal(m.subs(p).length, 2)
})
test('Bots resume deterministically after a JSON round trip of private observations', () => {
  const m = new Match('policy', decks.built, decks.docklands)
  const memories: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
  let n = 0
  while (!m.winner) {
    assert.ok(++n < 1200)
    const side = m.actingSeat
    const v = m.project(side)
    const roundTrip = JSON.parse(JSON.stringify(memories[side]))
    const expected = choose(v, 'hard', memories[side])
    assert.equal(choose(v, 'hard', roundTrip), expected)
    m.apply(side, expected)
  }
})
test('Returning Descent to HQ trashes trojans instead of hiding them in the grip', () => {
  const m = position(),
    ice = put(m, 'descent', 'rd'),
    p = put(m, 'saci')
  play(m.rez(ice))
  m.active = 'corp'
  play(m.emit('turnStart'))
  assert.ok(m.corp.hand.includes(ice))
  assert.ok(m.runner.discard.includes(p))
  assert.ok(!m.rig.includes(p))
})

test('Principia only discounts breakers that survive freeing memory', () => {
  const m = position()
  for (let i = 0; i < 4; i++) put(m, 'unity')
  m.runner.credits = 0
  const p = put(m, 'principia', undefined, false)
  assert.equal(p.zone, 'hand')
  assert.equal(m.canInstall(p), false)
  play(m.trash(m.rig[0]))
  const other = put(m, 'conduit')
  m.runner.credits = 1
  play(m.install(p))
  assert.equal(other.zone, 'discard')
  assert.equal(p.zone, 'installed')
  assert.equal(m.runner.credits, 0)
})

test('NRDB 650 · Cezve cannot pay for a program if trashed to free memory', () => {
  const m = position()
  const funding = put(m, 'cezve')
  for (let i = 0; i < 3; i++) put(m, 'unity')
  run(m)
  m.runner.credits = 0
  const p = put(m, 'principia', undefined, false)
  assert.equal(p.zone, 'installed')
  assert.equal(funding.zone, 'installed')
  assert.equal(funding.counters.credit, 0)
  assert.equal(m.memory(), 4)
})
