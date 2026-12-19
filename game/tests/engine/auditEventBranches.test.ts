import test from 'node:test'
import assert from 'node:assert/strict'
import { runner } from './auditEventFixture.ts'
import { add, exercise, install, live, pass, pick } from '../rulings/corpRulingsHelpers.ts'
import type { Decision } from '../../engine/api.ts'

function decline(d: Decision) {
  const i = d.options.findIndex(
    o => o.answer === false || o.mode === 'decline' || o.mode === 'breach' || o.label === 'Decline',
  )
  return i >= 0 ? i : pass(d)
}

for (const [id, site] of [
  ['account_siphon', 'hq'],
  ['diversion_of_funds', 'hq'],
  ['wanton_destruction', 'hq'],
  ['vamp', 'hq'],
  ['rip_deal', 'hq'],
  ['retrieval_run', 'archives'],
  ['indexing', 'rd'],
  ['code_siphon', 'rd'],
  ['because_i_can', 'new'],
])
  test(id + ' lets the Runner breach and steal instead of using the alternative effect', () => {
    const g = runner(),
      p = add(g, id),
      heap = add(g, 'corroder', 'discard')
    const a =
      site === 'new'
        ? install(g, 'project_atlas', 'new')
        : add(g, 'project_atlas', site === 'rd' ? 'deck' : site === 'archives' ? 'discard' : 'hand')
    let asked = false
    exercise(g.play(p), d => {
      if (d.focus === p && g.run?.successful) {
        asked = true
        return decline(d)
      }
      return pass(d)
    })
    assert.ok(asked, id)
    assert.equal(a.zone, 'scored')
    assert.equal(g.runner.points, 2)
    assert.equal(heap.zone, 'discard')
    assert.equal(g.corp.credits, 30)
    assert.equal(g.runner.tags, 0)
    if (id === 'rip_deal') assert.ok(p.marks.removed)
  })

for (const id of ['account_siphon', 'diversion_of_funds', 'wanton_destruction', 'vamp'])
  test(id + ' taking zero still replaces the breach', () => {
    const g = runner(),
      p = add(g, id),
      a = add(g, 'project_atlas')
    exercise(g.play(p), d => {
      if (g.run?.successful && d.focus === p)
        return d.options.findIndex(o => String(o.mode) === '0' || /^0(?:\D|$)/.test(o.label))
      return pass(d)
    })
    assert.equal(g.corp.credits, 30)
    assert.equal(g.runner.credits, 30 - p.card.cost!)
    assert.equal(g.runner.tags, id === 'account_siphon' ? 2 : 0)
    assert.equal(g.runner.clicks, id === 'diversion_of_funds' ? 3 : 4)
    assert.equal(a.zone, 'hand')
    assert.equal(g.runner.points, 0)
  })

test('Blueberry Diesel keeps both top cards or buries the chosen one before drawing', () => {
  for (const bury of [false, true]) {
    const g = runner(),
      [a, b, c] = g.runner.deck
    exercise(g.play(add(g, 'blueberry_diesel')), d => (bury ? pick(d, b) : decline(d)))
    assert.deepEqual(g.runner.hand, bury ? [a, c] : [a, b])
    if (bury) assert.equal(g.runner.deck.at(-1), b)
  }
})

test('Chrysopoeian Skimming reveals the HQ agenda or privately inspects R&D', () => {
  for (const reveal of [false, true]) {
    const g = runner(),
      a = add(g, 'project_atlas')
    exercise(g.play(add(g, 'chrysopoeian_skimming')), d => (reveal ? pick(d, a) : decline(d)))
    assert.equal(a.zone, 'hand')
    assert.equal(g.runner.clicks, 4 + Number(reveal))
    assert.equal(g.runner.hand.length, Number(reveal))
    const events = g.project('runner').events!
    if (reveal) assert.deepEqual(events.find(e => e.kind === 'reveal')?.ids, [a.id])
    else {
      assert.ok(!events.some(e => e.kind === 'reveal'))
      assert.equal(events.find(e => e.kind === 'look')?.ids?.length, 3)
    }
  }
})

for (const id of ['data_breach', 'mobius', 'trick_shot', 'aircheck', 'carpe_diem', 'direct_access'])
  test(id + ' can finish after the guaranteed effect', () => {
    const g = runner(),
      remote = install(g, 'project_atlas', 'new'),
      p = add(g, id)
    const agenda = add(g, 'project_atlas', id === 'aircheck' || id === 'direct_access' ? 'hand' : 'deck')
    let declined = false
    exercise(g.play(p), d => {
      if (d.focus === p && d.options.some(o => o.answer === false)) {
        declined = true
        return decline(d)
      }
      return pass(d)
    })
    assert.ok(declined)
    assert.equal(g.flags.success || 0, id === 'carpe_diem' ? 0 : 1)
    assert.equal(agenda.zone, id === 'carpe_diem' ? 'deck' : 'scored')
    assert.equal(remote.zone, 'installed')
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, 30 - p.card.cost! + (id === 'carpe_diem' ? 4 : 0))
  })

