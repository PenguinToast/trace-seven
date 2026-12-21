import test from 'node:test'
import assert from 'node:assert/strict'
import type { Action } from '../../types.ts'
import { add, put, rez } from '../rulings/rigCases.ts'
import { whenOffered, board, play, run, endTurn, either, ask, take, success, trash } from './runnerTable.ts'

for (const id of ['account_siphon', 'diversion_of_funds', 'vamp', 'wanton_destruction']) {
  test(id + ' can replace a breach for zero, spend more, or steal instead', () => {
    for (const n of [0, 3, -1]) {
      const { g, e, balance } = board(id)
      const agenda = add(g, 'project_atlas')
      const destroy = id === 'wanton_destruction',
        siphon = id === 'account_siphon',
        vamp = id === 'vamp',
        diversion = id === 'diversion_of_funds'
      play(g, e, n >= 0 || destroy ? n : diversion ? 'decline' : 'breach')
      const spend = Math.max(0, n)
      assert.equal(agenda.zone, n < 0 ? 'scored' : destroy && n ? 'discard' : 'hand')
      assert.equal(g.runner.points, n < 0 ? 2 : 0)
      assert.equal(g.runner.tags, siphon && n >= 0 ? 2 : vamp && n > 0 ? 1 : 0)
      assert.equal(g.runner.clicks, 5 - (destroy ? spend : Number(diversion)))
      assert.equal(g.corp.credits, 30 - (destroy ? 0 : spend))
      assert.equal(g.runner.credits, balance + spend * (siphon ? 2 : vamp ? -1 : diversion ? 1 : 0))
    }
  })
}

test('Embezzle trashes and pays only for the named type', () => {
  for (const type of ['asset', 'ice', 'operation', 'upgrade']) {
    const { g, e, balance } = board('embezzle')
    const a = add(g, 'hedge_fund'),
      b = add(g, 'ice_wall')
    play(g, e, type)
    assert.equal(a.zone, type === 'operation' ? 'discard' : 'hand')
    assert.equal(b.zone, type === 'ice' ? 'discard' : 'hand')
    assert.equal(g.runner.credits, balance + 4 * g.corp.discard.length)
  }
})

test('Burner places the two chosen copies on opposite ends of R&D', () => {
  const { g, e } = board('burner')
  const a = add(g, 'hedge_fund'),
    b = add(g, 'ice_wall'),
    held = add(g, 'project_atlas')
  play(
    g,
    e,
    (o) => o.id === a.id,
    'top',
    (o) => o.id === b.id,
    'bottom',
  )
  assert.equal(g.corp.deck[0], a)
  assert.equal(g.corp.deck.at(-1), b)
  assert.equal(held.zone, 'hand')
})

test('CBI Raid preserves the Corp’s ordering', () => {
  const { g, e } = board('cbi_raid')
  const a = add(g, 'ice_wall'),
    b = add(g, 'project_atlas')
  play(g, e, a)
  assert.deepEqual(g.corp.deck.slice(0, 2), [a, b])
  assert.equal(g.runner.points, 0)
})

test('Chrysopoeian Skimming rewards an agenda reveal instead of showing R&D', () => {
  for (const yes of either) {
    const { g, e } = board('chrysopoeian_skimming')
    const p = add(g, 'project_atlas')
    play(g, e, take(yes, p))
    assert.equal(p.zone, 'hand')
    assert.equal(g.runner.clicks, 5 + Number(yes))
    assert.equal(g.runner.hand.length, Number(yes))
  }
})

for (const id of ['jailbreak', 'take_a_dive', 'demolition_run', 'aircheck'])
  test(id + ' runs either central', () => {
    for (const server of ['hq', 'rd']) {
      const { g, e } = board(id)
      const zone = server === 'hq' ? 'hand' : 'deck'
      const p = add(g, id === 'demolition_run' ? 'hedge_fund' : 'project_atlas', zone)
      if (id === 'jailbreak') add(g, 'project_atlas', zone)
      if (id === 'take_a_dive' && server === 'rd') rez(g, 'pop_up_window', 'rd')
      play(g, e, server, whenOffered(trash, 'pay'))
      assert.equal(g.flags['success:' + server], 1)
      assert.equal(g.runner.points, id === 'demolition_run' ? 0 : id === 'jailbreak' ? 4 : 2)
      if (id === 'demolition_run') assert.equal(p.zone, 'discard')
      if (id === 'jailbreak') assert.equal(g.runner.hand.length, 1)
      if (id === 'take_a_dive') {
        assert.ok(e.marks.removed)
        assert.equal(g.corp.badPub, Number(server === 'rd'))
      }
    }
  })

