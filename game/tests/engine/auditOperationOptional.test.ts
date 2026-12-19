import { pointTotal } from '../../engine/playerStats.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, install, live, pass, pick } from '../rulings/corpRulingsHelpers.ts'

function prepared() {
  const g = fixture()
  g.serial = 3
  g.corp.credits = 20
  g.corp.clicks = 3
  g.runner.tags = 2
  g.flags.lastSuccess = g.flags.lastSteal = 1
  g.addToScore(add(g, 'priority_requisition'), 'runner')
  g.runner.points = 3
  return g
}

for (const [id, income, drawn] of [
  ['lateral_growth', 4, 0], ['ultraviolet_clearance', 10, 4], ['top_down_solutions', 0, 2],
  ['mitosis', 0, 0], ['shipment_from_mirrormorph', 0, 0], ['friends_in_high_places', 0, 0],
  ['greasing_the_palm', 5, 0], ['peer_review', 7, 0], ['psychokinesis', 0, 0],
  ['digital_rights_management', 0, 1], ['pivot', 0, 1], ['fast_break', 1, 0], ['active_policing', 0, 0],
] as const) {
  test(id + ' permits skipping a legal install while preserving mandatory effects', () => {
    const g = prepared()
    const fromHQ = add(g, 'pad_campaign')
    const fromArchives = add(g, 'hostile_takeover', 'discard')
    const top = add(g, 'hostile_takeover', 'deck')
    const before = g.corp.hand.length
    const op = add(g, id)
    let skipped = false
    exercise(g.play(op), d => {
      if ((id === 'pivot' || id === 'digital_rights_management') && top.zone === 'deck') return pick(d, top)
      const answer = pass(d)
      if (d.options[answer]?.mode === 'decline' && d.options.some(o => o.card)) skipped = true
      return answer
    })
    assert.ok(skipped)
    assert.equal(g.installed('corp').length, 0)
    assert.equal(fromHQ.zone, 'hand')
    assert.equal(fromArchives.zone, 'discard')
    assert.equal(top.zone, drawn ? 'hand' : 'deck')
    assert.equal(g.corp.hand.length, before + drawn)
    assert.equal(g.corp.credits, 20 - op.card.cost! + income)
    assert.equal(g.runner.tags, 2)
    if (id === 'active_policing') assert.equal(g.flags.nextClicks, -1)
  })
}

for (const [id, corp, runner, draws] of [
  ['celebrity_gift', 0, 0, 0], ['reuse', 0, 0, 0], ['special_report', 0, 0, 0],
  ['attitude_adjustment', 0, 0, 2], ['distract_the_masses', 0, 2, 0], ['simulation_reset', 0, 0, 0],
  ['liquidation', 0, 0, 0], ['mutually_assured_destruction', 0, 0, 0], ['extract', 6, 0, 0],
  ['freelancer', 0, 0, 0], ['biased_reporting', 2, 0, 0], ['subcontract', 0, 0, 0], ['sudden_commandment', 0, 0, 2],
  ['divert_power', 0, 0, 0], ['kakurenbo', 0, 0, 0], ['business_as_usual', 0, 0, 0], ['shipment_from_kaguya', 0, 0, 0],
] as const) {
  test(id + ' permits zero targets even with eligible cards present', () => {
    const g = prepared()
    const wall = live(g, 'ice_wall', 'rd')
    wall.counters.virus = 2
    const ice = install(g, 'ice_wall', 'hq')
    const connection = install(g, 'kati_jones')
    const archive = add(g, 'hostile_takeover', 'discard')
    archive.faceup = true
    add(g, 'hedge_fund')
    const keep = [...g.corp.hand]
    const cards = g.corp.deck.slice(0, draws)
    const credits = g.runner.credits
    const op = add(g, id)
    let skipped = false
    exercise(g.play(op), d => {
      const answer = pass(d)
      if (d.options[answer]?.mode === 'decline' && d.options.some(o => o.card)) skipped = true
      return answer
    })
    assert.ok(skipped)
    assert.equal(g.corp.credits, 20 - op.card.cost! + corp)
    assert.equal(g.runner.credits, credits + runner)
    assert.equal(g.runner.tags, 2)
    assert.equal(connection.zone, 'installed')
    assert.ok(wall.rezzed)
    assert.ok(!ice.rezzed)
    assert.ok(!ice.counters.advancement && !wall.counters.advancement)
    assert.equal(wall.counters.virus, 2)
    assert.equal(archive.zone, 'discard')
    assert.equal(archive.faceup, id !== 'kakurenbo')
    assert.equal(g.corp.hand.length, keep.length + draws)
    assert.ok([...keep, ...cards].every(t => g.corp.hand.includes(t)))
    if (['kakurenbo', 'simulation_reset', 'distract_the_masses'].includes(id)) assert.ok(op.marks.removed)
  })
}