test('Always Have a Backup Plan can finish after an unsuccessful first run; S-Dobrado may save its click', () => {
  for (const id of ['always_have_a_backup_plan', 's_dobrado']) {
    const g = runner(),
      a = add(g, 'hostile_takeover'),
      p = add(g, id)
    if (id === 's_dobrado') {
      for (let i = 0; i < 2; i++) {
        add(g, 'project_atlas', 'deck')
        exercise(g.makeRun('rd'), pass)
      }
      live(g, 'ice_wall', 'hq')
    }
    live(g, 'ice_wall', 'hq')
    let asked = false
    exercise(g.play(p), d => {
      if (d.focus === p && d.options.some(o => o.answer === false)) {
        asked = true
        return decline(d)
      }
      return pass(d)
    })
    assert.ok(asked, id)
    assert.ok(!g.flags['success:hq'])
    assert.equal(g.runner.clicks, 4)
    assert.equal(a.zone, 'hand')
  }
})

test('Reprise can run the server it just opened', () => {
  const g = runner(),
    p = add(g, 'reprise')
  add(g, 'project_atlas', 'deck')
  exercise(g.makeRun('rd'), pass)
  const wall = live(g, 'ice_wall', 'rd'),
    agenda = add(g, 'project_atlas', 'deck')
  exercise(g.play(p), d => (d.focus === p ? pick(d, wall, /Yes/, /^R&D$/) : pass(d)))
  assert.equal(wall.zone, 'hand')
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.runner.points, 4)
})

test('Reboot replaces access even when the Runner installs nothing', () => {
  const g = runner(),
    p = add(g, 'reboot'),
    a = add(g, 'project_atlas', 'discard'),
    card = add(g, 'sure_gamble', 'discard')
  exercise(g.play(p), decline)
  assert.ok(p.marks.removed)
  assert.equal(card.zone, 'discard')
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.points, 0)
})

