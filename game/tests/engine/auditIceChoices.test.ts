import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { add, fixture, next, play, put, rez, run, type Answer } from '../rulings/rigCases.ts'

function encounter(id: string, grip = 0) {
  const g = fixture()
  for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
  const ice = rez(g, id)
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  return { g, r, ice, resolve: (i: number, answer?: Answer) => play(g.fireSub(ice, r.subs[i]), answer) }
}

test('Aiki makes the Runner draw two cards only on mismatched psi bids', () => {
  const { g, resolve } = encounter('aiki')
  resolve(0, () => 1)
  assert.equal(g.runner.hand.length, 0)
  resolve(0, d => d.side === 'runner' ? 2 : 0)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.credits, 27)
})

for (const [id, n] of [['anansi', 5],['shiro', 3],['sadaka', 3],['knowledge_seeker', 4]] as const)
  test(`${cards[id].title} can reverse the top ${n} cards of R&D without disturbing the rest`, () => {
    const { g, resolve } = encounter(id)
    const expected = g.corp.deck.slice(0, n).reverse().concat(g.corp.deck.slice(n))
    let pick = 0
    resolve(id === 'knowledge_seeker' ? 1 : 0, d => {
      assert.equal(d.side, 'corp')
      const i = d.options.findIndex(o => o.card === expected[pick]?.uid)
      if (i >= 0) { pick++; return i }
      return Math.max(0, d.options.findIndex(o => /No|order|arrange/i.test(o.label)))
    })
    assert.deepEqual(g.corp.deck.map(p => p.uid), expected.map(p => p.uid))
  })

test('Either Boto toll costs a card from HQ, and no payment means no end of run', () => {
  for (const i of [1, 2]) {
    const { g, r, resolve } = encounter('boto')
    resolve(i)
    assert.equal(r.ended, false)
    const payment = add(g, 'hedge_fund')
    resolve(i, d => d.options.findIndex(o => o.card === payment.uid))
    assert.equal(payment.zone, 'discard')
    assert.ok(r.ended)
  }
})

test('Border Control counts itself and neighboring unrezzed ice but not ice on other servers', () => {
  const { g, resolve } = encounter('border_control')
  put(g, 'ice_wall', 'hq')
  put(g, 'ice_wall', 'rd')
  const before = g.corp.credits
  resolve(0)
  assert.equal(g.corp.credits, before + 2)
})

test('Architect installs ice from Archives with the normal install cost on its second row', () => {
  const { g, resolve } = encounter('architect')
  const target = add(g, 'ice_wall', 'discard'), before = g.corp.credits
  resolve(1, d => {
    const i = d.options.findIndex(o => o.card === target.uid || o.label === 'HQ')
    return i === -1 ? next(d) : i
  })
  assert.equal(target.server, 'hq')
  assert.equal(g.corp.credits, before - 1)
})

test('Both Builder rows can advance another eligible ice on the same server', () => {
  const { g, resolve } = encounter('builder')
  const target = put(g, 'ice_wall', 'hq')
  rez(g, 'ice_wall', 'rd')
  for (const i of [0, 1]) {
    resolve(i, d => {
      assert.deepEqual(d.options.map(o => o.card), [target.uid])
      return 0
    })
    assert.equal(target.counters.advancement, i + 1)
  }
})

test('Datapike mandates full payment and takes nothing if the Runner is short', () => {
  for (const credit of [1, 2]) {
    const { g, r, resolve } = encounter('datapike')
    g.runner.credits = credit
    resolve(0)
    assert.equal(g.runner.credits, credit % 2)
    assert.equal(r.ended, credit < 2)
  }
})

test('Enforcer trashes all virtual resources and leaves connections and programs alone', () => {
  const { g, resolve } = encounter('enforcer_1_0')
  const keep = [put(g, 'kati_jones'), put(g, 'corroder')]
  const virtual = [put(g, 'dreamnet'), put(g, 'ice_carver')]
  resolve(3)
  assert.deepEqual(virtual.map(p => p.zone), ['discard', 'discard'])
  assert.deepEqual(keep.map(p => p.zone), ['installed', 'installed'])
})

