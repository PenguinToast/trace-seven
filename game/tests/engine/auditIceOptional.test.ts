import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { add, fixture, next, play, put, rez, run, type Answer } from '../rulings/rigCases.ts'
import { LiveCascadeRow } from '../../engine/cascades.ts'
import type { Decision } from '../../engine/api.ts'

function setup(id: string) {
  const g = fixture(), p = rez(g, id)
  const r = run(g, p)
  r.phase = 'encounter-ice'
  const fire = (i: number, answer?: Answer) => play(g.fireSub(p, r.subs[i]), answer)
  return { g, p, r, fire }
}

function decline(d: Decision) {
  const i = d.options.findIndex(o => /^(No|Decline)$/.test(o.label))
  if (i < 0) throw Error('No decline option for ' + d.prompt)
  return i
}

for (const [id, indexes] of [
  ['eli_2_0', [0]], ['flywheel', [0, 1]], ['nerine_2_0', [0, 1]], ['piranhas', [0]],
  ['sleipnir', [0]], ['tapestry', [1]], ['unsmiling_tsarevna', [2]],
] as const) test(`${cards[id].title} can decline each draw without undoing the rest of that subroutine`, () => {
  const { g, fire } = setup(id)
  const top = g.corp.deck[0], credits = g.corp.credits
  for (const i of indexes) {
    add(g, 'sure_gamble')
    fire(i, decline)
    assert.equal(g.corp.deck[0], top)
  }
  assert.equal(g.corp.credits, credits + (id === 'flywheel' ? 2 : 0))
  assert.equal(g.runner.core, id === 'nerine_2_0' ? 2 : 0)
})

test('Anansi’s two draws are independent, and only a Runner who draws pays', () => {
  for (const corp of [true, false]) for (const runner of [true, false]) {
    const { g, fire } = setup('anansi')
    const a = g.corp.deck[0], b = g.runner.deck[0]
    fire(1, d => (d.side === 'runner' ? runner : corp) ? 0 : decline(d))
    assert.equal(a.zone, corp ? 'hand' : 'deck')
    assert.equal(b.zone, runner ? 'hand' : 'deck')
    assert.equal(g.runner.credits, runner ? 28 : 30)
  }
})

test('Vampyronassa can draw zero, one or two of the top cards', () => {
  for (const count of [0, 1, 2]) {
    const { g, fire } = setup('vampyronassa')
    const top = g.corp.deck.slice(0, 3)
    fire(3, () => count)
    assert.equal(g.corp.deck[0], top[count])
    assert.ok(top.slice(0, count).every(p => p.zone === 'hand'))
  }
})

test('Either mode of each Errand Boy row grants only its chosen benefit', () => {
  for (const draw of [true, false]) {
    const { g, fire } = setup('errand_boy')
    const before = g.corp.credits
    for (const i of [0, 1, 2]) {
      fire(i, d => d.options.findIndex(o => (draw ? /^Draw/ : /^Gain/).test(o.label)))
      assert.equal(g.corp.hand.length, draw ? i + 1 : 0)
      assert.equal(g.corp.credits, before + (draw ? 0 : i + 1))
    }
  }
})

for (const [id, n, locations, cost, side] of [
  ['ansel_1_0', 1, ['hand', 'discard'], 1, 'outside'],
  ['ansel_2_0', 2, ['hand', 'discard'], 1, 'outside'],
  ['architect', 0, ['deck'], 0, 'outside'],
  ['architect', 1, ['hand', 'discard'], 1, 'outside'],
  ['bloom', 0, ['hand'], 0, 'elsewhere'],
  ['bloom', 1, ['hand'], 0, 'inside'],
  ['bran_1_0', 0, ['hand', 'discard'], 0, 'inside'],
  ['drafter', 1, ['hand', 'discard'], 0, 'outside'],
  ['howler', 0, ['hand', 'discard'], 0, 'inside'],
  ['minelayer', 0, ['hand'], 0, 'outside'],
  ['mycoweb', 0, ['discard'], 0, 'outside'],
  ['next_opal', 0, ['hand'], 1, 'outside'],
  ['scatter_field', 0, ['hand'], 1, 'outside'],
] as const) test(`${cards[id].title} #${n + 1} · install from any permitted zone or leave all cards in place`, () => {
  for (const source of ['decline', ...locations]) {
    const { g, p, fire } = setup(id)
    const hq = g.servers.find(s => s.id === 'hq')!
    const alt = put(g, 'ice_wall', 'rd')
    const choices = locations.map(zone => add(g, 'eli_1_0', zone))
    const selected = choices.find(q => q.zone === source)
    const before = g.corp.credits
    let offered = false
    fire(n, d => {
      if (!offered) {
        offered = true
        assert.deepEqual(new Set(d.options.filter(o => o.card).map(o => o.card)), new Set(choices.map(q => q.uid)))
        return selected ? d.options.findIndex(o => o.card === selected.uid) : decline(d)
      }
      if (side === 'elsewhere') assert.ok(!d.options.some(o => o.label === 'HQ'))
      const site = d.options.findIndex(o => o.label === (side === 'elsewhere' ? 'R&D' : 'HQ'))
      return site >= 0 ? site : next(d)
    })
    assert.ok(offered)
    assert.equal(g.corp.credits, before - (selected ? cost : 0))
    for (const [i, q] of choices.entries()) assert.equal(q.zone, q === selected ? 'installed' : locations[i])
    if (selected) {
      assert.equal(selected.rezzed, id === 'howler')
      assert.equal(selected.server, side === 'elsewhere' ? alt.server : p.server)
      if (side !== 'elsewhere') assert.equal(hq.ice[side === 'inside' ? 0 : 1], selected)
    }
  }
})