test('Networking can leave itself in the heap and keep the buyback credit', () => {
  const g = runner(),
    p = add(g, 'networking')
  g.runner.tags = 2
  exercise(g.play(p), decline)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

for (const id of ['steelskin_scarring', 'strike_fund'])
  test(id + ' can decline its trash reward in both eligible zones', () => {
    for (const zone of ['hand', 'deck'] as const) {
      const g = runner(),
        p = add(g, id, zone)
      let offered = false
      exercise(g.trashMany([p], 'corp'), d => {
        if (d.focus === p) offered = true
        return decline(d)
      })
      assert.ok(offered)
      assert.equal(p.zone, 'discard')
      assert.equal(g.runner.credits, 30)
      assert.equal(g.runner.hand.length, 0)
    }
  })

test('The Corp can accept bad publicity on Mining Accident despite having 5 credits', () => {
  const g = runner(),
    p = add(g, 'mining_accident')
  exercise(g.makeRun('archives'), pass)
  exercise(g.play(p), decline)
  assert.equal(g.corp.credits, 30)
  assert.equal(g.corp.badPub, 1)
  assert.ok(p.marks.removed)
})

test('Syn Attack lets the Corp draw even with two cards to discard', () => {
  const g = runner(),
    p = add(g, 'syn_attack')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  exercise(g.play(p), d => pick(d, /Draw/))
  assert.equal(g.corp.hand.length, 6)
  assert.equal(g.corp.discard.length, 0)
})

for (const id of ['lie_low', 'lawyer_up'])
  test(id + ' can remove zero, one or two tags without losing the other effects', () => {
    for (const n of [0, 1, 2]) {
      const g = runner(),
        p = add(g, id)
      g.runner.tags = 3
      exercise(g.play(p), d => (d.options.some(o => o.mode === 'remove-tags') ? 1 : n))
      assert.equal(g.runner.tags, 3 - n)
      assert.equal(g.runner.hand.length, id === 'lie_low' ? 0 : 3)
    }
  })

for (const id of ['mutual_favor', 'hostage'])
  test(id + ' can keep the searched card instead of installing it', () => {
    const g = runner(),
      p = add(g, id),
      t = add(g, id === 'hostage' ? 'kati_jones' : 'corroder', 'deck')
    exercise(g.makeRun('archives'), pass)
    exercise(g.play(p), d =>
      t.zone === 'deck' && d.options.some(o => o.card === t.uid) ? pick(d, t) : decline(d),
    )
    assert.equal(t.zone, 'hand')
    assert.equal(g.runner.credits, 30 - p.card.cost!)
  })

test('Rigging Up may decline the charge after installing the card at a discount', () => {
  const g = runner(),
    p = add(g, 'rigging_up'),
    t = add(g, 'hyperbaric')
  exercise(g.play(p), d => (d.options.some(o => o.card === t.uid) ? pick(d, t) : decline(d)))
  assert.equal(t.zone, 'installed')
  assert.equal(t.counters.power, 1)
  assert.equal(g.runner.credits, 30 - p.card.cost! - Math.max(0, t.card.cost! - 3))
})

test('Scrounge can leave the second program in the heap', () => {
  const g = runner(),
    t = add(g, 'corroder', 'discard'),
    skip = add(g, 'mimic', 'discard')
  exercise(g.play(add(g, 'scrounge')), d => (t.zone === 'discard' ? pick(d, t) : decline(d)))
  assert.equal(t.zone, 'installed')
  assert.equal(skip.zone, 'discard')
})

for (const id of ['modded', 'credit_kiting'])
  test(id + ' requires a legal installation if one exists in the grip', () => {
    for (const able of [false, true]) {
      const g = runner(),
        p = add(g, id),
        q = add(g, able ? 'corroder' : 'sure_gamble')
      exercise(g.makeRun('archives'), pass)
      exercise(g.play(p), d => {
        assert.ok(!d.options.some(o => o.mode === 'decline'))
        return pick(d, q)
      })
      assert.equal(g.runner.tags, Number(id === 'credit_kiting'))
      assert.equal(q.zone, able ? 'installed' : 'hand')
      assert.equal(g.runner.credits, 30 - p.card.cost!)
    }
  })

for (const id of ['special_order', 'beta_build', 'test_run', 'code_siphon', 'into_the_depths', 'trade_in'])
  test(id + ' may fail to find a card with the specified attributes without undoing its other effects', () => {
    const g = runner(),
      p = add(g, id),
      t = add(g, id === 'trade_in' ? 'grimoire' : 'corroder', 'deck')
    const hw = id === 'trade_in' ? install(g, 'grimoire') : undefined
    const agenda = add(g, 'project_atlas', id === 'code_siphon' ? 'deck' : 'hand')
    if (id === 'into_the_depths') install(g, 'ice_wall', 'hq')
    let declined = false
    exercise(g.play(p), d => {
      if (d.options.some(o => o.card === t.uid)) {
        declined = true
        return decline(d)
      }
      if (d.focus === p && d.options.some(o => o.answer === true))
        return d.options.findIndex(o => o.answer === true)
      if (d.options.some(o => o.label.startsWith('Install a program from the stack')))
        return pick(d, /^Install a program from the stack/)
      return pass(d)
    })
    assert.ok(declined)
    assert.equal(g.rig.length, 0)
    assert.equal(t.zone, 'deck')
    assert.equal(g.runner.tags, Number(id === 'code_siphon'))
    assert.equal(g.runner.hand.length, 0)
    if (hw) assert.equal(hw.zone, 'discard')
    assert.equal(g.runner.credits, 30 - p.card.cost! + (hw ? Math.floor(hw.card.cost! / 2) : 0))
    if (['beta_build', 'into_the_depths'].includes(id)) assert.equal(agenda.zone, 'scored')
    if (id === 'code_siphon') assert.equal(agenda.zone, 'deck')
  })

for (const id of ['the_price', 'frantic_coding', 'eureka', 'spark_of_inspiration'])
  test(id + ' resolves disposal after the Runner declines the discounted install', () => {
    const g = runner(),
      p = add(g, id)
    g.runner.deck = []
    for (let i = 0; i < 10; i++) add(g, 'sure_gamble', 'deck')
    const t = add(g, 'corroder', 'deck')
    exercise(g.play(p), decline)
    assert.equal(
      g.runner.deck.length,
      id === 'the_price' ? 7 : id === 'frantic_coding' ? 1 : id === 'eureka' ? 10 : 11,
    )
    assert.equal(t.zone, id === 'spark_of_inspiration' ? 'deck' : 'discard')
    assert.equal(g.runner.credits, 30 - p.card.cost!)
  })

for (const id of [
  'illumination',
  'mass_install',
  'freelance_coding_contract',
  'fear_the_masses',
  'emergent_creativity',
])
  test(id + ' may select zero grip cards', () => {
    const g = runner(),
      p = add(g, id),
      t = add(g, id === 'fear_the_masses' ? id : 'corroder')
    const program = add(g, 'mimic', 'deck')
    const agenda = add(g, 'project_atlas', id === 'fear_the_masses' ? 'hand' : 'deck')
    exercise(g.play(p), d => (d.options.some(o => o.card === program.uid) ? pick(d, program) : decline(d)))
    assert.equal(t.zone, 'hand')
    const searched = id === 'emergent_creativity'
    assert.equal(program.zone, searched ? 'installed' : 'deck')
    assert.equal(g.runner.credits, 30 - p.card.cost! - (searched ? program.card.cost! : 0))
    if (id === 'fear_the_masses') {
      assert.equal(g.corp.deck.length, 9)
      assert.equal(agenda.zone, 'hand')
    }
    if (id === 'illumination') assert.equal(agenda.zone, 'scored')
  })

test('Déjà Vu can take just one virus even when another one is available', () => {
  const g = runner(),
    a = add(g, 'datasucker', 'discard'),
    b = add(g, 'imp', 'discard')
  exercise(g.play(add(g, 'deja_vu')), d => (d.options.some(o => o.card === a.uid) ? pick(d, a) : decline(d)))
  assert.equal(a.zone, 'hand')
  assert.equal(b.zone, 'discard')
})

test('A Runner can make a zero-card reveal without finding a resource on Meeting of Minds', () => {
  const g = runner(),
    t = add(g, 'kati_jones'),
    u = add(g, 'kati_jones', 'deck'),
    p = add(g, 'meeting_of_minds')
  exercise(g.play(p), decline)
  assert.equal(t.zone, 'hand')
  assert.equal(u.zone, 'deck')
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

for (const id of ['kompromat', 'window_of_opportunity', 'prey', 'recon', 'dianas_hunt'])
  test(id + ' can leave the optional ice or installation effect unused', () => {
    const g = runner(),
      p = add(g, id),
      ice = live(g, 'pop_up_window', 'hq'),
      agenda = add(g, 'project_atlas')
    const t = add(g, 'corroder')
    let declined = false
    exercise(g.play(p), d => {
      if (d.phase === 'choice' && d.options.some(o => o.answer === false || o.mode === 'decline')) {
        declined = true
        return decline(d)
      }
      if (d.phase === 'choice' && d.options.some(o => o.label === 'Decline')) {
        declined = true
        return decline(d)
      }
      return pass(d)
    })
    assert.ok(declined)
    assert.equal(ice.zone, 'installed')
    assert.equal(ice.rezzed, id !== 'window_of_opportunity')
    assert.equal(t.zone, 'hand')
    assert.equal(agenda.zone, 'scored')
    assert.equal(g.corp.badPub, Number(id === 'kompromat'))
    if (id === 'kompromat') assert.ok(p.marks.removed)
  })

test('Forged Activation Orders lets the Corp trash ice instead of paying an affordable rez cost', () => {
  const g = runner(),
    t = install(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'forged_activation_orders')), decline)
  assert.equal(t.zone, 'discard')
  assert.equal(g.corp.credits, 30)
})

for (const id of ['immolation_script', 'charm_offensive'])
  test(id + ' can leave the rezzed copy in play', () => {
    const g = runner(),
      t = live(g, 'ice_wall', 'hq')
    add(g, 'ice_wall', 'discard')
    const agenda = add(g, 'project_atlas', 'discard')
    exercise(g.play(add(g, id)), decline)
    assert.equal(agenda.zone, 'scored')
    assert.equal(t.zone, 'installed')
    assert.ok(t.rezzed)
  })

test('Rigged Results only bypasses ice when the Corp guesses wrong, and pays the bid either way', () => {
  for (const [bid, guess] of [
    [0, 0],
    [1, 1],
    [2, 0],
  ]) {
    const g = runner(),
      p = add(g, 'rigged_results'),
      a = add(g, 'project_atlas')
    live(g, 'ice_wall', 'hq')
    exercise(g.play(p), d =>
      d.focus === p && d.options[0].label.includes('₡') ? (d.side === 'runner' ? bid : guess) : pass(d),
    )
    assert.equal(a.zone, bid === guess ? 'hand' : 'scored')
    assert.equal(g.runner.credits, 30 - p.card.cost! - bid)
  }
})

test('Push Your Luck may bet the entire remaining pool or zero', () => {
  for (const wager of [0, 4]) {
    const g = runner(),
      p = add(g, 'push_your_luck')
    g.runner.credits = 4 + p.card.cost!
    exercise(g.play(p), d => (d.side === 'runner' ? wager : pick(d, 'Odd')))
    assert.equal(g.runner.credits, 4 + wager)
  }
})

test('Deep Dive can finish with a click and a second stealable agenda still available', () => {
  const g = runner()
  for (const site of ['rd', 'hq', 'archives']) exercise(g.makeRun(site), pass)
  const a = add(g, 'project_atlas', 'deck'),
    b = add(g, 'project_atlas', 'deck')
  exercise(g.play(add(g, 'deep_dive')), d =>
    d.phase === 'choice' && d.options.some(o => o.card === a.uid) ? pick(d, a) : decline(d),
  )
  assert.equal(g.runner.points, 2)
  assert.equal(a.zone, 'scored')
  assert.equal(b.zone, 'deck')
  assert.equal(g.runner.clicks, 4)
})

test('Khusyuk can name a cost with no matches and still replaces the breach', () => {
  const g = runner(),
    a = add(g, 'project_atlas', 'deck')
  install(g, 'corroder')
  exercise(g.play(add(g, 'khusyuk')), d =>
    d.options.some(o => o.mode === 'unmatched') ? d.options.findIndex(o => o.mode === 'unmatched') : pass(d),
  )
  assert.equal(g.flags.success, 1)
  assert.equal(a.zone, 'deck')
  assert.equal(g.runner.points, 0)
})

test('Selecting no cards for White Hat leaves all of HQ revealed and none shuffled away', () => {
  const g = runner(),
    a = add(g, 'project_atlas'),
    b = add(g, 'pad_campaign')
  exercise(g.makeRun('archives'), pass)
  exercise(g.play(add(g, 'white_hat')), d => (d.traceBid && d.side === 'runner' ? 3 : decline(d)))
  assert.deepEqual(g.corp.hand, [b, a])
  assert.ok(g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.length === 2))
})

test('Exposing or derezzing up to a limit permits leaving every target unchanged', () => {
  const g = runner(),
    a = install(g, 'project_atlas', 'new')
  for (const site of ['rd', 'hq', 'archives']) exercise(g.makeRun(site), pass)
  const wall = live(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'satellite_uplink')), decline)
  exercise(g.play(add(g, 'exploit')), decline)
  assert.ok(!g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(a.id)))
  assert.ok(wall.rezzed)
})

