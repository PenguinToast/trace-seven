import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, board, exercise, install, live, pass, pick, run, use, yes } from '../rulings/legacyBoardHelpers.ts'
import type { Decision } from '../../engine/api.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'

const refuse = (d: Decision) => {
  const i = d.options.findIndex(o => o.answer === false || o.mode === 'decline' || o.label === 'Decline')
  // Resolve mandatory follow-ups before checking whether the cost or effect occurred.
  return i < 0 ? pass(d) : i
}

for (const id of ['malapert_data_vault', 'tucana']) {
  test(id + ' can skip the search, fail to find or select the ice from R&D', () => {
    for (const choice of ['skip', 'shuffle', 'take']) {
      const g = board(), u = live(g, id), t = add(g, 'palisade', 'deck')
      const marker = g.corp.deck[1], old = marker.uid
      exercise(g.score(agenda(g, 'offworld_office', u.server)), d => {
        if (d.options.some(o => o.answer)) return choice === 'skip' ? refuse(d) : yes(d)
        if (d.options.some(o => o.card === t.uid)) return choice === 'shuffle' ? refuse(d) : pick(d, t)
        return pass(d)
      })
      assert.equal(marker.uid === old, choice === 'skip')
      if (choice !== 'take') {
        assert.equal(g.corp.hand.length, 0)
        assert.ok(g.corp.deck.includes(t))
        assert.ok(!g.project('runner').log.some(line => line.includes('Palisade')))
      } else if (id === 'tucana') {
        assert.equal(t.zone, 'installed')
        assert.ok(t.rezzed)
      } else {
        const v = g.project('runner')
        const shuffle = v.events?.find(e => e.kind === 'shuffle')
        const reveal = v.log.findIndex(line => line.includes('reveals Palisade'))
        assert.ok(shuffle && reveal >= 0 && reveal + 1 > shuffle.at)
        assert.ok(g.corp.hand.includes(t))
      }
    }
  })
}

for (const id of ['angelique_garza_correa', 'mr_hendrik', 'prisec', 'ganked',
  'cyberdex_virus_suite', 'mavirus', 'disposable_hq']) {
  test(id + ' can decline the optional access effect independently of mandatory effects', () => {
    const g = board(), root = live(g, id, 'rd')
    live(g, 'ice_wall', 'rd')
    const card = add(g, 'hedge_fund')
    const virus = install(g, 'datasucker')
    virus.counters.virus = 2
    for (let i = 0; i < 3; ++i) add(g, 'sure_gamble')
    const r = run(g)
    let declined = false
    exercise(g.access(root), d => {
      if (d.side !== 'corp') return pass(d)
      declined = true
      return refuse(d)
    })
    assert.ok(declined)
    assert.equal(root.zone, 'installed')
    assert.ok(g.corp.hand.includes(card))
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.core, 0)
    assert.equal(g.runner.hand.length, id === 'mavirus' ? 2 : 3)
    assert.equal(virus.counters.virus, 2)
    assert.equal(g.corp.credits, 30)
    assert.ok(!r.ended)
  })
}

test('Tempus can take core damage voluntarily with enough clicks to avoid it', () => {
  const g = board()
  add(g, 'diesel')
  exercise(g.access(add(g, 'tempus')), d => d.traceBid ? 0 : pick(d, /core damage/, /Leave/))
  assert.equal(g.runner.core, 1)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.clicks, 4)
})

test('Tori Hanzo can keep the first net damage, using up the replacement opportunity for this run', () => {
  const g = board(), p = live(g, 'tori_hanzo', 'rd')
  for (let i = 0; i < 4; ++i) add(g, 'diesel')
  run(g)
  let replacements = 0
  const decline = (d: Decision) => { replacements++; return refuse(d) }
  exercise(g.damage(2, 'net', p), decline)
  exercise(g.damage(1, 'net', p), decline)
  assert.equal(replacements, 1)
  assert.equal(g.runner.core, 0)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.corp.credits, 30)
})

test('Optional rez discounts do not force the Corp to pay for ice', () => {
  for (const id of ['amazon_industrial_zone', 'surat_city_grid', 'brasilia_government_grid']) {
    const g = board(), p = live(g, id, 'rd')
    const outside = id === 'brasilia_government_grid' ? live(g, 'ice_wall', 'hq') : install(g, 'ice_wall', 'hq')
    const t = add(g, 'enigma')
    let declined = false
    const select = (d: Decision) => { declined = true; return refuse(d) }
    exercise(g.install(t, 'rd'), select)
    const rez = id !== 'amazon_industrial_zone'
    if (rez) {
      run(g).ice = t
      exercise(g.rez(t), select)
    }
    assert.ok(declined, p.id)
    assert.equal(!!t.rezzed, rez)
    assert.equal(!!outside.rezzed, id === 'brasilia_government_grid')
    assert.equal(g.strength(t), 2)
    assert.equal(g.corp.credits, rez ? 27 : 30)
  }
})