test('Tributary offers an independent free ice install even when the Corp declines to draw', () => {
  for (const draw of [true, false]) for (const install of [true, false]) {
    const { g, fire } = setup('tributary')
    const target = add(g, 'ice_wall'), top = g.corp.deck[0]
    put(g, 'ice_wall', 'rd')
    const before = g.corp.credits
    fire(0, d => {
      if (d.options.some(o => o.label === 'No')) return draw ? 0 : decline(d)
      if (d.options.some(o => o.card === target.uid)) return install ? 0 : decline(d)
      if (d.options.some(o => o.mode === 'decline')) return decline(d)
      assert.ok(!d.options.some(o => o.label === 'HQ'))
      return d.options.findIndex(o => o.label === 'R&D')
    })
    assert.equal(target.zone, install ? 'installed' : 'hand')
    if (install) assert.equal(target.server, 'rd')
    assert.equal(top.zone, draw ? 'hand' : 'deck')
    assert.equal(g.corp.credits, before)
  }
})

for (const [id, n, source, destination] of [
  ['drafter', 0, 'discard', 'hand'], ['empiricist', 0, 'hand', 'deck'],
  ['sleipnir', 1, 'hand', 'deck'], ['sleipnir', 1, 'discard', 'deck'],
  ['tapestry', 2, 'hand', 'deck'],
] as const) test(`${cards[id].title} #${n + 1} · move a card from ${source} or decline`, () => {
  for (const move of [true, false]) {
    const { g, fire } = setup(id)
    const p = add(g, 'project_atlas', source), top = g.corp.deck[0]
    fire(n, d => move ? d.options.findIndex(o => o.card === p.uid) : decline(d))
    assert.equal(p.zone, move ? destination : source)
    if (id === 'empiricist') assert.equal(top.zone, 'hand')
    if (move && destination === 'deck' && id !== 'sleipnir') assert.equal(g.corp.deck[0], p)
  }
})

for (const id of ['yagura', 'ezam']) test(`${cards[id].title} privately keeps or bottoms the inspected top card`, () => {
  for (const bottom of [false, true]) {
    const { g, fire } = setup(id), top = add(g, 'project_atlas', 'deck'), rest = g.corp.deck.slice(1)
    fire(0, d => d.options.findIndex(o => (bottom ? /yes|bottom/i : /no|keep/i).test(o.label)))
    assert.deepEqual(g.corp.deck, bottom ? [...rest, top] : [top, ...rest])
    assert.ok(g.project('runner').log.every(line => !line.includes(top.card.title)))
  }
})

test('Lethe offers both ends of R&D and can also leave the card in Archives', () => {
  for (const choice of ['top', 'bottom', 'decline']) {
    const { g, fire } = setup('lethe'), card = add(g, 'ice_wall', 'discard')
    fire(0, d => {
      if (choice === 'decline') return d.options.some(o => o.card === card.uid) ? decline(d) : next(d)
      return d.options.findIndex(o => o.card === card.uid || o.label.toLowerCase().includes(choice))
    })
    if (choice === 'decline') assert.equal(card.zone, 'discard')
    else assert.equal(g.corp.deck.at(choice === 'top' ? 0 : -1), card)
  }
})