test('Declining Accelerated Diagnostics trashes all three cards; declining Genotyping leaves the next two in Archives', () => {
  const g = prepared()
  const fund = add(g, 'hedge_fund', 'deck')
  const cards = g.corp.deck.slice(0, 6)
  const first = add(g, 'accelerated_diagnostics')
  exercise(g.play(first), pass)
  assert.equal(fund.zone, 'discard')
  assert.equal(g.corp.credits, 20 - first.card.cost!)
  const second = add(g, 'genotyping')
  exercise(g.play(second), pass)
  assert.ok(second.marks.removed)
  assert.ok(cards.slice(0, 5).every(t => t.zone === 'discard'))
  assert.equal(cards[5].zone, 'deck')
})

test('Big Deal can leave an eligible, fully advanced agenda unscored', () => {
  const g = prepared()
  const atlas = install(g, 'project_atlas', 'new')
  const op = add(g, 'big_deal')
  exercise(g.play(op), pass)
  assert.ok(op.marks.removed)
  assert.equal(atlas.zone, 'installed')
  assert.equal(atlas.counters.advancement, 4)
  assert.equal(g.corp.points, 0)
  assert.equal(g.corp.clicks, 0)
})

test('Greasing the Palm can keep the tag after installing. Unleash can skip a damaging subroutine after rezzing', () => {
  const g = prepared()
  const ice = add(g, 'neural_katana')
  const grip = g.runner.hand.length
  const grease = add(g, 'greasing_the_palm')
  exercise(g.play(grease), d => d.options.some(o => o.card === ice.uid) ? pick(d, ice) : pass(d))
  assert.equal(ice.zone, 'installed')
  assert.equal(g.runner.tags, 2)
  assert.ok(!ice.counters.advancement)
  const unleash = add(g, 'unleash')
  const before = g.corp.credits
  exercise(g.play(unleash), pass)
  assert.equal(g.corp.credits, before - unleash.card.cost!)
  assert.equal(g.runner.tags, 1)
  assert.ok(ice.rezzed)
  assert.equal(g.runner.hand.length, grip)
})

test('Declining Threat 3 payments preserves the printed tags and sends only two grip cards to the stack', () => {
  for (const id of ['oppo_research', 'bring_them_home']) {
    const g = prepared()
    const grip = [...g.runner.hand]
    const op = add(g, id)
    exercise(g.play(op), pass)
    assert.equal(g.corp.credits, 20 - op.card.cost!)
    assert.equal(g.corp.clicks, 0)
    if (id === 'oppo_research') assert.equal(g.runner.tags, 4)
    else {
      assert.equal(g.runner.hand.length, grip.length - 2)
      assert.ok(g.runner.deck.slice(0, 2).every(t => grip.includes(t)))
    }
  }
})

test('Declining Nonequivalent Exchange leaves the Runner unpaid', () => {
  const g = prepared()
  const op = add(g, 'nonequivalent_exchange')
  const credits = g.runner.credits
  exercise(g.play(op), pass)
  assert.equal(g.corp.credits, 20 + 5 - op.card.cost!)
  assert.equal(g.runner.credits, credits)
})

test('Trick of Light can decline the source or move zero, one or two advancement counters', () => {
  for (const count of [-1, 0, 1, 2]) {
    const g = prepared()
    const from = install(g, 'ice_wall', 'rd')
    const to = install(g, 'project_atlas', 'new')
    from.counters.advancement = 3
    const op = add(g, 'trick_of_light')
    exercise(g.play(op), d => {
      if (d.options.some(o => o.card === to.uid)) return pick(d, to)
      if (count === -1) return d.options.some(o => o.card) ? pass(d) : 1
      if (d.options.some(o => o.card === from.uid)) return pick(d, from)
      return count
    })
    const moved = Math.max(0, count)
    assert.equal(from.counters.advancement, 3 - moved)
    assert.equal(to.counters.advancement ?? 0, moved)
  }
})