test('Rip Deal can recover a card instead of accessing HQ', () => {
  for (const yes of either) {
    const { g, e } = board('rip_deal')
    const p = add(g, 'cleaver', 'discard')
    add(g, 'unity', 'discard')
    add(g, 'project_atlas')
    play(g, e, ask(yes), whenOffered(p))
    assert.equal(p.zone, yes ? 'hand' : 'discard')
    assert.equal(g.runner.points, yes ? 0 : 2)
    assert.ok(e.marks.removed)
  }
})

test('Retrieval Run lets the Runner keep the breach or install from the heap for free', () => {
  for (const yes of either) {
    const { g, e, balance } = board('retrieval_run')
    const p = add(g, 'torch', 'discard')
    add(g, 'project_atlas', 'discard')
    play(g, e, take(yes, p))
    assert.equal(g.runner.points, yes ? 0 : 2)
    assert.equal(p.zone, yes ? 'installed' : 'discard')
    assert.equal(g.runner.credits, balance)
  }
})

test('Code Siphon replaces the breach even on a failed search', () => {
  for (const result of ['breach', 'miss', 'install']) {
    const { g, e, balance } = board('code_siphon')
    const p = add(g, 'torch', 'deck')
    add(g, 'project_atlas', 'deck')
    put(g, 'ice_wall', 'rd')
    const breach = result === 'breach',
      install = result === 'install'
    play(g, e, ask(!breach), whenOffered(take(install, p)))
    assert.equal(g.runner.points, breach ? 2 : 0)
    assert.equal(p.zone, install ? 'installed' : 'deck')
    assert.equal(g.runner.tags, Number(!breach))
    assert.equal(g.runner.credits, balance - (install ? p.card.cost! - 3 : 0))
  }
})

test('Because I Can can shuffle a remote into R&D or access normally', () => {
  for (const yes of either) {
    const { g, e } = board('because_i_can')
    const a = put(g, 'project_atlas', 'new'),
      b = put(g, 'project_atlas', 'new')
    play(g, e, a.server!, ask(yes))
    assert.equal(a.zone, yes ? 'deck' : 'scored')
    assert.equal(b.zone, 'installed')
  }
})

test('Singularity trashes an agenda and upgrade without stealing', () => {
  const { g, e } = board('singularity')
  const p = put(g, 'project_atlas', 'new'),
    q = put(g, 'red_herrings', p.server)
  put(g, 'project_atlas', 'new')
  play(g, e, p.server!)
  assert.equal(p.zone, 'discard')
  assert.equal(q.zone, 'discard')
  assert.equal(g.runner.points, 0)
})

test('Pinhole Threading allows a paid trash but never a steal in the other root', () => {
  for (const asset of either) {
    const { g, e, balance } = board('pinhole_threading')
    add(g, 'project_atlas')
    const p = put(g, asset ? 'pad_campaign' : 'project_atlas', 'new')
    put(g, 'pad_campaign', 'new')
    play(g, e, 'hq', p, whenOffered(trash))
    assert.equal(p.zone, asset ? 'discard' : 'installed')
    assert.equal(g.runner.credits, balance - (asset ? 4 : 0))
    assert.equal(g.runner.points, 0)
  }
})

test('Credit Crash lets the Corp protect the first revealed operation for its printed cost', () => {
  for (const yes of either) {
    const { g, e } = board('credit_crash')
    const a = add(g, 'hedge_fund')
    play(g, e, 'hq', ask(yes))
    assert.equal(a.zone, yes ? 'hand' : 'discard')
    assert.equal(g.corp.credits, yes ? 25 : 30)
  }
})

test('Exploratory Romp can pass, or remove zero to three advancements', () => {
  for (const n of [-1, 0, 3]) {
    const { g, e } = board('exploratory_romp')
    const p = put(g, 'project_atlas', 'new')
    p.counters.advancement = 4
    play(g, e, p.server!, take(n >= 0, p), whenOffered(n < 0 ? 3 : n))
    assert.equal(p.counters.advancement, 4 - Math.max(n, 0))
    assert.equal(p.zone, 'installed')
  }
})