for (const id of ['fairchild', 'wotan', 'meridian'])
  test(`${cards[id].title} shows the consequence of ending the run and lets the Runner pay the alternative`, () => {
    for (const end of [true, false]) {
      const { g, p, fire, r } = setup(id)
      const program = put(g, 'corroder'), resource = put(g, 'kati_jones')
      const before = g.corp.credits
      fire(id === 'meridian' ? 0 : 2, d => {
        assert.equal(d.side, 'runner')
        if (id !== 'meridian') assert.equal(d.options.some(o => o.card === resource.uid), id === 'fairchild')
        const stop = d.options.findIndex(o => /End the run/.test(o.label))
        assert.ok(stop >= 0)
        if (id === 'meridian') assert.match(d.options[stop].label, /Corp gains 4/)
        return end ? stop : id === 'meridian' ? 0 : d.options.findIndex(o => o.card === program.uid)
      })
      assert.equal(r.ended, end)
      assert.equal(g.corp.credits, before + (id === 'meridian' && end ? 4 : 0))
      assert.equal(g.runner.credits, 30)
      if (id === 'meridian') {
        assert.equal(g.runner.scored.includes(p), !end)
        g.check()
        assert.equal(g.runner.points, end ? 0 : -1)
      } else assert.equal(program.zone, end ? 'installed' : 'discard')
    }
  })

for (const [id, row, cost, core] of [
  ['formicary', 0, 2, false], ['semak_samun', 0, 3, false], ['wotan', 3, 1, true], ['fairchild', 3, 1, true],
] as const) test(`${cards[id].title} permits the full damage cost or ends the run, also when the grip is too small`, () => {
  for (const choice of ['pay', 'end', 'short']) {
    const { g, r, fire } = setup(id)
    const size = cost - Number(choice === 'short')
    for (let i = 0; i < size; i++) add(g, 'sure_gamble')
    fire(row, d => {
      assert.notEqual(choice, 'short')
      assert.equal(d.side, 'runner')
      return d.options.findIndex(o => (choice === 'pay' ? /^Yes|damage/i : /^No|end the run/i).test(o.label))
    })
    assert.equal(r.ended, choice !== 'pay')
    assert.equal(g.runner.hand.length, choice === 'pay' ? 0 : size)
    assert.equal(g.runner.core, Number(core && choice === 'pay'))
  }
})

test('Bloodletter lets the Runner mill two instead of trashing a program, but one card cannot cover the cost', () => {
  for (const mill of [true, false]) {
    const { g, fire } = setup('bloodletter'), p = put(g, 'corroder')
    const top = g.runner.deck.slice(0, 2)
    fire(0, d => {
      assert.equal(d.side, 'runner')
      return mill ? d.options.findIndex(o => /stack/.test(o.label) || o.card === p.uid) : 0
    })
    assert.equal(p.zone, mill ? 'installed' : 'discard')
    assert.ok(top.every(q => q.zone === (mill ? 'discard' : 'deck')))
    if (mill) {
      g.runner.deck.length = 1
      fire(0)
      assert.equal(p.zone, 'discard')
      assert.equal(g.runner.deck.length, 1)
    }
  }
})

for (const [id, row, target] of [['ballista', 0, 'corroder'], ['biawak', 0, 'corroder'], ['biawak', 1, 'kati_jones']] as const)
  test(`${cards[id].title} #${row + 1} offers the Corp a trash or end of run`, () => {
    for (const end of [false, true]) {
      const { g, r, fire } = setup(id), rig = put(g, target)
      fire(row, d => {
        assert.equal(d.side, 'corp')
        const mode = d.options.findIndex(o => /End the run/i.test(o.label) === end)
        return mode < 0 ? d.options.findIndex(o => o.card === rig.uid) : mode
      })
      assert.equal(r.ended, end)
      assert.equal(rig.zone, end ? 'installed' : 'discard')
    }
  })

for (const cost of [1, 2, 3]) test(`Either Fairchild ${cost}.0 toll can be satisfied by trashing instead of paying`, () => {
  const { g, fire } = setup('fairchild_' + cost + '_0')
  for (const row of [0, 1]) {
    const card = put(g, 'corroder')
    fire(row, d => d.options.findIndex(o => o.card === card.uid || /^Trash/.test(o.label)))
    assert.equal(card.zone, 'discard')
    assert.equal(g.runner.credits, 30)
    fire(row)
    assert.equal(g.runner.credits, 30 - cost)
    g.runner.credits = 30
  }
})

test('Kamali and Mlinzi let the Runner take damage even when the alternative payment is possible', () => {
  for (const id of ['kamali_1_0', 'mlinzi']) {
    const { g, fire } = setup(id)
    for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
    const targets = ['kati_jones', 'desperado', 'corroder'].map(id => put(g, id))
    for (const row of [0, 1, 2]) {
      const before = g.runner.hand.length
      fire(row, d => d.options.findIndex(o => /damage/.test(o.label)))
      assert.equal(g.runner.hand.length, before - (id === 'mlinzi' ? row + 1 : 1))
      assert.equal(g.runner.deck.length, 8)
      assert.equal(g.runner.core, id === 'mlinzi' ? 0 : row + 1)
      assert.ok(targets.every(p => p.zone === 'installed'))
    }
  }
})