test('The Corp can choose zero, one or two for advancement and bad publicity operations', () => {
  for (const id of ['shipment_from_sansan', 'witness_tampering', 'restoring_face']) {
    for (const n of [0, 1, 2]) {
      const g = prepared()
      g.corp.badPub = 3
      const sysop = live(g, 'akitaro_watanabe', 'hq')
      const wall = install(g, 'ice_wall', 'hq')
      const op = add(g, id)
      exercise(g.play(op), d => d.options[0].mode === 0 ? n : pick(d, sysop, wall))
      assert.equal(sysop.zone, id === 'restoring_face' ? 'discard' : 'installed')
      assert.equal(g.corp.badPub, id === 'shipment_from_sansan' ? 3 : 3 - n)
      assert.equal(wall.counters.advancement ?? 0, id === 'shipment_from_sansan' ? n : 0)
    }
  }
})

test('Searches can find no cards even if there are eligible titles in R&D', () => {
  for (const id of ['recruiting_trip', 'localized_product_line']) {
    const g = prepared()
    const sysop = add(g, 'akitaro_watanabe', 'deck')
    const before = g.corp.hand.length
    const op = add(g, id)
    exercise(g.play(op), d => d.prompt?.includes('how many') ? 2 : pass(d))
    assert.equal(sysop.zone, 'deck')
    assert.equal(g.corp.hand.length, before)
    assert.equal(g.corp.credits, 20 - (id === 'recruiting_trip' ? 2 : op.card.cost!))
  }
})

test('Revealing the grip does not require taking any of the eligible cards or buying any counters', () => {
  for (const id of ['touch_ups', 'invasion_of_privacy', 'focus_group']) {
    const g = prepared()
    const wall = install(g, 'ice_wall', 'rd')
    const event = add(g, 'sure_gamble')
    const grip = [...g.runner.hand]
    const op = add(g, id)
    exercise(g.play(op), pass)
    assert.ok(g.project('corp').log.some(t => t.includes(event.card.title)))
    assert.deepEqual(g.runner.hand, grip)
    assert.equal(g.corp.credits, 20 - op.card.cost!)
    assert.equal(wall.counters.advancement ?? 0, id === 'touch_ups' ? 2 : 0)
  }
})

test('Take zero can be chosen for X and voluntary tag removal despite ample funds and tags', () => {
  for (const id of ['psychographics', 'ip_enforcement', 'bigger_picture', 'recruiting_trip']) {
    const g = prepared()
    const wall = install(g, 'ice_wall', 'rd')
    const sysop = add(g, 'akitaro_watanabe', 'deck')
    const credits = g.runner.credits
    const op = add(g, id)
    exercise(g.play(op), d => Math.max(0, d.options.findIndex(o => o.mode === 'take')))
    assert.equal(op.zone, 'discard')
    assert.equal(g.runner.tags, 2)
    assert.equal(g.runner.credits, credits)
    assert.equal(g.corp.credits, 20 - (op.card.cost ?? 0))
    assert.equal(g.runner.scored.length, 1)
    assert.ok(!wall.counters.advancement)
    assert.equal(sysop.zone, 'deck')
  }
})

test('Power Shutdown can trash zero R&D cards and force the Runner to trash a free program', () => {
  const g = prepared()
  const free = install(g, 'datasucker')
  const target = install(g, 'self_modifying_code')
  const top = g.corp.deck[0]
  g.flags.lastRuns = 1
  exercise(g.play(add(g, 'power_shutdown')), d => pick(d, target))
  assert.equal(g.corp.deck[0], top)
  assert.equal(free.zone, 'installed')
  assert.equal(target.zone, 'discard')
})