test('Declining an install keeps HQ hidden and does not move the upgrade', () => {
  for (const id of ['arella_salvatore', 'mercia_b4ll4rd', 'jinja_city_grid']) {
    const g = board(), p = live(g, id), root = p.server
    g.active = 'corp'
    const t = add(g, 'ice_wall', id === 'jinja_city_grid' ? 'deck' : 'hand')
    let declined = false
    const select = (d: Decision) => { declined = true; return refuse(d) }
    if (id === 'jinja_city_grid') exercise(g.draw('corp', 1), select)
    else if (id === 'arella_salvatore') exercise(g.score(agenda(g, 'vanity_project', root)), select)
    else exercise(g.emit('actionEnd'), select)
    assert.ok(declined, id)
    assert.equal(p.server, root)
    assert.ok(g.corp.hand.includes(t))
    assert.ok(!g.project('runner').log.some(line => line.includes('Ice Wall')))
  }
})

test('Embolus declines a power counter; Reduced Service can buy any partial quantity', () => {
  const g = board(), p = live(g, 'embolus', 'hq')
  g.active = 'corp'
  exercise(g.emit('turnStart'), refuse)
  assert.equal(g.corp.credits, 30)
  assert.equal(p.counters.power || 0, 0)
  for (const n of [0, 1, 2, 3]) {
    const q = install(g, 'reduced_service', 'new')
    const before: number = g.corp.credits
    exercise(g.rez(q, Infinity), () => n)
    assert.equal(g.corp.credits, before - n)
    assert.equal(q.counters.power || 0, n)
  }
})

test('Overseer Matrix may leave a trash unpunished even with money to tag', () => {
  const g = board(), p = live(g, 'overseer_matrix'), t = live(g, 'pad_campaign', p.server)
  exercise(g.trashMany([t], 'runner'), refuse)
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.credits, 30)
})

test('Tyr’s Hand can decline to rez or protect; both bioroid subroutines break normally', () => {
  for (const rezzed of [false, true]) {
    const g = board(), ice = live(g, 'viktor_1_0', 'rd')
    const p = rezzed ? live(g, 'tyrs_hand', 'rd') : install(g, 'tyrs_hand', 'rd')
    const r = run(g)
    r.ice = ice
    r.subs = g.subs(ice).map(s => new EncounterRow(s))
    let declined = false
    exercise(g.breakSubs(ice, 2, true), d => { declined = true; return refuse(d) })
    assert.ok(declined)
    assert.equal(p.zone, 'installed')
    assert.equal(!!p.rezzed, rezzed)
    assert.equal(r.subs.filter(s => s.broken).length, 2)
    assert.equal(g.corp.credits, 30)
  }
})

test('Awakening Center can save its hosted bioroid for a later run', () => {
  const g = board(), p = live(g, 'awakening_center', 'rd'), ice = add(g, 'viktor_1_0')
  const grip = add(g, 'diesel')
  exercise(g.install(ice, 'host/' + p.uid))
  let declined = false
  exercise(g.makeRun('rd'), d => {
    if (d.options.some(o => o.card === ice.uid)) { declined = true; return refuse(d) }
    return pass(d)
  })
  assert.ok(declined)
  assert.equal(ice.host, p)
  assert.ok(!ice.rezzed)
  assert.equal(grip.zone, 'hand')
  assert.equal(g.runner.core, 0)
  assert.ok(g.flags['success:rd'])
})

test('Passing ice without using the grid, replicator or copy from HQ preserves the current position', () => {
  for (const id of ['mumbad_city_grid', 'code_replicator', 'the_twins']) {
    const g = board(), p = live(g, id, 'rd')
    const inner = live(g, 'ice_wall', 'rd'), outer = live(g, 'enigma', 'rd')
    const copy = add(g, outer.id)
    const r = run(g)
    r.ice = outer
    r.position = 2
    r.phase = 'movement'
    let declined = false
    exercise(g.emit('passIce', outer), d => { declined = true; return refuse(d) })
    assert.ok(declined, id)
    assert.deepEqual(g.servers.find(s => s.id === 'rd')!.ice, [inner, outer])
    assert.ok(!r.ended)
    assert.equal(r.position, 2)
    assert.equal(p.zone, 'installed')
    assert.equal(copy.zone, 'hand')
    assert.equal(g.flags.encounters || 0, 0)
  }
})