test('Loki offers shuffling the entire grip instead of ending the run', () => {
  for (const shuffle of [true, false]) {
    const { g, r, fire } = setup('loki')
    const grip = [add(g, 'desperado'), add(g, 'corroder')]
    fire(0, d => shuffle ? 0 : decline(d))
    assert.equal(r.ended, !shuffle)
    assert.ok(grip.every(p => p.zone === (shuffle ? 'deck' : 'hand')))
    assert.equal(g.runner.deck.length, 8 + (shuffle ? 2 : 0))
  }
})

test('The Corp can keep an HQ card and let either Boto subroutine pass', () => {
  const { g, r, fire } = setup('boto')
  const payment = add(g, 'hedge_fund')
  fire(1, decline)
  fire(2, decline)
  assert.equal(payment.zone, 'hand')
  assert.equal(r.ended, false)
})

test('Swarm allows refusing an affordable toll and paying a later one', () => {
  const { g, p } = setup('swarm')
  p.counters.advancement = 2
  const tool = put(g, 'corroder'), backup = put(g, 'gordian_blade')
  play(g.fireSub(p, g.subs(p)[0]), d => d.side === 'runner' ? 1 : d.options.findIndex(o => o.card === tool.uid))
  assert.equal(tool.zone, 'discard')
  assert.equal(g.runner.credits, 30)
  play(g.fireSub(p, g.subs(p)[1]))
  assert.equal(backup.zone, 'installed')
  assert.equal(g.runner.credits, 27)
})

test('Tsurugi and Shiro let the Corp spend one credit or accept the printed consequence', () => {
  for (const id of ['tsurugi', 'shiro']) for (const pay of [true, false]) {
    const { g, r, fire } = setup(id), agenda = add(g, 'project_atlas', 'deck')
    const before = g.corp.credits
    fire(id === 'shiro' ? 1 : 0, d => d.side === 'corp' ? Number(!pay) : next(d))
    assert.equal(g.corp.credits, before - Number(pay))
    assert.equal(g.runner.scored.includes(agenda), id === 'shiro' && !pay)
    assert.equal(r.ended, id === 'tsurugi' && !pay)
  }
})

test('Declining Kitsune skips the HQ breach and keeps it installed', () => {
  const { g, p, fire } = setup('kitsune')
  const card = add(g, 'project_atlas')
  fire(0, d => d.side === 'corp' ? decline(d) : next(d))
  assert.equal(card.zone, 'hand')
  assert.equal(p.zone, 'installed')
  assert.equal(g.runner.points, 0)
})

test('Sadaka can shuffle R&D and draw, then decline to pay an HQ card and still trash itself', () => {
  const { g, p, fire } = setup('sadaka')
  const original = [...g.corp.deck], resource = put(g, 'kati_jones')
  fire(0, d => {
    const choice = d.options.findIndex(o => /Shuffle|Yes/.test(o.label))
    return choice < 0 ? next(d) : choice
  })
  assert.equal(g.corp.hand.length, 1)
  assert.notDeepEqual([...g.corp.hand, ...g.corp.deck], original)
  fire(1, d => d.options.some(o => o.card === resource.uid) ? next(d) : decline(d))
  assert.equal(resource.zone, 'installed')
  assert.equal(g.corp.hand.length, 1)
  assert.equal(p.zone, 'discard')
})

test('Herald states the full range and charges only for counters the Corp places', () => {
  for (const n of [-1, 0, 1, 2]) {
    const { g, fire } = setup('herald'), target = put(g, 'ice_wall', 'rd')
    const before = g.corp.credits
    fire(1, d => {
      assert.match(d.prompt!, /0–2 advancement/)
      if (d.options.some(o => o.card === target.uid)) return n < 0 ? decline(d) : 0
      assert.equal(d.options.length, 3)
      return n < 0 ? 1 : n
    })
    assert.equal(target.counters.advancement ?? 0, Math.max(0, n))
    assert.equal(g.corp.credits, before - Math.max(0, n))
  }
})