test('Errand Boy can alternate credit and draw modes across all three rows', () => {
  const { g, resolve } = encounter('errand_boy')
  const before = g.corp.credits, top = g.corp.deck[0]
  for (const i of [0, 1, 2]) resolve(i, d => d.options.findIndex(o => (i === 1 ? /Draw/ : /Gain/).test(o.label)))
  assert.equal(g.corp.credits, before + 2)
  assert.equal(top.zone, 'hand')
})

for (const cost of [1, 2, 3]) test(`Fairchild ${cost}.0 charges the printed price per row or makes the Runner trash`, () => {
  const { g, resolve } = encounter('fairchild_' + cost + '_0')
  const card = put(g, 'corroder')
  g.runner.credits = cost
  resolve(0, d => d.options.findIndex(o => o.creditCost === cost || o.card === card.uid))
  assert.equal(card.zone, 'installed')
  assert.equal(g.runner.credits, 0)
  resolve(1)
  assert.equal(card.zone, 'discard')
})

for (const id of ['fairchild_3_0', 'fairchild']) test(`${cards[id].title} gives the correct player the choice of core damage or ending the run`, () => {
  for (const end of [true, false]) {
    const { g, r, resolve } = encounter(id, 1)
    resolve(id === 'fairchild' ? 3 : 2, d => {
      assert.equal(d.side, id === 'fairchild' ? 'runner' : 'corp')
      return d.options.findIndex(o => !!o.subEffect?.end === end)
    })
    assert.equal(r.ended, end)
    assert.equal(g.runner.core, Number(!end))
  }
})

test('Each Harvester row draws three cards then discards excess grip cards', () => {
  const { g, resolve } = encounter('harvester', 4)
  for (const i of [0, 1]) {
    const old = g.runner.hand.slice()
    const drawn = g.runner.deck.slice(0, 3)
    const discards = [old[1], ...drawn.slice(1, 2 + i)]
    let pick = 0
    resolve(i, d => {
      assert.equal(d.side, 'runner')
      const target = discards[pick++]
      const index = d.options.findIndex(o => o.card === target?.uid)
      return index >= 0 ? index : next(d)
    })
    assert.equal(g.runner.deck.length, 5 - i * 3)
    assert.equal(g.runner.discard.length, 2 + i * 3)
    assert.equal(g.runner.hand.length, 5)
    for (const card of [...old, ...drawn])
      assert.equal(card.zone, discards.includes(card) ? 'discard' : 'hand')
  }
})

for (const [id, side, rows] of [
  ['bloop', 'corp', [1, 2]], ['stavka', 'corp', [0, 1]], ['grim', 'corp', [0]],
  ['anvil', 'runner', [1]], ['tribunal', 'runner', [0, 1, 2]],
  ['information_overload', 'runner', [0, 1]],
] as const) test(`${cards[id].title} lets the ${side} choose which installed cards survive its trash subroutines`, () => {
  const g = fixture()
  if (id === 'bloop') rez(g, 'echo', 'rd')
  if (id === 'information_overload') g.runner.tags = 2
  const ice = rez(g, id)
  const rig = ['corroder', 'mimic', 'gordian_blade', 'cyberfeeder'].map(card => put(g, card))
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  const targets = side === 'corp' ? [rig[2], rig[1]] : [rig[3], rig[2], rig[1]]
  for (const [i, row] of rows.entries()) {
    play(g.fireSub(ice, r.subs[row]), d => {
      assert.equal(d.side, side)
      if (side === 'corp') assert.ok(d.options.every(o => o.card !== rig[3].uid))
      const index = d.options.findIndex(o => o.card === targets[i].uid)
      return index >= 0 ? index : next(d)
    })
    for (const card of rig)
      assert.equal(card.zone, targets.slice(0, i + 1).includes(card) ? 'discard' : 'installed')
  }
})