test('Escher can cancel a swap and leave all ice untouched instead of accessing HQ', () => {
  const g = runner(),
    a = add(g, 'project_atlas'),
    t = install(g, 'ice_wall', 'rd'),
    u = live(g, 'ice_wall', 'archives')
  let first = true
  exercise(g.play(add(g, 'escher')), d => {
    if (first && d.options.some(o => o.card === t.uid)) {
      first = false
      return pick(d, t)
    }
    return decline(d)
  })
  assert.equal(t.server, 'rd')
  assert.equal(u.server, 'archives')
  assert.ok(!t.rezzed && u.rezzed)
  assert.equal(a.zone, 'hand')
})

test('Exploratory Romp still replaces the breach when the Runner removes only some or no counters', () => {
  for (const amount of [undefined, 0, 2]) {
    const g = runner(),
      wall = install(g, 'ice_wall', 'hq'),
      a = add(g, 'project_atlas')
    wall.counters.advancement = 5
    exercise(g.play(add(g, 'exploratory_romp')), d => {
      if (d.options[0].label === 'Remove 0') return amount ?? 1
      if (d.phase !== 'choice' || amount === undefined) return decline(d)
      if (d.options.some(o => o.card === wall.uid)) return pick(d, wall)

      return pass(d)
    })
    assert.equal(wall.counters.advancement, 5 - (amount ?? 0))
    assert.equal(a.zone, 'hand')
    assert.equal(g.flags.success, 1)
  }
})