test('Otoroshi distinguishes skipping the remote card from advancing it zero times', () => {
  for (const n of [-1, 0, 1, 2, 3]) {
    const { g, fire } = setup('otoroshi')
    const target = put(g, 'project_atlas', 'new'), central = put(g, 'crisium_grid', 'hq')
    fire(0, d => {
      if (d.side === 'runner') return d.options.findIndex(o => o.mode === 'pay' || /^Steal/.test(o.label))
      if (d.options.some(o => o.card === target.uid)) {
        assert.ok(!d.options.some(o => o.card === central.uid))
        return n < 0 ? decline(d) : 0
      }
      return Math.max(n, 0)
    })
    assert.equal(g.runner.credits, n < 0 ? 30 : 27)
    assert.equal(target.zone, 'installed')
    assert.equal(target.counters.advancement ?? 0, Math.max(0, n))
  }
})

test('Gatekeeper can return up to three agendas from mixed zones independently of how many cards it drew', () => {
  for (let n = 0; n <= 3; n++) {
    const { g, fire } = setup('gatekeeper')
    const cards = [add(g, 'project_atlas'), add(g, 'project_atlas', 'discard'), add(g, 'offworld_office')]
    const drawn = g.corp.deck.slice(0, n), shuffled = cards.slice(0, 3 - n)
    fire(0, d => {
      if (d.prompt === 'Draw') return n
      assert.ok(!d.options.some(o => drawn.some(q => q.uid === o.card)))
      const i = d.options.findIndex(o => shuffled.some(q => q.uid === o.card))
      return i >= 0 ? i : d.options.findIndex(o => o.mode === 'decline')
    })
    assert.ok(drawn.every(q => q.zone === 'hand'))
    assert.ok(cards.every(q => (q.zone === 'deck') === shuffled.includes(q)))
    assert.equal(g.corp.deck.length, 8 - n + shuffled.length)
  }
})

test('NEXT Sapphire sizes all three independent choices by rezzed NEXT ice and can take fewer', () => {
  for (const n of [0, 1, 2]) {
    const { g, fire } = setup('next_sapphire')
    rez(g, 'next_bronze', 'rd')
    put(g, 'next_bronze', 'archives')
    const archived = Array.from({ length: 3 }, () => add(g, 'project_atlas', 'discard'))
    const picked = archived.slice(0, n)
    const keep = add(g, 'hedge_fund')
    fire(0, d => {
      assert.equal(d.options.length, 3)
      return n
    })
    assert.equal(g.corp.hand.length, n + 1)
    for (const row of [1, 2]) {
      fire(row, d => {
        const i = d.options.findIndex(o => picked.some(q => q.uid === o.card))
        return i >= 0 ? i : d.options.findIndex(o => o.mode === 'decline')
      })
      assert.ok(archived.every(q => q.zone === (picked.includes(q) ? row === 1 ? 'hand' : 'deck' : 'discard')))
      assert.equal(keep.zone, 'hand')
    }
    assert.equal(g.corp.deck.length, 8)
  }
})

test('Hortum can take fewer than two cards and still shuffles and ends the run', () => {
  for (const n of [0, 1, 2]) {
    const { g, p, r, fire } = setup('hortum')
    p.counters.advancement = 3
    const original = [...g.corp.deck], take = original.slice(0, n)
    fire(1, d => {
      const i = d.options.findIndex(o => take.some(q => o.card === q.uid))
      return i >= 0 ? i : d.options.findIndex(o => o.mode === 'decline')
    })
    assert.ok(r.ended)
    assert.ok(take.every(p => p.zone === 'hand'))
    assert.equal(g.corp.deck.length, 8 - n)
    assert.notDeepEqual(g.corp.deck, original.slice(n))
  }
})

test('Mycoweb can decline a discounted rez or pay only the remainder', () => {
  const { g, fire } = setup('mycoweb'), target = put(g, 'eli_1_0', 'rd')
  const before = g.corp.credits
  fire(1, decline)
  assert.equal(g.corp.credits, before)
  assert.ok(!target.rezzed)
  fire(1)
  assert.ok(target.rezzed)
  assert.equal(g.corp.credits, before - 1)
})

test('Lionsmane lets the Runner continue through two net damage instead of jacking out', () => {
  for (const leave of [true, false]) {
    const { g, r, fire } = setup('lionsmane')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    fire(2, d => leave ? 0 : decline(d))
    assert.equal(g.runner.hand.length, leave ? 2 : 0)
    assert.equal(r.ended, leave)
  }
})