test('Kakurenbo may immediately install a previously hidden agenda just trashed from HQ', () => {
  const g = prepared()
  const chosen = add(g, 'project_atlas')
  const old = add(g, 'hedge_fund', 'discard')
  old.faceup = true
  const op = add(g, 'kakurenbo')
  exercise(g.play(op), d => d.options.some(o => o.card === chosen.uid) ? pick(d, chosen) : pass(d))
  assert.ok(op.marks.removed)
  assert.equal(chosen.zone, 'installed')
  assert.equal(chosen.counters.advancement, 2)
  assert.ok(!chosen.faceup && !old.faceup)
})

test('Bring Them Home can pay at threat to shuffle a third card away', () => {
  const g = prepared()
  const grip = [...g.runner.hand]
  const op = add(g, 'bring_them_home')
  exercise(g.play(op), d => pick(d, 'Yes'))
  assert.equal(g.corp.credits, 18 - op.card.cost!)
  assert.equal(grip.filter(t => t.zone === 'deck').length, 3)
})

test('Declining Hangeki adds a negative-point agenda and does not access the chosen installed trap', () => {
  const g = prepared()
  const trap = install(g, 'snare', 'new')
  g.flags.lastTrash = 1
  const op = add(g, 'hangeki')
  const grip = g.runner.hand.length
  exercise(g.play(op), d => pick(d, trap, /agenda point/))
  assert.ok(g.runner.scored.includes(op))
  assert.equal(g.runner.hand.length, grip)
  assert.equal(trap.zone, 'installed')
  assert.equal(pointTotal(g, g.runner), 2)
})

test('Death and Taxes income and Subliminal Messaging recovery may each be skipped', () => {
  const g = prepared()
  exercise(g.play(add(g, 'death_and_taxes')))
  const credits = g.corp.credits
  const t = add(g, 'kati_jones')
  exercise(g.install(t), pass)
  exercise(g.trashMany([t], 'runner'), pass)
  assert.equal(g.corp.credits, credits)
  const message = add(g, 'subliminal_messaging')
  exercise(g.play(message))
  g.serial += 2
  exercise(g.emit('turnStart'), pass)
  assert.equal(message.zone, 'discard')
})

test('Game Over trashes only the chosen type even when the Corp names Event', () => {
  for (const type of ['hardware', 'resource', 'event']) {
    const g = prepared()
    const resource = install(g, 'kati_jones')
    const hardware = install(g, 'akamatsu_mem_chip')
    const credits = g.runner.credits
    exercise(g.play(add(g, 'game_over')), d => {
      const mode = d.options.findIndex(o => o.mode === type)
      return mode === -1 ? pass(d) : mode
    })
    assert.equal(g.runner.credits, credits)
    assert.equal(hardware.zone, type === 'hardware' ? 'discard' : 'installed')
    assert.equal(resource.zone, type === 'resource' ? 'discard' : 'installed')
    assert.equal(g.corp.badPub, 1)
  }
})

test('The Runner can protect the Corp’s bad publicity even when doing so trashes every resource', () => {
  const g = prepared()
  const first = install(g, 'kati_jones')
  const other = install(g, 'daily_casts')
  g.corp.badPub = 1
  exercise(g.play(add(g, 'the_all_seeing_i')), pass)
  assert.equal(g.corp.badPub, 1)
  assert.equal(first.zone, 'discard')
  assert.equal(other.zone, 'discard')
})

for (const [id, base] of [
  ['door_to_door', 1], ['enforcing_loyalty', 3], ['foxfire', 7], ['hard_hitting_news', 4],
  ['hatchet_job', 5], ['manhunt', 2], ['midseason_replacements', 6], ['power_grid_overload', 2],
  ['punitive_counterstrike', 5], ['scapenet', 7], ['sea_source', 3], ['snatch_and_grab', 3],
  ['threat_level_alpha', 1], ['trojan_horse', 4],
] as const) {
  test(id + ' fails on a paid trace tie, leaving tag, grip and eligible rig cards intact', () => {
    const g = prepared()
    const rig = ['kati_jones', 'akamatsu_mem_chip', 'self_modifying_code', 'cookbook'].map(t => install(g, t))
    g.runner.credits = 12
    g.flags.lastRuns = g.flags.lastAccess = 1
    g.flags.lastStolenPoints = 3
    const op = add(g, id)
    const hand = [...g.runner.hand]
    const answer = (d: import('../../engine/api.ts').Decision) =>
      d.prompt?.startsWith('Trace') ? d.side === 'corp' ? 1 : base + 1 : pass(d)
    exercise(g.play(op), answer)
    g.active = 'runner'
    if (id === 'door_to_door') exercise(g.emit('turnStart'), answer)
    if (id === 'manhunt') exercise(g.makeRun('archives'), answer)
    assert.equal(g.runner.credits, 12 - base - 1)
    assert.equal(g.corp.credits, 20 - op.card.cost! - 1)
    assert.equal(g.runner.tags, 2)
    assert.deepEqual(g.runner.hand, hand)
    assert.ok(rig.every(t => t.zone === 'installed'))
  })
}