test('Each Hydra subroutine checks whether the Runner is tagged as it resolves', () => {
  const { g, r, resolve } = encounter('hydra', 4)
  const before = g.corp.credits
  resolve(2)
  assert.equal(g.runner.tags, 1)
  assert.equal(r.ended, false)
  resolve(0)
  assert.equal(g.runner.hand.length, 1)
  resolve(1)
  assert.equal(g.corp.credits, before + 5)
  resolve(2)
  assert.ok(r.ended)
})

test('Kamali offers only the printed type of installed card as an alternative to core damage', () => {
  const { g, resolve } = encounter('kamali_1_0', 3)
  const rig = ['kati_jones', 'desperado', 'corroder'].map(id => put(g, id))
  for (const [i, p] of rig.entries()) {
    resolve(i, d => {
      assert.equal(d.side, 'runner')
      assert.deepEqual(d.options.filter(o => o.card).map(o => o.card), [p.uid])
      return d.options.findIndex(o => o.card === p.uid)
    })
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.core, i)
    resolve(i)
    assert.equal(g.runner.core, i + 1)
  }
})

test('Mlinzi costs two, three or four cards from the stack and cannot accept partial payment', () => {
  for (const i of [0, 1, 2]) {
    const { g, resolve } = encounter('mlinzi', 3)
    const cost = i + 2
    g.runner.deck.length = 2 * cost - 1
    resolve(i)
    assert.equal(g.runner.deck.length, cost - 1)
    assert.equal(g.runner.hand.length, 3)
    resolve(i)
    assert.equal(g.runner.deck.length, cost - 1)
    assert.equal(g.runner.hand.length, 3 - (i + 1))
  }
})

test('Mausolus changes its credit, damage and tag subroutines at three advancements', () => {
  for (const n of [2, 3]) {
    const { g, ice, r, resolve } = encounter('mausolus', 3)
    ice.counters.advancement = n
    const before = g.corp.credits
    resolve(0)
    resolve(1)
    resolve(2)
    assert.equal(g.corp.credits, before + (n === 2 ? 1 : 3))
    assert.equal(g.runner.hand.length, n === 2 ? 2 : 0)
    assert.equal(g.runner.tags, 1)
    assert.equal(r.ended, n === 3)
  }
})

test('Macrophage removes only a virus from the heap if the trace succeeds', () => {
  const { g, resolve } = encounter('macrophage')
  const virus = add(g, 'datasucker', 'discard'), keep = add(g, 'corroder', 'discard')
  resolve(2, d => d.side === 'runner' ? 2 : 0)
  assert.equal(virus.zone, 'discard')
  resolve(2)
  assert.equal(virus.marks.removed, 1)
  assert.equal(keep.zone, 'discard')
})

test('A duplicated Saisentan arrow does exactly one bonus hit, even if that hit trashes a matching card', () => {
  const g = fixture(), ice = rez(g, 'saisentan'), double = rez(g, 'tl_dr')
  const r = run(g, double)
  const program = add(g, 'corroder')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  play(g.fireSub(double, r.subs[0]))
  r.ice = ice
  play(g.encounterIce(ice), d => {
    if (d.phase === 'encounter-ice') {
      assert.equal(r.subs.length, 6)
      // Only the copy of the first printed subroutine fires.
      for (const [i, row] of r.subs.entries()) row.broken = i !== 1
    }
    return next(d)
  })
  assert.equal(program.zone, 'hand')
  assert.equal(g.runner.hand.length, 4)
})

for (const id of ['sherlock_1_0', 'sherlock_2_0', 'sandman'])
  test(`${cards[id].title} moves a different program with each row to the printed destination`, () => {
    const { g, resolve } = encounter(id)
    const pair = [put(g, 'corroder'), put(g, 'gordian_blade')]
    for (const [i, p] of pair.entries()) {
      if (id !== 'sandman') {
        resolve(i, d => d.side === 'runner' ? 4 : 0)
        assert.equal(p.zone, 'installed')
      }
      resolve(i, d => Math.max(0, d.options.findIndex(o => o.card === p.uid)))
      if (id === 'sandman') assert.equal(p.zone, 'hand')
      else assert.equal(g.runner.deck.at(id === 'sherlock_1_0' ? 0 : -1)?.uid, p.uid)
    }
  })