for (const id of ['aiki', 'bullfrog', 'chetana', 'clairvoyant_monitor', 'mamba', 'mganga', 'mind_game', 'snowflake', 'upayoga'])
  test(`${cards[id].title} spends both psi bids and compares them for equality, regardless of who bid more`, () => {
    for (const [corp, runner] of [[2, 0], [0, 2], [1, 1]]) {
      const { g, p, r, fire } = setup(id)
      const tool = put(g, 'corroder')
      add(g, 'sure_gamble')
      add(g, 'sure_gamble')
      add(g, 'sure_gamble')
      const before = g.corp.credits, different = corp !== runner
      const destination = corp > runner ? 'archives' : 'rd'
      fire(['mamba', 'chetana'].includes(id) ? 1 : 0, d => {
        if (d.psiBid) return d.side === 'corp' ? corp : runner
        if (id === 'mind_game' && d.side === 'runner') return d.options.some(o => o.answer === false) ? decline(d) : next(d)
        if (id === 'clairvoyant_monitor') return d.options.findIndex(o => o.card === tool.uid)
        return d.options.findIndex(o => o.label === (destination === 'rd' ? 'R&D' : 'Archives'))
      })
      assert.equal(g.corp.credits, before - corp)
      assert.equal(g.runner.credits, 30 - runner - (different && id === 'upayoga' ? 2 : 0))
      assert.equal(r.ended, different && ['snowflake', 'clairvoyant_monitor'].includes(id))
      assert.equal(r.server, different && ['mind_game', 'bullfrog'].includes(id) ? destination : 'hq')
      if (id === 'mind_game') assert.equal(r.flags.stackJack ?? 0, Number(different))
      if (id === 'bullfrog') {
        assert.equal(p.server, r.server)
        assert.equal(g.servers.find(s => s.id === 'hq')!.ice.includes(p), !different)
        assert.equal(g.servers.find(s => s.id === r.server)!.ice.at(-1), p)
      }
      if (id === 'aiki') assert.equal(g.runner.hand.length, different ? 5 : 3)
      if (id === 'chetana') assert.equal(g.runner.hand.length, different ? 0 : 3)
      if (id === 'mamba') assert.equal(p.counters.power ?? 0, Number(different))
      if (id === 'clairvoyant_monitor') assert.equal(tool.counters.advancement ?? 0, Number(different))
      if (id === 'mganga') {
        assert.equal(g.runner.hand.length, different ? 1 : 2)
        assert.equal(p.zone, 'discard')
      }
    }
  })

test('Valentão lets the Runner through on tied credit pools', () => {
  for (const diff of [-1, 0, 1]) {
    const { g, r, fire } = setup('valentao')
    g.corp.credits = g.runner.credits + diff
    fire(2)
    assert.equal(r.ended, diff > 0)
  }
})

test('Colossus needs the third advancement to add a second tag and a resource to the trash', () => {
  for (const amount of [2, 3]) {
    const { g, p, fire } = setup('colossus')
    const program = put(g, 'corroder'), resource = put(g, 'daily_casts')
    p.counters.advancement = amount
    fire(0)
    assert.equal(g.runner.tags, amount - 1)
    fire(1)
    assert.equal(program.zone, 'discard')
    assert.equal(resource.zone, amount === 3 ? 'discard' : 'installed')
  }
})

test('Karunā always deals the first damage before offering to jack out', () => {
  for (const leave of [true, false]) {
    const { g, r, fire } = setup('karuna')
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    fire(0, d => {
      assert.equal(g.runner.hand.length, 2)
      return d.options.findIndex(o => o.answer === leave)
    })
    assert.equal(r.ended, leave)
    if (!r.ended) fire(1)
    assert.equal(g.runner.hand.length, leave ? 2 : 0)
  }
})

test('Sand Storm redirects the run then trashes itself, preserving the new server’s other ice', () => {
  for (const destination of ['rd', 'archives']) {
    const { g, p, r, fire } = setup('sand_storm')
    const other = put(g, 'ice_wall', destination)
    fire(0, d => d.options.findIndex(o => o.label === (destination === 'rd' ? 'R&D' : 'Archives')))
    assert.equal(p.server, destination)
    assert.equal(r.server, destination)
    assert.deepEqual(g.servers.find(s => s.id === destination)!.ice, [other])
    assert.equal(p.zone, 'discard')
    assert.ok(!r.ended)
  }
})

test('Bloom can install outside existing ice or create a new remote for free', () => {
  for (const destination of ['Archives', 'New remote']) {
    const { g, p, fire } = setup('bloom'), target = add(g, 'ice_wall')
    const other = put(g, 'eli_1_0', 'archives'), before = g.corp.credits
    fire(0, d => {
      const i = d.options.findIndex(o => o.card === target.uid || o.label === destination)
      return i >= 0 ? i : next(d)
    })
    assert.equal(g.corp.credits, before)
    assert.ok(target.server && target.server !== p.server)
    if (destination === 'Archives') assert.equal(target.server, 'archives')
    else assert.match(target.server, /^remote/)
    const deployed = g.servers.find(s => s.id === target.server)!
    assert.deepEqual(deployed.ice, destination === 'Archives' ? [other, target] : [target])
  }
})