test('Nanisivik keeps the facedown ice secret on decline, or fires either printed subroutine', () => {
  for (const sub of [-1, 0, 1]) {
    const g = board(), p = live(g, 'nanisivik_grid', 'rd')
    const ice = add(g, 'enigma', 'discard')
    const r = run(g)
    r.phase = 'approach-server'
    r.position = 0
    exercise(g.emit('approachServer'), d => {
      if (d.focus === p) return sub < 0 ? refuse(d) : pick(d, ice)
      return sub === 1 ? 1 : 0
    })
    assert.equal(!!ice.faceup, sub !== -1)
    assert.equal(g.runner.clicks, sub === 0 ? 3 : 4)
    assert.equal(!!r.ended, sub === 1)
    assert.equal(ice.zone, 'discard')
  }
})

test('Zato may keep the ice after choosing a subroutine, and cannot pay with protected Architect', () => {
  for (const id of ['enigma', 'architect']) {
    const g = board(), grid = live(g, 'zato_city_grid'), ice = live(g, id, grid.server)
    const r = run(g)
    r.server = grid.server!
    r.ice = ice
    r.subs = g.subs(ice).map(s => new EncounterRow(s))
    let chosen = false, asked = false
    exercise(g.emit('encounter', ice), d => {
      if (d.options.some(o => o.answer)) { asked = true; return refuse(d) }
      chosen = true
      return 1
    })
    assert.ok(chosen)
    assert.equal(asked, id !== 'architect')
    assert.equal(ice.zone, 'installed')
    assert.ok(!r.ended)
    assert.equal(g.corp.hand.length, 0)
  }
})

test('Corporate Troubleshooter may trash itself for zero or spend a variable amount on one defender', () => {
  for (const n of [0, 1, 4]) {
    const g = board(), p = live(g, 'corporate_troubleshooter', 'rd'), wall = live(g, 'ice_wall', 'rd')
    const other = live(g, 'ice_wall', 'hq')
    g.corp.credits = 4
    use(g, p, d => d.options.some(o => o.card === wall.uid) ? pick(d, wall) : n)
    assert.equal(g.corp.credits, 4 - n)
    assert.equal(g.strength(wall), g.strength(other) + n)
    assert.equal(p.zone, 'discard')
  }
})

test('Voluntarily ending at Cayambe, K.P. Lynn or Giordano saves the toll and denies the breach', () => {
  for (const id of ['cayambe_grid', 'k_p_lynn', 'giordano_memorial_field']) {
    const g = board(), p = live(g, id, 'rd')
    if (id === 'giordano_memorial_field') g.addToScore(add(g, 'hostile_takeover'), 'runner')
    install(g, 'ice_wall', 'rd').counters.advancement = 1
    const prize = add(g, 'vanity_project', 'deck')
    exercise(g.makeRun('rd'), d => {
      if (d.focus === p) return id === 'k_p_lynn' ? pick(d, /End the run/) : refuse(d)
      return pass(d)
    })
    assert.equal(prize.zone, 'deck')
    assert.equal(g.runner.credits, 30)
    assert.equal(g.runner.tags, 0)
    assert.equal(!!g.flags['success:rd'], id === 'giordano_memorial_field')
  }
})

test('Mânegarm charges exactly the chosen cost or leaves both resources untouched on ending the run', () => {
  for (const cost of ['clicks', 'credits', 'end']) {
    const g = board(), p = live(g, 'manegarm_skunkworks', 'rd')
    const prize = add(g, 'hostile_takeover', 'deck')
    exercise(g.makeRun('rd'), d => d.focus === p && d.phase === 'choice'
      ? pick(d, cost === 'clicks' ? /click/i : cost === 'credits' ? /5/ : /End the run/) : pass(d))
    assert.equal(g.runner.clicks, cost === 'clicks' ? 2 : 4)
    assert.equal(g.runner.credits, cost === 'credits' ? 25 : 30)
    assert.equal(g.runner.scored.includes(prize), cost !== 'end')
  }
})