test('Queen’s Gambit forbids accessing its target even with fewer than three advancements', () => {
  for (const amount of [0, 1]) {
    const g = runner(),
      t = install(g, 'project_atlas', 'new'),
      p = add(g, 'queens_gambit')
    exercise(g.play(p), d => (d.options.some(o => o.card === t.uid) ? pick(d, t) : amount))
    assert.equal(t.counters.advancement || 0, amount)
    assert.equal(g.runner.credits, 30 - p.card.cost! + 2 * amount)
    exercise(g.makeRun(t.server!), pass)
    assert.equal(t.zone, 'installed')
  }
})

test('On the Lam can preserve itself for the next effect and then prevent just one tag', () => {
  const g = runner(),
    host = install(g, 'daily_casts'),
    p = add(g, 'on_the_lam')
  exercise(g.play(p), d => pick(d, host))
  exercise(g.tag(1), decline)
  assert.equal(g.runner.tags, 1)
  assert.equal(p.zone, 'hosted')
  exercise(g.tag(3), d => pick(d, 'Prevent 1'))
  assert.equal(g.runner.tags, 3)
  assert.equal(p.zone, 'discard')
})

test('Privileged Access at threat 3 allows either or both of its installs to be declined', () => {
  for (const resource of [true, false])
    for (const program of [true, false]) {
      const g = runner(),
        p = add(g, 'privileged_access')
      add(g, 'global_food_initiative', 'deck')
      add(g, 'project_atlas', 'deck')
      exercise(g.makeRun('rd'), pass)
      exercise(g.makeRun('rd'), pass)
      const r = add(g, 'daily_casts', 'discard'),
        t = add(g, 'corroder', 'discard'),
        a = add(g, 'project_atlas', 'discard')
      exercise(g.play(p), d => {
        if (resource && d.options.some(o => o.card === r.uid)) return pick(d, r)
        if (program && d.options.some(o => o.card === t.uid)) return pick(d, t)
        return decline(d)
      })
      assert.equal(g.runner.tags, 1)
      assert.equal(a.zone, 'discard')
      assert.equal(t.zone, program ? 'installed' : 'discard')
      assert.equal(r.zone, resource ? 'installed' : 'discard')
      assert.equal(g.runner.credits, 30 - p.card.cost! - (program ? 2 : 0) - (resource ? 1 : 0))
    }
})

test('Information Sifting accesses exactly the chosen pile whether ordered or shuffled', () => {
  for (const option of [0, 1, 2, 3]) {
    const g = runner(),
      a = add(g, 'project_atlas'),
      b = add(g, 'hostile_takeover'),
      c = add(g, 'project_atlas'),
      e = add(g, 'hostile_takeover')
    exercise(g.play(add(g, 'information_sifting')), d => {
      if (d.side === 'corp' && d.phase === 'choice') return pick(d, a, b, /Decline/)
      if (d.prompt === 'Choose a pile') return option
      return pass(d)
    })
    const selected = option % 2 ? [e, c] : [a, b],
      left = option % 2 ? [a, b] : [c, e]
    assert.ok(selected.every(t => t.zone === 'scored'))
    assert.ok(left.every(t => t.zone === 'hand'))
    assert.equal(g.runner.points, 3)
    if (option < 2) assert.deepEqual(g.runner.scored, selected)
  }
})