for (const id of ['eli_1_0', 'searchlight']) test(`Wormhole fires the selected copy of ${cards[id].title}’s identical printed subroutines`, () => {
  for (const row of [0, 1]) {
    const { g, r, fire } = setup('wormhole')
    const target = rez(g, id, 'rd'), charm = put(g, 'lucky_charm')
    target.counters.advancement = 2
    g.flags['success:hq'] = 1
    let checked = false
    fire(0, d => {
      if (d.options.some(o => o.pickPurpose === 'fireSub')) return row
      if (!d.traceBid && d.focus !== charm) return next(d)
      // Even identical descriptions refer to separate instructions. A pending
      // trace or end-run interrupt must retain the selected one for recovery.
      const firing = g.cascades.pending.find(c => c.ice.uid === target.uid)!.rows[0]
      assert.ok(firing instanceof LiveCascadeRow)
      assert.equal(firing.instruction, g.subs(target)[row])
      assert.equal(firing.status, 'resolving')
      checked = true
      return d.traceBid ? 0 : d.options.findIndex(o => o.answer === false)
    })
    assert.ok(checked)
    assert.equal(g.runner.tags, Number(id === 'searchlight'))
    assert.equal(r.ended, id === 'eli_1_0')
    assert.equal(charm.zone, 'installed')
    const fired = g.cascades.project('runner')!.find(c => c.ice.uid === target.uid)!
    assert.equal(fired.rows.length, 1)
    assert.equal(fired.rows[0].status, 'fired')
    assert.ok(fired.rows[0].effects?.some(e => e.kind === (id === 'eli_1_0' ? 'endRun' : 'tags')))
  }
})

for (const id of ['viktor_1_0', 'upayoga', 'bloom']) test(`Wormhole resolves either distinct ${cards[id].title} subroutine on its source ice`, () => {
  for (const row of [0, 1]) {
    const { g, r, fire } = setup('wormhole')
    const source = rez(g, id, 'rd')
    const alternate = rez(g, 'snowflake', 'archives'), target = add(g, 'ice_wall')
    add(g, 'sure_gamble')
    let copies = 0
    fire(0, d => {
      if (d.psiBid) return d.side === 'corp' ? 1 : 0
      if (d.options.some(o => o.card === alternate.uid)) return d.options.findIndex(o => o.card === (copies ? alternate : source).uid)
      if (d.options.some(o => o.pickPurpose === 'fireSub')) return copies++ ? 0 : row
      const i = d.options.findIndex(o => o.card === target.uid || o.label === 'HQ')
      return i >= 0 ? i : next(d)
    })
    const fired = g.cascades.project('runner')!.find(c => c.ice.uid === source.uid)!
    assert.equal(fired.rows[0].label, g.subs(source)[row].label)
    assert.equal(fired.rows[0].status, 'fired')
    assert.equal(r.ended, row === 1 && id !== 'bloom')
    assert.equal(g.runner.core, Number(id === 'viktor_1_0' && row === 0))
    assert.equal(g.runner.credits, id === 'upayoga' && row === 0 ? 28 : 30)
    if (id === 'bloom') {
      assert.equal(target.zone, 'installed')
      assert.equal(target.server, row === 0 ? 'hq' : 'rd')
      if (row === 1) assert.deepEqual(g.servers.find(s => s.id === 'rd')!.ice, [target, source])
    }
  }
})

test('Hammer’s second subroutine can trash hardware or a resource while leaving programs alone', () => {
  for (const hardware of [true, false]) {
    const { g, fire } = setup('hammer')
    const tool = put(g, 'corroder'), hw = put(g, 'desperado'), job = put(g, 'kati_jones')
    fire(1, d => {
      assert.equal(d.side, 'corp')
      assert.ok(!d.options.some(o => o.card === tool.uid))
      return d.options.findIndex(o => o.card === (hardware ? hw : job).uid)
    })
    assert.equal(hw.zone, hardware ? 'discard' : 'installed')
    assert.equal(job.zone, hardware ? 'installed' : 'discard')
    assert.equal(tool.zone, 'installed')
  }
})