const types = ['Event', 'Resource', 'Program', 'Hardware', 'Asset', 'Upgrade', 'Agenda', 'Operation', 'Ice', 'Identity']
for (const id of ['standard_procedure', 'focus_group', 'touch_ups']) {
  test(id + ' reveals the grip for any named type and counts or moves only matching cards', () => {
    for (const type of types) {
      const g = prepared()
      const wall = install(g, 'ice_wall', 'hq')
      for (const t of [...g.runner.hand]) g.move(t, 'deck')
      const cards = ['sure_gamble', 'cleaver', 'akamatsu_mem_chip', 'kati_jones'].map(card => add(g, card))
      const match = cards.find(t => t.card.type === type.toLowerCase())
      const op = add(g, id)
      let named = false
      exercise(g.play(op), d => {
        const i = d.options.findIndex(o => o.label === type)
        if (i !== -1) {
          named = true
          return i
        }
        return pick(d, match ?? wall, wall, '1', 'Yes')
      })
      assert.ok(named)
      const n = Number(!!match)
      const advance = id === 'touch_ups' ? 2 : id === 'focus_group' ? n : 0
      assert.equal(wall.counters.advancement ?? 0, advance)
      const credits = id === 'standard_procedure' ? 2 * n : id === 'focus_group' ? -n : 0
      assert.equal(g.corp.credits, 20 - op.card.cost! + credits)
      for (const t of cards) assert.equal(t.zone, id === 'touch_ups' && t === match ? 'deck' : 'hand')
    }
  })
}

for (const site of ['rd', 'hq', 'archives']) {
  test('An Offer You Can’t Refuse gives the Runner the offered ' + site + ' agenda on acceptance', () => {
    for (const accept of [true, false]) {
      const g = fixture()
      for (const q of [...g.corp.hand]) g.move(q, 'deck')
      const q = add(g, 'hostile_takeover', site === 'rd' ? 'deck' : site === 'hq' ? 'hand' : 'discard')
      const op = add(g, 'an_offer_you_cant_refuse')
      exercise(g.play(op), d => {
        if (!g.run && d.side === 'corp') return pick(d, site === 'rd' ? 'R&D' : site === 'hq' ? 'HQ' : 'Archives')
        return accept && d.focus === op ? pick(d, 'Yes') : pass(d)
      })
      assert.equal(g.runner.scored.includes(q), accept)
      assert.equal(g.corp.scored.includes(op), !accept)
    }
  })
}

for (const site of ['archives', 'rd']) {
  test('Hyoubu Precog Manifold denies a steal from ' + site + ' on a mismatched bid', () => {
    const g = fixture()
    const q = add(g, 'hostile_takeover', site === 'rd' ? 'deck' : 'discard')
    exercise(g.play(add(g, 'hyoubu_precog_manifold')), d => pick(d, site === 'rd' ? 'R&D' : 'Archives'))
    g.active = 'runner'
    exercise(g.makeRun(site), d => d.options[0]?.pickPurpose === 'psiBid' && d.side === 'corp' ? 1 : pass(d))
    assert.ok(g.flags['success:' + site])
    assert.ok(!g.flags['breach:' + site])
    assert.ok(!g.runner.scored.includes(q))
  })
}

test('Sunset can rearrange the ice at any central or remote without disturbing the others', () => {
  for (const label of ['Archives', 'R&D', 'HQ', 'Server 1']) {
    const g = fixture()
    install(g, 'pad_campaign', 'new')
    const sites = g.servers.map(s => ({ s, inner: install(g, 'ice_wall', s.id), outer: install(g, 'archer', s.id) }))
    exercise(g.play(add(g, 'sunset')), d => pick(d, label, ...sites.map(({ outer }) => outer)))
    for (const { s, inner, outer } of sites)
      assert.deepEqual(s.ice, s.label === label ? [outer, inner] : [inner, outer])
  }
})