test('Falsified Credentials rewards a matching agenda or upgrade but not a wrong guess', () => {
  for (const type of ['Agenda', 'Ice', 'Operation', 'Upgrade']) {
    const g = runner(),
      p = add(g, 'falsified_credentials'),
      t = install(g, type === 'Upgrade' ? 'crisium_grid' : 'project_atlas', 'new')
    exercise(g.play(p), d => pick(d, type, t))
    assert.equal(g.runner.credits, 30 - p.card.cost! + (t.card.type === type.toLowerCase() ? 5 : 0))
    assert.ok(!t.rezzed)
    assert.ok(g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(t.id)))
  }
})

test('Embezzle also counts ice and upgrades without trashing the wrong type', () => {
  for (const type of ['Ice', 'Upgrade']) {
    const g = runner(),
      p = add(g, 'embezzle'),
      t = add(g, 'ice_wall'),
      u = add(g, 'crisium_grid')
    exercise(g.play(p), d => (d.phase === 'choice' ? pick(d, type) : pass(d)))
    assert.equal(g.runner.credits, 30 - p.card.cost! + 4)
    assert.equal(t.zone, type === 'Ice' ? 'discard' : 'hand')
    assert.equal(u.zone, type === 'Upgrade' ? 'discard' : 'hand')
  }
})

test('Déjà Vu can decline to recover any viruses', () => {
  const g = runner(),
    p = add(g, 'deja_vu'),
    t = add(g, 'datasucker', 'discard')
  exercise(g.play(p), decline)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

test('Meeting of Minds may search without finding before revealing existing cards in grip', () => {
  const g = runner(),
    p = add(g, 'meeting_of_minds'),
    t = add(g, 'kati_jones'),
    u = add(g, 'kati_jones', 'deck')
  exercise(g.play(p), d => (d.options.some(o => o.card === u.uid) ? decline(d) : pick(d, t, /Yes/)))
  assert.equal(t.zone, 'hand')
  assert.equal(u.zone, 'deck')
  assert.equal(g.runner.credits, 31 - p.card.cost!)
  assert.ok(g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(t.id)))
})

test('Declining Compile before selecting a pile leaves both piles intact through turn end', () => {
  const g = runner()
  const p = add(g, 'compile')
  add(g, 'corroder', 'deck')
  const heap = add(g, 'mimic', 'discard')
  const stack = g.runner.deck.map(t => t.uid)
  const agenda = add(g, 'project_atlas')
  live(g, 'pop_up_window', 'hq')
  let declined = false
  exercise(g.play(p), d => {
    if (d.focus === p && d.options.some(o => o.label === 'Stack')) {
      declined = true
      return pick(d, 'Decline')
    }
    if (d.phase === 'access') assert.equal(g.rig.length, 0)
    return d.phase === 'choice' ? 0 : pass(d)
  })
  assert.ok(declined)
  assert.equal(agenda.zone, 'scored')
  assert.deepEqual(g.runner.deck.map(t => t.uid), stack)
  assert.deepEqual(g.runner.discard, [heap, p])
  exercise(g.emit('turnEnd'), pass)
  assert.deepEqual(g.runner.deck.map(t => t.uid), stack)
  assert.deepEqual(g.runner.discard, [heap, p])
  assert.equal(g.rig.length, 0)
})

test('Compile can fail to find a program after looking at the stack without bypassing ice', () => {
  const g = runner(),
    t = add(g, 'corroder', 'deck')
  live(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'compile')), d =>
    d.options.some(o => o.label === 'Stack') ? pick(d, 'Stack') : decline(d),
  )
  assert.equal(t.zone, 'deck')
  assert.equal(g.rig.length, 0)
  assert.ok(!g.flags.success)
})

test('Window of Opportunity installs from grip and the Corp can decline the free rez', () => {
  const g = runner(),
    t = add(g, 'corroder'),
    p = add(g, 'window_of_opportunity'),
    ice = live(g, 'ice_wall', 'hq')
  exercise(g.play(p), d =>
    d.phase === 'choice' && d.options.some(o => o.card === t.uid) ? pick(d, t) : decline(d),
  )
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 30 - p.card.cost! - t.card.cost!)
  assert.equal(g.flags.success, 1)
  assert.equal(ice.rezzed, false)
})

test('Brute Force Hack can pay the last credits for an exact match', () => {
  const g = runner(),
    wall = live(g, 'wall_of_static', 'rd')
  g.runner.credits = wall.card.cost!
  exercise(g.play(add(g, 'brute_force_hack')), d => d.options.length - 1)
  assert.equal(g.runner.credits, 0)
  assert.equal(wall.rezzed, false)
})

test('Vamp can spend the last credits even when the Corp has fewer', () => {
  const g = runner(),
    p = add(g, 'vamp'),
    a = add(g, 'project_atlas')
  g.runner.credits = p.card.cost! + 4
  g.corp.credits = 2
  exercise(g.play(p), d => (d.focus === p && d.options[0].mode === 'breach' ? d.options.length - 1 : pass(d)))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.tags, 1)
  assert.equal(a.zone, 'hand')
})