test('Queen’s Gambit prevents access even if no counter is placed', () => {
  for (const n of [0, 3]) {
    const { g, e, balance } = board('queens_gambit')
    const p = put(g, 'project_atlas', 'new')
    put(g, 'project_atlas', 'new')
    play(g, e, p, n)
    assert.equal(p.counters.advancement || 0, n)
    assert.equal(g.runner.credits, balance + n * 2)
    run(g, p.server!)
    assert.equal(p.zone, 'installed')
    assert.equal(g.runner.points, 0)
  }
})

test('Quest Completed can steal directly after all three centrals', () => {
  const { g, e } = board('quest_completed')
  const p = put(g, 'project_atlas', 'new')
  put(g, 'pad_campaign', 'new')
  success(g)
  play(g, e, p)
  assert.equal(g.runner.points, 2)
})

for (const id of ['charm_offensive', 'immolation_script'])
  test(id + ' can trash or spare a rezzed copy of ice in Archives', () => {
    for (const yes of either) {
      const { g, e } = board(id)
      const p = rez(g, 'ice_wall')
      add(g, 'ice_wall', 'discard').faceup = true
      play(g, e, take(yes, p))
      assert.equal(p.zone, yes ? 'discard' : 'installed')
    }
  })

test('Reprise can return a card to HQ and steal it on the optional run', () => {
  for (const yes of either) {
    const { g, e } = board('reprise')
    const p = put(g, 'project_atlas', 'new')
    put(g, 'pad_campaign', 'new')
    g.flags.steal = 1
    play(g, e, p, ask(yes), whenOffered('hq'))
    assert.equal(g.runner.clicks, 5)
    assert.equal(g.flags.runs || 0, Number(yes))
    assert.equal(p.zone, yes ? 'scored' : 'hand')
    assert.equal(g.runner.points, yes ? 2 : 0)
  }
})

test('Fear the Masses scales sabotage with copies actually revealed', () => {
  for (const yes of either) {
    const { g, e } = board('fear_the_masses')
    const other = add(g, e.id)
    add(g, 'project_atlas')
    play(g, e, take(yes, other))
    assert.equal(other.zone, 'hand')
    assert.equal(g.corp.discard.length, yes ? 2 : 1)
    assert.equal(g.runner.points, 0)
  }
})

test('Khusyuk searches matching-cost depth or replaces the breach without access', () => {
  for (const yes of either) {
    const { g, e } = board('khusyuk')
    put(g, 'cleaver')
    put(g, 'daily_casts')
    const a = add(g, 'project_atlas', 'deck')
    add(g, 'ice_wall', 'deck')
    play(g, e, yes ? 3 : 'unmatched', whenOffered(a))
    assert.equal(g.runner.points, yes ? 2 : 0)
    assert.equal(g.corp.deck.length, yes ? 9 : 10)
  }
})

test('Eye for an Eye can trash a grip card for one access and leave the other', () => {
  const { g, e } = board('eye_for_an_eye')
  const a = add(g, 'diesel'),
    b = add(g, 'torch')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  play(g, e, trash, b, 'leave')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.discard.length, 1)
  assert.deepEqual(g.runner.hand, [a])
})

test('Watch the World Burn ends actions and removes future accessed copies', () => {
  const { g, e } = board('watch_the_world_burn')
  const a = put(g, 'pad_campaign', 'new'),
    b = put(g, 'pad_campaign', 'new')
  play(g, e, a.server!)
  assert.ok(a.marks.removed)
  assert.equal(g.active, 'corp')
  endTurn(g)
  run(g, b.server!)
  assert.ok(b.marks.removed)
})

test('Information Sifting accesses only the chosen pile with or without shuffling', () => {
  for (const pile of [0, 1])
    for (const shuffle of either) {
      const { g, e } = board('information_sifting')
      const a = add(g, 'project_atlas'),
        b = add(g, 'project_atlas'),
        c = add(g, 'hostile_takeover'),
        d = add(g, 'hostile_takeover')
      play(g, e, a, whenOffered(b, 'decline', shuffle ? 'shuffle:' + pile : pile))
      assert.equal(g.runner.points, pile ? 2 : 4)
      assert.deepEqual(new Set(g.corp.hand), new Set(pile ? [a, b] : [c, d]))
    }
})

for (const id of ['indexing', 'insight'])
  test(id + ' preserves the selected top order or skips rearranging', () => {
    for (const yes of either) {
      const { g, e } = board(id)
      const top = add(g, 'project_atlas', 'deck')
      const order = g.corp.deck.slice(0, id === 'indexing' ? 5 : 4).reverse()
      play(
        g,
        e,
        ask(yes),
        whenOffered(
          ...(id === 'indexing' ? Array(4).fill((a: Action) => a.deckPosition === 5) : order.slice(0, -1)),
        ),
      )
      if (yes) assert.deepEqual(g.corp.deck.slice(0, order.length), order)
      else if (id === 'insight') assert.deepEqual(g.corp.deck.slice(0, order.length), order.reverse())
      assert.equal(top.zone, !yes && id === 'indexing' ? 'scored' : 'deck')
    }
  })