test('A Runner who can afford SYNC Rerouting can still take a tag and keep the credits', () => {
  const g = fixture()
  exercise(g.play(add(g, 'sync_rerouting')))
  g.active = 'runner'
  exercise(g.makeRun('archives'), pass)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 5)
  assert.ok(g.flags['success:archives'])
})

test('Biased Reporting taxes retained hardware while ignoring resources and programs', () => {
  const g = prepared()
  install(g, 'akamatsu_mem_chip')
  install(g, 'akamatsu_mem_chip')
  install(g, 'kati_jones')
  const op = add(g, 'biased_reporting')
  exercise(g.play(op), d => d.side === 'corp' ? pick(d, /hardware/i) : pass(d))
  assert.equal(g.corp.credits, 20 - op.card.cost! + 4)
  assert.equal(g.rig.length, 3)
})

test('Greasing the Palm advances the new ice and Unleash fires its first subroutine', () => {
  const g = prepared(), q = add(g, 'neural_katana')
  exercise(g.play(add(g, 'greasing_the_palm')), d => pick(d, q, 'Yes'))
  assert.equal(q.counters.advancement, 1)
  assert.equal(g.runner.tags, 1)
  const hand = g.runner.hand.length
  exercise(g.play(add(g, 'unleash')), d => pick(d, q))
  assert.ok(q.rezzed)
  assert.equal(g.runner.hand.length, hand - 3)
  assert.equal(g.runner.tags, 0)
})

test('Sudden Commandment can buy a click whether or not it plays the Hedge Fund it just drew', () => {
  for (const play of [true, false]) {
    const g = prepared(), nested = add(g, 'hedge_fund', 'deck'), op = add(g, 'sudden_commandment')
    exercise(g.play(op), d => {
      if (play && d.options.some(o => o.card === nested.uid)) return pick(d, nested)
      return d.options.some(o => o.answer) ? pick(d, 'Yes') : pass(d)
    })
    assert.equal(nested.zone, play ? 'discard' : 'hand')
    assert.equal(g.corp.clicks, 4)
    assert.equal(g.corp.credits, 20 - op.card.cost! - 3 + (play ? 4 : 0))
  }
})

for (const id of ['consulting_visit', 'digital_rights_management', 'fast_track', 'pivot', 'secure_and_protect']) {
  test(id + ' may fail to find a card even when R&D contains a legal target', () => {
    const g = prepared()
    for (const q of [...g.corp.deck, ...g.corp.hand]) g.move(q, 'discard')
    const q = add(g, id === 'consulting_visit' ? 'hedge_fund' : id === 'secure_and_protect' ? 'ice_wall' : 'hostile_takeover', 'deck')
    const op = add(g, id)
    exercise(g.play(op), pass)
    assert.equal(q.zone, 'deck')
    assert.equal(g.corp.credits, 20 - op.card.cost!)
    assert.equal(g.corp.hand.length, 0)
    assert.equal(g.installed('corp').length, 0)
  })
}

test('Reclamation Order can take no copies and Localized Product Line can stop after the first', () => {
  for (const id of ['reclamation_order', 'localized_product_line']) {
    const g = prepared()
    const source = id === 'reclamation_order' ? 'discard' : 'deck'
    const a = add(g, 'ice_wall', source), b = add(g, 'ice_wall', source)
    const hand = g.corp.hand.length
    let first = true
    exercise(g.play(add(g, id)), d => {
      if (!first) return pass(d)
      first = false
      return pick(d, a, a.card.title)
    })
    assert.equal(g.corp.hand.length, hand + Number(source === 'deck'))
    assert.equal(a.zone, source === 'deck' ? 'hand' : source)
    assert.equal(b.zone, source)
  }
})