test('Nihongai can decline either looking or swapping and leave the top five unchanged', () => {
  for (const inspect of [false, true]) {
    const g = board(), hq = add(g, 'palisade')
    const top = g.corp.deck.slice(0, 5)
    live(g, 'nihongai_grid', 'rd')
    run(g).successful = true
    exercise(g.emit('success'), inspect ? yes : refuse)
    assert.deepEqual(g.corp.hand, [hq])
    assert.deepEqual(g.corp.deck.slice(0, 5), top)
    assert.deepEqual(g.project('corp').events?.find(e => e.kind === 'look')?.ids,
      inspect ? top.map(p => p.id) : undefined)
    assert.ok(!g.project('runner').events?.some(e => e.kind === 'look'))
    assert.ok(!g.project('runner').log.some(line => line.includes('Palisade')))
  }
})

test('Mobile sysops can stay in place; moving Isaac need not advance the new ice', () => {
  for (const id of ['adrian_seis', 'the_holo_man', 'isaac_liberdade', 'vovo_ozetti']) {
    const g = board(), p = live(g, id, 'rd'), t = live(g, 'ice_wall', 'archives')
    g.active = 'corp'
    const event = id === 'the_holo_man' ? 'turnStart' : 'turnEnd'
    exercise(g.emit(event), refuse)
    assert.equal(p.server, 'rd')
    g.serial++
    exercise(g.emit(event), d => d.options.some(o => o.card === t.uid) ? refuse(d) : pick(d, /Archives/))
    assert.equal(p.server, 'archives')
    assert.equal(t.counters.advancement || 0, 0)
    assert.equal(g.strength(t), 1)
  }
})

test('Midori may skip the swap; accepting it lets the Runner jack out at the outermost ice', () => {
  for (const choice of ['skip', 'continue', 'jack out']) {
    const swap = choice !== 'skip'
    const g = board(), p = live(g, 'midori', 'rd')
    const t = install(g, 'ice_wall', 'rd'), q = add(g, 'enigma')
    const r = run(g)
    r.ice = t
    r.phase = 'approach-ice'
    exercise(g.emit('approachIce', t), d => {
      if (d.side === 'runner') return choice === 'jack out' ? yes(d) : refuse(d)
      assert.equal(d.focus, p)
      return swap ? pick(d, q) : refuse(d)
    })
    assert.equal(!!r.ended, choice === 'jack out')
    assert.equal(q.zone, swap ? 'installed' : 'hand')
    assert.ok(!q.rezzed)
    assert.equal(t.zone, swap ? 'hand' : 'installed')
    assert.equal(g.corp.credits, 30)
  }
})

test('Daruma can stay in place, or trade HQ for the root and let the Runner continue', () => {
  for (const swap of [false, true]) {
    const g = board(), p = live(g, 'daruma')
    const old = install(g, 'pad_campaign', p.server)
    const t = add(g, 'hostile_takeover')
    exercise(g.makeRun(p.server!), d => {
      if (d.focus === p && d.options.some(o => o.answer)) return d.side === 'corp' && swap ? yes(d) : refuse(d)
      if (d.side === 'corp' && d.phase === 'choice') return pick(d, old, t)
      return pass(d)
    })
    assert.equal(p.zone, swap ? 'discard' : 'installed')
    assert.equal(old.zone, swap ? 'hand' : 'installed')
    assert.equal(g.runner.scored.includes(t), swap)
  }
})

test('Letheia can keep the upgrade after different bids; moving back outside allows an immediate jack out', () => {
  for (const redirect of [false, true]) {
    const g = board(), p = live(g, 'letheia_nisei', 'rd')
    install(g, 'ice_wall', 'rd')
    const target = add(g, 'hostile_takeover', 'deck')
    exercise(g.makeRun('rd'), d => {
      if (d.psiBid) return d.side === 'runner' ? 0 : 2
      if (d.focus === p && d.side === 'corp') return redirect ? yes(d) : refuse(d)
      if (d.prompt?.includes('Jack out?')) return yes(d)
      return pass(d)
    })
    assert.equal(g.corp.credits, 28)
    assert.equal(p.zone, redirect ? 'discard' : 'installed')
    assert.equal(g.runner.scored.includes(target), !redirect)
  }
})

test('Batty spends his trash cost and both bids without firing a subroutine when bids match', () => {
  const g = board(), p = live(g, 'marcus_batty', 'rd')
  live(g, 'ice_wall', 'rd')
  const r = run(g)
  use(g, p, d => pick(d, /^2/))
  assert.equal(p.zone, 'discard')
  assert.ok(!r.ended)
  assert.equal(g.corp.credits, 28)
  assert.equal(g.runner.credits, 28)
})