test('Both Searchlight traces follow the counter count independently', () => {
  const { g, ice, resolve } = encounter('searchlight')
  ice.counters.advancement = 2
  for (const i of [0, 1]) {
    resolve(i, d => d.side === 'runner' ? 2 : 0)
    assert.equal(g.runner.tags, i)
    resolve(i, d => d.side === 'runner' ? 1 : 0)
    assert.equal(g.runner.tags, i + 1)
  }
})

for (const id of ['orion', 'ravana_1_0'])
  test(`${cards[id].title} resolves uncopied subroutines only on eligible rezzed ice`, () => {
    const { g, resolve } = encounter(id, 2)
    const target = rez(g, 'viktor_1_0', 'rd'), other = rez(g, 'ice_wall', 'archives')
    put(g, 'eli_1_0', 'archives')
    for (const i of id === 'orion' ? [1] : [0, 1]) {
      const before = g.runner.core
      resolve(i, d => {
        if (d.prompt === 'Choose ice') {
          assert.deepEqual(new Set(d.options.map(o => o.card)), new Set(id === 'orion' ? [target.uid, other.uid] : [target.uid]))
          return d.options.findIndex(o => o.card === target.uid)
        }
        return next(d)
      })
      assert.equal(g.runner.core, before + 1)
    }
  })

test('Whirlpool prevents jacking out even after it trashes itself', () => {
  const { g, ice, r, resolve } = encounter('whirlpool')
  resolve(0)
  assert.equal(ice.zone, 'discard')
  play(g.jackOut())
  assert.equal(r.ended, false)
})

test('Gyri Labyrinth and Lockdown leave the Corp hand and draw unaffected after the run', () => {
  const { g, resolve } = encounter('gyri_labyrinth')
  resolve(0)
  const ice = rez(g, 'lockdown')
  play(g.fireSub(ice, g.subs(ice)[0]))
  g.run = undefined
  assert.equal(g.handSize('runner'), 3)
  assert.equal(g.handSize('corp'), 5)
  play(g.draw('corp', 1))
  play(g.draw('runner', 1))
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.runner.hand.length, 0)
})

test('Either Hudson row limits the breach to one access even with R&D Interface', () => {
  for (const i of [0, 1]) {
    const g = fixture(), p = rez(g, 'hudson_1_0', 'rd')
    put(g, 'r_d_interface')
    const second = add(g, 'project_atlas', 'deck')
    const first = add(g, 'project_atlas', 'deck')
    const r = run(g, p)
    play(g.fireSub(p, r.subs[i]))
    play(g.breach('rd'))
    assert.ok(g.runner.scored.includes(first))
    assert.equal(second.zone, 'deck')
  }
})

test('Saisentan is the source of Bankhar’s replacement net damage', () => {
  const g = fixture()
  rez(g, 'saisentan')
  put(g, 'tsakhia_bankhar_gantulga')
  for (let i = 0; i < 7; i++) add(g, 'sure_gamble')
  play(g.emit('turnStart'), d => d.options.findIndex(o => o.label === 'HQ'))
  play(g.makeRun('hq'))
  assert.equal(g.runner.hand.length, 1)
})

test('Saisentan does no bonus net damage when a gained core damage subroutine trashes the chosen type', () => {
  const g = fixture(), ice = rez(g, 'saisentan')
  ice.marks['gained:bioroid'] = 1
  play(g.play(add(g, 'wetwork_refit')))
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const r = run(g, ice)
  play(g.encounterIce(ice), d => {
    if (d.phase === 'encounter-ice') {
      assert.equal(r.subs.length, 4)
      for (const row of r.subs.slice(1)) row.broken = true
    }
    return next(d)
  })
  assert.equal(g.runner.core, 1)
  assert.equal(g.runner.hand.length, 4)
})