test('Trust Operation can trash either resource and rez an archived asset regardless', () => {
  for (const first of [true, false]) {
    const g = prepared()
    const a = install(g, 'kati_jones'), b = install(g, 'daily_casts')
    const q = add(g, 'pad_campaign', 'discard')
    exercise(g.play(add(g, 'trust_operation')), d => pick(d, first ? a : b, q))
    assert.equal(a.zone, first ? 'discard' : 'installed')
    assert.equal(b.zone, first ? 'installed' : 'discard')
    assert.equal(q.zone, 'installed')
    assert.ok(q.rezzed)
  }
})

test('Simulation Reset can recycle the card just trashed or a different archived card', () => {
  for (const fresh of [true, false]) {
    const g = prepared()
    const a = add(g, 'ice_wall'), b = add(g, 'hedge_fund', 'discard')
    const hand = g.corp.hand.length
    exercise(g.play(add(g, 'simulation_reset')), d => {
      const target = a.zone === 'hand' || fresh ? a : b
      return d.options.some(o => o.card === target.uid) ? pick(d, target) : pass(d)
    })
    assert.equal(g.corp.hand.length, hand)
    assert.equal((fresh ? b : a).zone, 'discard')
    assert.notEqual((fresh ? a : b).zone, 'discard')
  }
})

test('Cultivate lets the Corp put the three remaining cards back in either order', () => {
  for (const reverse of [true, false]) {
    const g = fixture()
    const originals = g.corp.deck.slice(0, 5)
    const [a, b, ...rest] = originals
    const order = reverse ? rest.reverse() : rest
    exercise(g.play(add(g, 'cultivate')), d => pick(d, a, b, ...order))
    assert.equal(a.zone, 'discard')
    assert.equal(b.zone, 'hand')
    assert.deepEqual(g.corp.deck.slice(0, 3), order)
  }
})

for (const id of ['salems_hospitality', 'targeted_marketing', 'complete_image', 'ark_lockdown', 'reclamation_order']) {
  test(id + ' can publicly name a Corp identity absent from both decks', () => {
    const g = prepared()
    const card = add(g, 'sure_gamble'), heap = add(g, 'sure_gamble', 'discard')
    const archive = add(g, 'hedge_fund', 'discard')
    const grip = g.runner.hand.length
    let named = false
    exercise(g.play(add(g, id)), d => {
      if (!d.options.some(o => o.cardPick)) return pass(d)
      if (id === 'reclamation_order') assert.ok(!d.options.some(o => o.id === id || o.mode === 'decline'))
      named = true
      return d.options.findIndex(o => o.id === 'earth_station_sea_headquarters')
    })
    assert.ok(named)
    assert.equal(g.runner.hand.length, grip - Number(id === 'complete_image'))
    assert.ok(g.runner.discard.includes(heap))
    assert.equal(archive.zone, 'discard')
    if (id === 'targeted_marketing') {
      const credits = g.corp.credits
      g.active = 'runner'
      exercise(g.play(card))
      assert.equal(g.corp.credits, credits)
    }
  })
}

test('Complete Image names from the announced public pool even if the named card is absent', () => {
  for (const format of ['standard', 'open', 'unlimited']) {
    const g = prepared()
    Object.defineProperty(g, 'publicFormat', { value: format })
    const grip = g.runner.hand.length
    exercise(g.play(add(g, 'complete_image')), d => {
      if (d.prompt !== 'Name a card') return pass(d)
      assert.equal(d.options.some(o => o.id === 'bellona'), format !== 'standard')
      assert.equal(d.options.some(o => o.id === 'emp_device'), format === 'unlimited')
      return d.options.findIndex(o => o.id === 'hedge_fund')
    })
    assert.equal(g.runner.hand.length, grip - 1)
    assert.equal(g.corp.clicks, 0)
  }
})

test('Game Over can name Identity but cannot trash the identity hosted by DJ Fenris', () => {
  const g = prepared()
  const fenris = install(g, 'dj_fenris')
  const [guest] = g.hosted(fenris)
  assert.ok(guest)
  const op = add(g, 'game_over')
  exercise(g.play(op), d => d.side === 'corp' ? d.options.findIndex(o => o.mode === 'identity') : pass(d))
  assert.equal(g.corp.badPub, 1)
  assert.equal(fenris.zone, 'installed')
  assert.ok(g.hosted(fenris).includes(guest))
  assert.equal(g.runner.identity.zone, 'identity')
})