test('Drone Screen cannot injure an untagged Runner or break a tie on its trace', () => {
  const g = board(), card = add(g, 'diesel')
  live(g, 'drone_screen', 'rd')
  run(g)
  exercise(g.emit('runStart'), () => assert.fail('untagged'))
  assert.equal(card.zone, 'hand')
  g.runner.tags = 1
  exercise(g.emit('runStart'), d => pick(d, d.side === 'corp' ? /^0/ : /^3/))
  assert.equal(card.zone, 'hand')
  assert.equal(g.runner.credits, 27)
})

test('After paying for Georgia Emelyov, the Corp must move her to a different server', () => {
  const g = board(), p = live(g, 'georgia_emelyov', 'hq')
  use(g, p, d => {
    assert.deepEqual(d.options.map(o => o.label).sort(), ['Archives', 'R&D'])
    return pick(d, 'Archives')
  })
  assert.equal(p.server, 'archives')
  assert.equal(g.corp.credits, 28)
  const card = add(g, 'diesel')
  const r = run(g)
  r.server = 'hq'
  exercise(g.emit('runEnd'))
  assert.equal(card.zone, 'hand')
  r.server = 'archives'
  exercise(g.emit('runEnd'))
  assert.equal(card.zone, 'discard')
})

test('Anoetic Void requires two credits and two HQ cards to end the run', () => {
  for (const accept of [false, true]) {
    const g = board(), a = add(g, 'hedge_fund'), b = add(g, 'ice_wall')
    const prize = add(g, 'hostile_takeover')
    live(g, 'anoetic_void', 'rd')
    const r = run(g)
    r.position = 0
    r.phase = 'approach-server'
    exercise(g.emit('approachServer'), d => accept ? pick(d, a, b, 'Yes') : refuse(d))
    assert.equal(!!r.ended, accept)
    assert.equal(g.corp.credits, accept ? 28 : 30)
    assert.equal(a.zone, accept ? 'discard' : 'hand')
    assert.equal(b.zone, a.zone)
    assert.ok(g.corp.hand.includes(prize))
  }
})

test('Cayambe and Mânegarm resolve at approach without an early answer', () => {
  for (const choice of ['end', 'clicks', 'pay']) {
    const g = board()
    live(g, choice === 'end' ? 'cayambe_grid' : 'manegarm_skunkworks', 'rd')
    install(g, 'ice_wall', 'rd').counters.advancement = 1
    const r = run(g)
    r.phase = 'approach-server'
    r.position = 0
    exercise(g.emit('approachServer'), d => choice === 'end' ? refuse(d) : pick(d, choice === 'pay' ? /5/ : /click/i))
    assert.equal(!!r.ended, choice === 'end')
    assert.equal(g.runner.credits, choice === 'pay' ? 25 : 30)
    assert.equal(g.runner.clicks, choice === 'clicks' ? 2 : 4)
  }
})

test('Declining Mitra Aman retains the upgrade and both defenders without a payout', () => {
  const g = board(), p = live(g, 'mitra_aman', 'rd')
  const ice = install(g, 'ice_wall', 'rd'), other = live(g, 'palisade', 'hq')
  run(g).ice = ice
  exercise(g.emit('approachIce', ice), refuse)
  assert.equal(g.corp.credits, 30)
  assert.equal(p.zone, 'installed')
  assert.deepEqual([ice.server, other.server], ['rd', 'hq'])
})

test('Hendrik costs the Corp two credits even when the Runner loses all clicks to prevent damage', () => {
  for (const prevent of [true, false]) {
    const g = board(), p = install(g, 'mr_hendrik', 'hq'), t = add(g, 'diesel')
    exercise(g.access(p), d => d.side === 'corp' ? yes(d) : d.phase === 'access' ? pass(d)
      : prevent ? yes(d) : refuse(d))
    assert.equal(g.corp.credits, 28)
    assert.equal(g.runner.clicks, prevent ? 0 : 4)
    assert.equal(g.runner.core, prevent ? 0 : 1)
    assert.equal(t.zone, prevent ? 'hand' : 'discard')
  }
})

test('Zato can trash Enigma to fire its second subroutine instead of costing a click', () => {
  const g = board(), grid = live(g, 'zato_city_grid'), ice = live(g, 'enigma', grid.server)
  const r = run(g)
  r.server = grid.server!
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  exercise(g.emit('encounter', ice), d => d.options.some(o => o.answer) ? yes(d) : 1)
  assert.equal(ice.zone, 'discard')
  assert.ok(r.ended)
  assert.equal(g.runner.clicks, 4)
})