test('Loot Box pays the Corp the revealed card’s play or install cost, including zero', () => {
  for (const [id, price] of [['diesel', 0], ['sure_gamble', 5], ['corroder', 2]] as const) {
    const { g, p, fire } = setup('loot_box')
    const choices = ['diesel', 'sure_gamble', 'corroder'].map(name => add(g, name, 'deck'))
    const credits = g.corp.credits, rest = g.runner.deck.slice(3)
    fire(1, d => {
      assert.equal(d.side, 'corp')
      return d.options.findIndex(o => o.id === id)
    })
    assert.equal(g.corp.credits, credits + price)
    assert.equal(p.zone, 'discard')
    for (const q of choices) assert.equal(q.zone, q.id === id ? 'hand' : 'deck')
    assert.notDeepEqual(g.runner.deck.filter(q => rest.includes(q)), rest)
  }
})

for (const id of ['tithe', 'whitespace', 'anvil']) test(`Mycoweb resolves either row of ${cards[id].title} without an encounter`, () => {
  for (const row of [0, 1]) {
    const { g, r, fire } = setup('mycoweb')
    const q = rez(g, id, 'rd')
    const tool = put(g, 'corroder'), grip = add(g, 'sure_gamble')
    g.runner.credits = 6
    const credits = g.corp.credits
    fire(id === 'tithe' ? 2 : 3, d => d.focus === q && d.options.some(o => o.pickPurpose === 'fireSub') ? row : next(d))
    assert.equal(g.corp.credits, credits + Number(id === 'tithe' && row === 1 || id === 'anvil' && row === 0))
    assert.equal(g.runner.credits, row === 0 && id === 'whitespace' ? 3 : row === 0 && id === 'anvil' ? 5 : 6)
    assert.equal(grip.zone, id === 'tithe' && row === 0 ? 'discard' : 'hand')
    assert.equal(tool.zone, id === 'anvil' && row === 1 ? 'discard' : 'installed')
    assert.equal(r.ended, id === 'whitespace' && row === 1)
  }
})

test('Mycoweb can resolve any of the four distinct subroutines on another copy', () => {
  for (const row of [0, 1, 2, 3]) {
    const { g, r, fire } = setup('mycoweb')
    const copy = rez(g, 'mycoweb', 'rd')
    const sentry = rez(g, 'tithe', 'archives'), gate = rez(g, 'whitespace', 'rd')
    const dark = put(g, 'eli_1_0', 'hq'), archived = add(g, 'ice_wall', 'discard')
    const grip = add(g, 'sure_gamble'), before = g.corp.credits
    let chosen = false
    fire(3, d => {
      if (d.options.some(o => o.pickPurpose === 'fireSub')) {
        if (d.focus !== copy) return 0
        chosen = true
        return row
      }
      if (d.prompt?.startsWith('Resolve a subroutine')) {
        const ids = chosen ? [sentry.uid, gate.uid] : [copy.uid]
        return d.options.findIndex(o => o.card && ids.includes(o.card))
      }
      return next(d)
    })
    assert.ok(chosen)
    assert.equal(archived.zone, row === 0 ? 'installed' : 'discard')
    assert.equal(dark.rezzed, row === 1)
    assert.equal(g.corp.credits, before - Number(row === 1))
    assert.equal(grip.zone, row === 2 ? 'discard' : 'hand')
    assert.equal(g.runner.credits, row === 3 ? 27 : 30)
    assert.equal(r.ended, false)
  }
})

test('Metamorph swaps only the chosen pair of ice or root cards and preserves their counters', () => {
  for (const root of [false, true]) {
    const { g, p, fire } = setup('metamorph')
    const sites = ['hq', 'rd', 'archives']
    const walls = sites.map(site => put(g, 'ice_wall', site))
    const upgrades = sites.map(site => put(g, 'crisium_grid', site))
    const choices = root ? upgrades : walls
    choices[1].counters.advancement = 2
    fire(0, d => {
      const pick = d.focus === p ? choices[1] : choices[2]
      const i = d.options.findIndex(o => o.card === pick.uid)
      return i >= 0 ? i : next(d)
    })
    assert.deepEqual(choices.map(t => t.server), ['hq', 'archives', 'rd'])
    assert.equal(choices[1].counters.advancement, 2)
    assert.deepEqual((root ? walls : upgrades).map(t => t.server), sites)
    assert.equal(p.server, 'hq')
  }
})

for (const [id, first, second] of [
  ['sagittarius', 'corroder', 'mimic'], ['taurus', 'cyberfeeder', 'docklands_pass'],
]) test(`${cards[id].title} trashes only the Corp’s chosen target when the successful trace is below five`, () => {
  const { g, fire } = setup(id)
  const a = put(g, first), b = put(g, second)
  fire(0, d => d.traceBid ? 0 : d.options.findIndex(o => o.card === b.uid))
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
})