test('Wanton Destruction can spend all remaining clicks on a smaller HQ', () => {
  const g = runner(),
    p = add(g, 'wanton_destruction'),
    a = add(g, 'project_atlas')
  exercise(g.play(p), d => (d.focus === p && d.options[0].label === 'Breach HQ' ? d.options.length - 1 : pass(d)))
  assert.equal(g.runner.clicks, 0)
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.points, 0)
})

for (const id of ['aircheck', 'trick_shot', 'chastushka', 'overclock'])
  test(id + ' pays a run toll only if the Runner accepts it', () => {
    const second = id === 'aircheck' || id === 'trick_shot'
    const g = runner(),
      site = second ? 'new' : 'hq',
      p = add(g, id),
      accept = id === 'overclock'
    live(g, 'cold_site_server', site).counters.power = 1
    let decisions = 0
    exercise(g.play(p), d => {
      if (d.options.some(o => o.answer === true) && d.focus === p) {
        decisions++
        return d.options.findIndex(o => o.answer === ((second && decisions === 1) || accept))
      }
      return pass(d)
    })
    assert.equal(decisions, second ? 2 : 1)
    assert.equal(g.flags.success || 0, Number(accept || second))
    assert.equal(g.runner.clicks, 4 - Number(accept))
    assert.equal(g.runner.credits, 30 - p.card.cost! - Number(accept))
  })

test('Independent Thinking also allows zero cards or a single non-directive', () => {
  for (const trash of [false, true]) {
    const g = runner(),
      p = install(g, 'corroder'),
      q = install(g, 'daily_casts')
    exercise(g.play(add(g, 'independent_thinking')), d =>
      trash && d.options.some(o => o.card === p.uid) ? pick(d, p) : decline(d),
    )
    assert.equal(g.runner.hand.length, Number(trash))
    assert.equal(p.zone, trash ? 'discard' : 'installed')
    assert.equal(q.zone, 'installed')
  }
})

test('Harmony AR Therapy expires even when the Runner retrieves nothing', () => {
  const g = runner(),
    p = add(g, 'harmony_ar_therapy'),
    t = add(g, 'sure_gamble', 'discard')
  exercise(g.play(p), decline)
  assert.equal(t.zone, 'discard')
  assert.ok(p.marks.removed)
})

test('Test Run installs the searched program from the stack for free, then puts it on top', () => {
  const g = runner(),
    p = add(g, 'test_run'),
    t = add(g, 'corroder', 'deck')
  exercise(g.play(p), d => pick(d, 'Stack', t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 30 - p.card.cost!)
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.deck[0], t)
})

test('Game Day draws nothing if the grip already exceeds the hand size limit', () => {
  const g = runner()
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  exercise(g.play(add(g, 'game_day')), pass)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.clicks, 3)
})

for (const id of ['lean_and_mean', 'pushing_the_envelope'])
  test(id + ' checks its count threshold as the run begins', () => {
    for (const over of [false, true]) {
      const g = runner(),
        b = install(g, 'corroder')
      for (let i = 0; i < 2 + Number(over); i++) {
        if (id === 'pushing_the_envelope') add(g, 'sure_gamble')
        else install(g, 'datasucker')
      }
      install(g, 'ice_wall', 'hq')
      const strengths: number[] = []
      exercise(g.play(add(g, id)), d => {
        if (g.run?.phase === 'approach-ice') strengths.push(g.strength(b))
        return pass(d)
      })
      assert.ok(strengths.length > 0)
      assert.equal(strengths[0], over ? 2 : 4)
      assert.equal(g.strength(b), 2)
    }
  })

test('Matching Black Hat with the last credits boosts both centrals only for this turn', () => {
  const g = runner(),
    p = add(g, 'black_hat')
  g.runner.credits = p.card.cost! + 3
  exercise(g.play(p), d => (d.traceBid && d.side === 'runner' ? 3 : pass(d)))
  assert.equal(g.runner.credits, 0)
  for (const pile of ['hand', 'deck'] as const) {
    const targets = Array.from({ length: 2 }, () => add(g, 'hostile_takeover', pile))
    add(g, 'hedge_fund', pile)
    exercise(g.makeRun(pile === 'hand' ? 'hq' : 'rd'), pass)
    assert.ok(targets.every(t => t.zone === 'scored'))
  }
  exercise(g.beginTurn('runner', g.runner), pass)
  const next = add(g, 'project_atlas', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.equal(next.zone, 'deck')
  assert.equal(g.runner.points, 4)
})

test('Matching White Hat with the last credits can shuffle back two revealed cards but not a third', () => {
  const g = runner(),
    p = add(g, 'white_hat'),
    a = add(g, 'project_atlas'),
    b = add(g, 'hedge_fund'),
    c = add(g, 'ice_wall')
  exercise(g.makeRun('archives'), pass)
  g.runner.credits = p.card.cost! + 2
  exercise(g.play(p), d => (d.traceBid ? (d.side === 'runner' ? 2 : 0) : pick(d, a, b, c)))
  assert.equal(g.runner.credits, 0)
  assert.equal(a.zone, 'deck')
  assert.equal(b.zone, 'deck')
  assert.deepEqual(g.corp.hand, [c])
})

test('Another Day, Another Paycheck pays out on a tied trace with both pools depleted', () => {
  const g = runner()
  exercise(g.play(add(g, 'another_day_another_paycheck')))
  const agenda = add(g, 'project_atlas')
  g.runner.credits = 2
  g.corp.credits = 3
  exercise(g.makeRun('hq'), d => (d.traceBid ? d.options.length - 1 : pass(d)))
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.runner.credits, 2)
  assert.equal(g.corp.credits, 0)
})