test('White Hat can shuffle two cards or leave all in HQ after the trace', () => {
  for (const yes of either) {
    const { g, e, balance } = board('white_hat')
    const a = add(g, 'project_atlas'),
      b = add(g, 'ice_wall')
    success(g)
    play(g, e, 0, 3, take(yes, a), whenOffered(b, 'decline'))
    assert.equal(g.runner.credits, balance - 3)
    assert.equal(g.corp.hand.length, yes ? 0 : 2)
    assert.equal(g.corp.deck.length, yes ? 10 : 8)
  }
})

test('Glut Cipher adds five chosen cards and trashes five before returning priority', () => {
  const { g, e } = board('glut_cipher')
  const targets = Array.from({ length: 6 }, () => add(g, 'hedge_fund', 'discard'))
  add(g, 'ice_wall')
  play(g, e, ...targets.slice(0, 5))
  assert.equal(targets[5].zone, 'discard')
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.corp.discard.length, 6)
})

test('Deep Data Mining excludes occupied memory from extra accesses', () => {
  const { g, e } = board('deep_data_mining')
  put(g, 'torch')
  put(g, 'cleaver')
  for (let i = 0; i < 6; i++) add(g, 'hostile_takeover', 'deck')
  play(g, e)
  assert.equal(g.runner.points, 3)
})

test('Showing Off accesses only the bottom card in R&D', () => {
  const { g, e } = board('showing_off')
  const a = add(g, 'project_atlas', 'deck')
  g.corp.deck.push(g.corp.deck.shift()!)
  play(g, e)
  assert.equal(a.zone, 'scored')
})

test('Divide and Conquer breaches all three centrals without accessing HQ or R&D roots', () => {
  const { g, e } = board('divide_and_conquer')
  add(g, 'hostile_takeover', 'discard')
  add(g, 'hostile_takeover')
  add(g, 'hostile_takeover', 'deck')
  put(g, 'ash_2x3zb9cy', 'hq')
  put(g, 'ash_2x3zb9cy', 'rd')
  play(g, e)
  assert.equal(g.runner.points, 3)
})

test('Deep Dive grants one free access and optionally spends a click on a different card', () => {
  for (const yes of either) {
    const { g, e } = board('deep_dive')
    const a = add(g, 'project_atlas', 'deck'),
      b = add(g, 'hostile_takeover', 'deck')
    success(g)
    play(g, e, (o) => o.id === a.id, yes ? (o) => o.id === b.id : 'decline')
    assert.equal(g.runner.points, 2 + Number(yes))
    assert.equal(g.runner.clicks, 5 - Number(yes))
    assert.equal(g.corp.deck.length, 9 - Number(yes))
  }
})

test('Chastushka sabotages HQ and then R&D instead of accessing', () => {
  for (const split of either) {
    const { g, e } = board('chastushka')
    const a = add(g, 'project_atlas')
    play(g, e, ...(split ? [a] : ['decline']))
    assert.equal(a.zone, split ? 'discard' : 'hand')
    assert.equal(g.corp.deck.length, split ? 5 : 4)
    assert.equal(g.corp.discard.length, 4)
    assert.equal(g.runner.points, 0)
  }
})

test('By Any Means damages the Runner and trashes in HQ but leaves Archives agendas stealable', () => {
  const { g, e } = board('by_any_means')
  const a = add(g, 'ice_wall'),
    b = add(g, 'project_atlas', 'discard'),
    t = add(g, 'diesel')
  play(g, e)
  run(g, 'hq')
  assert.equal(t.zone, 'discard')
  assert.equal(a.zone, 'discard')
  run(g, 'archives')
  assert.equal(b.zone, 'scored')
})

test('Black Hat adds two HQ accesses only on an unsuccessful trace', () => {
  for (const beat of either) {
    const { g, e, balance } = board('black_hat')
    for (let i = 0; i < 4; i++) add(g, 'hostile_takeover')
    play(g, e, 0, beat ? 4 : 0)
    run(g, 'hq')
    assert.equal(g.runner.points, beat ? 3 : 1)
    assert.equal(g.runner.credits, balance - (beat ? 4 : 0))
  }
})