for (const id of ['beta_build', 'compile'])
  test(id + ' can finish a stack search without ever installing the program', () => {
    const g = runner(),
      p = add(g, id)
    g.runner.deck = []
    const t = add(g, 'corroder', 'deck')
    live(g, 'pop_up_window', 'hq')
    add(g, 'hedge_fund')
    let accessed = false
    exercise(g.play(p), d => {
      if (d.options.some(o => o.card === t.uid)) return decline(d)
      if (d.options.some(o => o.label === 'Stack')) return pick(d, 'Stack')
      if (d.phase === 'access') {
        accessed = true
        assert.equal(t.zone, 'deck')
      }
      return pass(d)
    })
    assert.ok(accessed)
    assert.equal(g.flags.success, 1)
  })

for (const id of ['hostage', 'planned_assault', 'emergent_creativity'])
  test(id + ' can find nothing despite a legal target', () => {
    const g = runner(),
      p = add(g, id)
    g.runner.deck = []
    const card = add(
      g,
      id === 'hostage' ? 'kati_jones' : id === 'planned_assault' ? 'legwork' : 'corroder',
      'deck',
    )
    const trashed = id === 'emergent_creativity' && add(g, 'cleaver')
    exercise(g.play(p), d =>
      trashed && d.options.some(o => o.card === trashed.uid) ? pick(d, trashed) : decline(d),
    )
    assert.equal(card.zone, 'deck')
    assert.ok(!g.flags.runs)
    assert.equal(g.runner.credits, 30 - p.card.cost!)
    if (trashed) assert.equal(trashed.zone, 'discard')
  })

test('Direct Access can shuffle itself back after a failed run', () => {
  const g = runner(),
    p = add(g, 'direct_access')
  live(g, 'ice_wall', 'hq')
  exercise(g.play(p), d => (d.focus === p ? pick(d, 'Yes') : pass(d)))
  assert.equal(p.zone, 'deck')
  assert.ok(!g.flags.success)
})

test('Reprise may end after removing the ice without attempting a second run', () => {
  const g = runner(),
    p = add(g, 'reprise')
  add(g, 'project_atlas', 'deck')
  exercise(g.makeRun('rd'), pass)
  const wall = live(g, 'ice_wall', 'hq')
  exercise(g.play(p), decline)
  assert.equal(wall.zone, 'hand')
  assert.equal(g.flags.runs, 1)
})

test('Recon allows the Runner to jack out before a subroutine can resolve', () => {
  const g = runner(),
    p = add(g, 'recon'),
    agenda = add(g, 'project_atlas')
  live(g, 'pop_up_window', 'hq')
  exercise(g.play(p), d => (d.focus === p ? pick(d, 'Yes') : pass(d)))
  assert.ok(!g.flags.success)
  assert.equal(agenda.zone, 'hand')
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

test('Making an Entrance can reorder without trashing anything', () => {
  const g = runner(),
    p = add(g, 'making_an_entrance')
  const top = g.runner.deck.slice(0, 6)
  exercise(g.play(p), d =>
    d.options.some(o => o.mode === 'decline') ? decline(d) : pick(d, ...top.slice().reverse()),
  )
  assert.deepEqual(g.runner.deck.slice(0, 6), top.reverse())
  assert.deepEqual(g.runner.discard, [p])
})

test('Insight can put a deeper card on top before revealing R&D', () => {
  const g = runner(),
    agenda = add(g, 'project_atlas', 'deck')
  add(g, 'ice_wall', 'deck')
  exercise(g.play(add(g, 'insight')), d => pick(d, 'Yes', agenda))
  assert.equal(g.corp.deck[0], agenda)
  assert.ok(g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.[0] === agenda.id))
})

test('Kraken can target the breached server or ice elsewhere after a Cyber Threat steal', () => {
  for (const stay of [true, false]) {
    const g = runner()
    const agenda = add(g, 'project_atlas', stay ? 'discard' : 'deck')
    const ice = ['hq', 'rd', 'archives'].map(site => install(g, 'ice_wall', site))
    const attack = stay ? 'Archives' : 'R&D'
    exercise(g.play(add(g, 'cyber_threat')), d =>
      d.options.some(o => o.label === attack) ? pick(d, attack) : decline(d),
    )
    assert.equal(agenda.zone, 'scored')
    exercise(g.play(add(g, 'kraken')), d => pick(d, stay ? 'Archives' : 'HQ'))
    assert.deepEqual(
      ice.map(t => t.zone),
      stay ? ['installed', 'installed', 'discard'] : ['discard', 'installed', 'installed'],
    )
  }
})
