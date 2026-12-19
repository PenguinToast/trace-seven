import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, board, exercise, install, live, pass, pick, run, scored, use, yes } from '../rulings/legacyBoardHelpers.ts'
import type { Decision } from '../../engine/api.ts'

// Decline optional steps. If a mandatory follow-up opens, finish resolving
// it so the assertions below can check the actual cards and counters.
function refuse(d: Decision) {
  const i = d.options.findIndex(o => o.answer === false || o.mode === 'decline' ||
    /^(Decline|No|Done|Skip search|0)$/.test(o.label))
  return i < 0 ? pass(d) : i
}

for (const id of [
  'accelerated_beta_test', 'architect_deployment_test', 'bacterial_programming',
  'director_haas_pet_project', 'eminent_domain', 'graft', 'hybrid_release',
  'kingmaking', 'let_them_dream', 'license_acquisition', 'longevity_serum', 'post_truth_dividend',
  'reeducation', 'regenesis', 'remote_enforcement', 'successful_field_test', 'superconducting_hub',
]) {
  test(id + ' can leave the cards in HQ, R&D and Archives unclaimed when scored', () => {
    const g = board()
    g.active = 'corp'
    const p = agenda(g, id)
    add(g, 'hostile_takeover')
    add(g, 'pad_campaign')
    add(g, 'palisade', 'discard')
    add(g, 'hostile_takeover', 'discard')
    const knownTop = add(g, 'ice_wall', 'deck').uid
    add(g, 'diesel')
    const rd = new Set(g.corp.deck), hq = [...g.corp.hand], archives = [...g.corp.discard]
    let choices = 0
    exercise(g.score(p), d => {
      choices++
      return refuse(d)
    })
    assert.ok(choices)
    assert.deepEqual(g.corp.scored, [p])
    assert.deepEqual(g.corp.hand, hq)
    assert.deepEqual(g.corp.discard, archives)
    assert.deepEqual(new Set(g.corp.deck), rd)
    // Inspecting and returning even the same seven cards changes their
    // identities. Declining Bacterial Programming preserves the known top.
    if (id === 'bacterial_programming') assert.equal(g.corp.deck[0].uid, knownTop)
    assert.equal(g.installed('corp').length, 0)
    assert.equal(g.runner.hand.length, 1)
    assert.equal(g.corp.credits, 30)
  })
}

for (const id of ['above_the_law', 'bifrost_array', 'elivagar_bifurcation', 'genetic_resequencing',
  'helium_3_deposit', 'kimberlite_field', 'mandatory_seed_replacement', 'next_wave_2',
  'priority_requisition', 'research_grant', 'send_a_message', 'cyberdex_sandbox', 'salvo_testing']) {
  test(id + ' can decline its optional effect even with cards eligible on the board', () => {
    const g = board(), p = agenda(g, id)
    const target = install(g, 'research_grant', 'new')
    const wall = install(g, 'ice_wall', 'hq')
    const bronze = live(g, 'next_bronze', 'rd')
    const contact = install(g, 'kati_jones')
    const virus = install(g, 'datasucker')
    const prior = scored(g, 'hostile_takeover')
    virus.counters.virus = 2
    bronze.counters.power = 1
    add(g, 'diesel')
    let choices = 0
    exercise(g.score(p), d => {
      choices++
      return refuse(d)
    })
    assert.ok(choices)
    assert.equal(target.zone, 'installed')
    assert.ok(!wall.rezzed && bronze.rezzed)
    assert.equal(wall.server, 'hq')
    assert.equal(bronze.server, 'rd')
    assert.equal(bronze.counters.power, 1)
    assert.equal(virus.counters.virus, 2)
    assert.ok(g.rig.includes(contact))
    assert.ok(g.corp.scored.includes(p))
    assert.equal(prior.counters.agenda, 0)
    assert.equal(g.corp.credits, 30)
    assert.equal(g.runner.core, 0)
  })
}

for (const id of ['brain_rewiring', 'broad_daylight', 'clone_retirement', 'illicit_sales',
  'meteor_mining', 'posted_bounty', 'profiteering', 'veterans_program']) {
  test(id + ' can decline the optional cost or benefit and retain any unconditional reward', () => {
    const g = board(), p = agenda(g, id)
    g.corp.badPub = 1
    g.runner.tags = 2
    const card = add(g, 'diesel')
    let choices = 0
    exercise(g.score(p), d => {
      choices++
      return id === 'brain_rewiring' ? pick(d, 'Decline') : refuse(d)
    })
    assert.ok(choices)
    assert.deepEqual(g.runner.hand, [card])
    assert.equal(g.runner.tags, 2)
    assert.equal(g.corp.badPub, 1)
    assert.equal(g.corp.credits, id === 'illicit_sales' ? 33 : 30)
    assert.equal(p.counters.agenda || 0, id === 'broad_daylight' ? 1 : 0)
    assert.ok(g.corp.scored.includes(p))
  })
}

for (const id of ['eminent_domain', 'remote_enforcement']) {
  test(id + ' distinguishes skipping the optional search from finding no eligible card', () => {
    for (const accept of [false, true]) {
      const g = board(), p = agenda(g, id)
      const target = add(g, 'palisade', 'deck'), uid = target.uid
      exercise(g.score(p), d => {
        if (!accept) return refuse(d)
        if (d.options.some(o => o.answer)) return yes(d)
        return pick(d, 'Shuffle only', 'New remote')
      })
      assert.ok(g.corp.deck.includes(target))
      assert.equal(target.uid !== uid, accept)
      assert.equal(g.corp.credits, 30)
    }
  })
}

test('Remote Enforcement shows the install fee and can pay Archer’s additional rez cost', () => {
  const g = board(), p = agenda(g, 'remote_enforcement')
  const inner = install(g, 'ice_wall', 'new'), t = add(g, 'archer', 'deck')
  exercise(g.score(p), d => {
    const site = d.options.find(o => o.server === inner.server)
    if (site) {
      assert.equal(site.installCost, 1)
      return d.options.indexOf(site)
    }
    if (d.options.some(o => o.card === t.uid)) return pick(d, t)
    if (d.options.some(o => o.card === p.uid)) return pick(d, p)
    return yes(d)
  })
  assert.ok(t.rezzed && t.server === inner.server)
  assert.equal(g.corp.credits, 29)
  assert.ok(!g.corp.scored.includes(p))
})

test('Remote Enforcement may still shuffle a deck containing no ice', () => {
  const g = board(), first = g.corp.deck[0], uid = first.uid
  exercise(g.score(agenda(g, 'remote_enforcement')), d => pick(d, 'Shuffle only'))
  assert.notEqual(first.uid, uid)
  assert.ok(g.corp.deck.includes(first))
  assert.equal(g.installed('corp').length, 0)
})

test('Let Them Dream searches each central, with either destination, shuffling only R&D', () => {
  for (const [name, zone] of [['HQ', 'hand'], ['R&D', 'deck'], ['Archives', 'discard']] as const) {
    for (const bottom of [false, true]) {
      const g = board(), p = agenda(g, 'let_them_dream')
      const witness = g.corp.deck[0], uid = witness.uid
      const t = add(g, 'hostile_takeover', zone)
      exercise(g.score(p), d => {
        if (d.options.some(o => o.card === t.uid)) {
          assert.equal(d.options.some(o => o.mode === 'decline'), zone === 'deck')
          return pick(d, t)
        }
        if (d.focus === t) return d.options.findIndex(o => o.mode === (bottom ? 'bottom' : 'hq'))
        return pick(d, name)
      })
      assert.equal(witness.uid !== uid, zone === 'deck')
      assert.equal(g.corp.deck.at(-1) === t, bottom)
      assert.equal(g.corp.hand.includes(t), !bottom)
      assert.ok(g.project('runner').log.some(line => line.includes('reveals Hostile Takeover')))
    }
  }
})

test('A Corp can fail to find an agenda for Let Them Dream even with one in R&D', () => {
  const g = board(), target = add(g, 'hostile_takeover', 'deck'), uid = target.uid
  exercise(g.score(agenda(g, 'let_them_dream')), d => pick(d, 'R&D', 'Shuffle only'))
  assert.notEqual(target.uid, uid)
  assert.ok(g.corp.deck.includes(target))
  assert.ok(!g.project('runner').log.some(line => line.includes('Hostile Takeover')))
})

test('Declining to install after looking with Accelerated Beta Test trashes the entire inspected batch', () => {
  const g = board(), p = agenda(g, 'accelerated_beta_test')
  add(g, 'ice_wall', 'deck')
  add(g, 'enigma', 'deck')
  const top = g.corp.deck.slice(0, 3)
  exercise(g.score(p), d => d.options.some(o => o.answer) ? yes(d) : refuse(d))
  assert.deepEqual(new Set(g.corp.discard), new Set(top))
  assert.equal(g.installed('corp').length, 0)
})

test('Profiteering and Veterans Program let the Corp take or remove partial bad publicity', () => {
  for (const n of [1, 2]) {
    const g = board()
    exercise(g.score(agenda(g, 'profiteering')), d => pick(d, String(n)))
    assert.equal(g.corp.badPub, n)
    assert.equal(g.corp.credits, 30 + 5 * n)
    exercise(g.score(agenda(g, 'veterans_program')), d => pick(d, '1'))
    assert.equal(g.corp.badPub, n - 1)
  }
})

test('Kingmaking can draw fewer cards and leave an eligible agenda in HQ', () => {
  for (const n of [1, 2]) {
    const g = board(), t = add(g, 'hostile_takeover', 'deck')
    exercise(g.score(agenda(g, 'kingmaking')), d => d.options.some(o => o.card === t.uid) ? refuse(d) : pick(d, String(n)))
    assert.equal(g.corp.hand.length, n)
    assert.ok(g.corp.hand.includes(t))
    assert.equal(g.corp.scored.length, 1)
  }
})

test('Helium-3 and Award Bait place the chosen number of counters, including zero', () => {
  for (const amount of [0, 1]) {
    const g = board(), target = install(g, 'ice_wall', 'rd')
    const source = live(g, 'cold_site_server', 'hq')
    source.counters.power = 1
    exercise(g.score(agenda(g, 'helium_3_deposit')), d => pick(d, source, String(amount)))
    assert.equal(source.counters.power, 1 + amount)
    exercise(g.access(add(g, 'award_bait', 'deck')), d => pick(d, target, String(amount)))
    assert.equal(target.counters.advancement || 0, amount)
  }
})

test('Unorthodox Predictions protects only the chosen subtype', () => {
  for (const subtype of ['code gate', 'sentry', 'barrier']) {
    const g = board(), ice = ['enigma', 'neural_katana', 'ice_wall'].map(id => live(g, id, 'rd'))
    exercise(g.score(agenda(g, 'unorthodox_predictions')), d => pick(d, new RegExp(subtype, 'i')))
    for (const t of ice) assert.equal(!!g.mod('preventBreak', t), g.subtype(t, subtype))
  }
})

test('Voting Machine can save a counter, or spend one for Mark Yale even with no clicks to lose', () => {
  for (const clicks of [0, 4]) {
    const g = board(), p = scored(g, 'voting_machine_initiative', 3)
    live(g, 'mark_yale')
    g.runner.clicks = clicks
    exercise(g.emit('turnStart'), refuse)
    assert.equal(p.counters.agenda, 3)
    assert.equal(g.corp.credits, 30)
    assert.equal(g.runner.clicks, clicks)
    g.serial++
    exercise(g.emit('turnStart'), yes)
    assert.equal(p.counters.agenda, 2)
    assert.equal(g.corp.credits, 31)
    assert.equal(g.runner.clicks, Math.max(0, clicks - 1))
  }
})

test('Each dividend agenda can bank its counter instead of using an available target', () => {
  for (const id of ['embedded_reporting', 'off_the_books', 'project_ingatan', 'sericulture_expansion']) {
    const g = board(), p = scored(g, id, 1)
    g.active = 'corp'
    const a = add(g, 'pad_campaign', 'discard'), t = install(g, 'ice_wall', 'hq')
    const uid = g.corp.deck[0].uid
    let offered = false
    exercise(g.emit('turnEnd'), d => { offered = true; return refuse(d) })
    assert.ok(offered, id)
    assert.equal(p.counters.agenda, 1)
    assert.equal(g.corp.deck[0].uid, uid)
    assert.equal(a.zone, 'discard')
    assert.equal(t.counters.advancement || 0, 0)
    assert.equal(g.corp.credits, 30)
  }
})

test('Embedded Reporting can spend the dividend to shuffle without revealing an operation', () => {
  const g = board(), p = scored(g, 'embedded_reporting', 1)
  const first = g.corp.deck[0], uid = first.uid
  g.active = 'corp'
  exercise(g.emit('turnEnd'), d => d.options.some(o => o.answer) ? yes(d) : refuse(d))
  assert.equal(p.counters.agenda, 0)
  assert.notEqual(first.uid, uid)
  assert.ok(!g.project('runner').log.some(line => line.includes('reveals Hedge Fund')))
})

test('Divested Trust and the Basalt Spire can leave a stolen agenda and Archives untouched', () => {
  for (const id of ['divested_trust', 'the_basalt_spire']) {
    const g = board(), archived = add(g, 'ice_wall', 'discard')
    const own = scored(g, id === 'divested_trust' ? id : 'hostile_takeover')
    const target = add(g, id === 'divested_trust' ? 'hostile_takeover' : id)
    let seen = false
    exercise(g.access(target), d => {
      if (d.side === 'corp') { seen = true; return refuse(d) }
      return pass(d)
    })
    assert.ok(seen)
    assert.ok(g.runner.scored.includes(target))
    assert.ok(g.corp.scored.includes(own))
    assert.equal(archived.zone, 'discard')
    assert.equal(g.corp.credits, 30)
  }
})

test('Hades Fragment may leave a privately eligible card in Archives', () => {
  const g = board(), archived = add(g, 'ice_wall', 'discard')
  scored(g, 'hades_fragment')
  g.active = 'corp'
  exercise(g.emit('turnStart'), refuse)
  assert.equal(archived.zone, 'discard')
  assert.ok(!g.project('runner').log.some(line => line.includes('Ice Wall')))
})

test('Stoke the Embers installed from Archives may remain secret without gaining the bonus', () => {
  const g = board(), p = add(g, 'stoke_the_embers', 'discard')
  exercise(g.install(p, 'new'), refuse)
  assert.equal(p.zone, 'installed')
  assert.equal(p.counters.advancement || 0, 0)
  assert.equal(g.corp.credits, 30)
  assert.ok(!g.project('runner').log.some(line => line.includes('Stoke the Embers')))
})

test('Lightning Laboratory can reserve its counter, or spend it to derez two without rezzing any', () => {
  for (const spend of [false, true]) {
    const g = board(), p = scored(g, 'lightning_laboratory', 1)
    const target = install(g, 'palisade', 'rd')
    const first = live(g, 'ice_wall', 'rd'), second = live(g, 'enigma', 'rd')
    const saved = live(g, 'tollbooth', 'rd')
    run(g)
    exercise(g.emit('runStart'), d => spend && d.options.some(o => o.answer) ? yes(d) : refuse(d))
    assert.equal(p.counters.agenda, +!spend)
    assert.ok(!target.rezzed)
    g.run = undefined
    exercise(g.emit('turnEnd'), d => pick(d, first, second))
    assert.equal(first.rezzed, !spend)
    assert.equal(second.rezzed, !spend)
    assert.ok(saved.rezzed)
  }
})

test('The Runner may jack out after a Yagi-Uda swap if Labyrinthine Servers saves its power counter', () => {
  const g = board(), p = scored(g, 'project_yagi_uda', 1), lock = scored(g, 'labyrinthine_servers')
  lock.counters.power = 2
  const wall = install(g, 'ice_wall', 'rd'), next = add(g, 'enigma')
  const r = run(g)
  r.ice = wall
  use(g, p, d => d.side === 'runner' ? yes(d) : d.focus === lock ? refuse(d) : pick(d, wall, next))
  assert.equal(next.server, 'rd')
  assert.ok(g.corp.hand.includes(wall))
  assert.equal(p.counters.agenda, 0)
  assert.equal(lock.counters.power, 2)
  assert.ok(r.ended)
})

test('Sisyphus Protocol may decline or pay with HQ even when the credit option is also available', () => {
  for (const accept of [false, true]) {
    const g = board(), card = add(g, 'ice_wall')
    scored(g, 'sisyphus_protocol')
    const ice = live(g, 'pop_up_window', 'rd')
    const r = run(g)
    r.ice = ice
    r.phase = 'movement'
    exercise(g.emit('passIce', ice), d => {
      if (d.options.some(o => o.label.includes('Trash 1 card from HQ'))) return accept ? pick(d, /Trash 1/) : refuse(d)
      return d.options.some(o => o.card === card.uid) ? pick(d, card) : pass(d)
    })
    assert.equal(g.corp.credits, 30 + Number(accept))
    assert.equal(card.zone, accept ? 'discard' : 'hand')
    assert.equal(g.flags.encounters || 0, Number(accept))
  }
})

test('Standoff pays only if the Runner declines first, not if the Corp declines to repeat', () => {
  for (const declineFirst of [false, true]) {
    const g = board(), target = install(g, 'corroder'), wall = install(g, 'ice_wall', 'hq')
    exercise(g.score(agenda(g, 'standoff')), d => declineFirst || d.side === 'corp' ? refuse(d) : pick(d, target))
    assert.equal(target.zone, declineFirst ? 'installed' : 'discard')
    assert.equal(wall.zone, 'installed')
    assert.equal(g.corp.credits, declineFirst ? 35 : 30)
    assert.equal(g.corp.hand.length, Number(declineFirst))
  }
})

test('Advanced Concept Hopper and Stegodon can decline at run start without affecting the encounter', () => {
  for (const id of ['advanced_concept_hopper', 'stegodon_mk_iv']) {
    const g = board(), p = scored(g, id)
    const target = live(g, 'ice_wall', 'archives')
    exercise(g.makeRun('rd'), d => d.focus === p ? refuse(d) : pass(d))
    assert.ok(target.rezzed)
    assert.equal(g.corp.hand.length, 0)
    assert.equal(g.corp.credits, 30)
    assert.ok(g.flags['success:rd'])
  }
})

test('Declining Better Citizen on the first event cannot postpone the trigger until a breaker install', () => {
  const g = board(), p = scored(g, 'better_citizen_program')
  exercise(g.play(add(g, 'the_makers_eye')), d => d.focus === p ? refuse(d) : pass(d))
  exercise(g.install(add(g, 'corroder')), d => { assert.notEqual(d.focus, p); return pass(d) })
  assert.equal(g.runner.tags, 0)
})

test('The Corp can decline to place extra advancements or install on advancement', () => {
  for (const id of ['new_construction', 'hollywood_renovation', 'puppet_master', 'award_bait']) {
    const g = board(), target = install(g, 'ice_wall', 'hq'), hq = add(g, 'pad_campaign')
    const p = id === 'puppet_master' ? scored(g, id) : install(g, id, 'new')
    if (id === 'puppet_master') exercise(g.emit('success'), refuse)
    else if (id === 'award_bait') exercise(g.access(p), d => d.side === 'corp' ? refuse(d) : pass(d))
    else exercise(g.emit('advance', p), refuse)
    assert.ok(g.corp.hand.includes(hq))
    assert.equal(target.counters.advancement || 0, 0)
  }
})

test('Mandatory Seed Replacement can cancel a pending swap and move a different pair', () => {
  const g = board(), a = install(g, 'ice_wall', 'rd'), b = live(g, 'palisade', 'hq')
  const c = live(g, 'tollbooth', 'archives')
  const choices = [a, 'Decline', b, c, 'Done']
  exercise(g.score(agenda(g, 'mandatory_seed_replacement')), d => pick(d, choices.shift()!))
  assert.deepEqual([a.server, b.server, c.server], ['rd', 'archives', 'hq'])
  assert.ok(!a.rezzed && b.rezzed && c.rezzed)
  assert.equal(choices.length, 0)
})

test('Timely Public Release can insert from HQ between two ice or outside them at no cost', () => {
  for (const position of [2, 3]) {
    const g = board(), a = install(g, 'ice_wall', 'hq'), b = live(g, 'palisade', 'hq')
    const target = add(g, 'tollbooth'), p = scored(g, 'timely_public_release', 1)
    const archived = add(g, 'enigma', 'discard')
    g.corp.credits = 0
    use(g, p, d => pick(d, target, new RegExp('HQ.*position ' + position), 'Decline'))
    assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, position === 2 ? [a, target, b] : [a, b, target])
    assert.ok(g.corp.discard.includes(archived))
    assert.equal(p.counters.agenda || 0, 0)
    assert.equal(g.corp.credits, 0)
  }
})

test('Armored Servers lets the Runner choose which grip card to give up to jack out', () => {
  const g = board(), p = scored(g, 'armored_servers', 1)
  const paid = add(g, 'diesel'), saved = add(g, 'corroder')
  const r = run(g)
  use(g, p)
  exercise(g.jackOut(), d => pick(d, paid))
  assert.ok(r.ended)
  assert.deepEqual(g.runner.hand, [saved])
  assert.ok(g.runner.discard.includes(paid))
})

test('Dedicated Neural Net cannot claim a later HQ run after matching the first bid', () => {
  const g = board()
  scored(g, 'dedicated_neural_net')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  let bids = 0
  for (let i = 0; i < 2; i++) {
    exercise(g.makeRun('hq'), d => {
      assert.ok(!g.run?.flags.corpChoosesHQ)
      if (d.psiBid) { bids++; return pick(d, /^2/) }
      return pass(d)
    })
    assert.equal(bids, 2)
    assert.equal(g.runner.credits, 28)
    assert.equal(g.corp.credits, 28)
  }
})

test('Declining Brain Rewiring does not draw; choosing zero draws without returning a card', () => {
  for (const pay of [false, true]) {
    const g = board(), old = add(g, 'diesel'), drawn = add(g, 'sure_gamble', 'deck')
    exercise(g.score(agenda(g, 'brain_rewiring')), d => pick(d, pay ? '0' : 'Decline'))
    assert.equal(g.corp.credits, 30)
    assert.equal(old.zone, 'hand')
    assert.equal(drawn.zone, pay ? 'hand' : 'deck')
  }
})

test('Declining all counters skips placement on eligible powered or advanceable cards', () => {
  const g = board(), armor = install(g, 'plascrete_carapace'), ice = install(g, 'ice_wall', 'hq')
  exercise(g.score(agenda(g, 'helium_3_deposit')), d => pick(d, 'Decline', '2'))
  assert.equal(armor.counters.power, 4)
  const bait = add(g, 'award_bait', 'deck')
  exercise(g.access(bait), d => pick(d, 'Decline', '2'))
  assert.equal(ice.counters.advancement || 0, 0)
  assert.ok(g.runner.scored.includes(bait))
})

test('Explode-a-palooza can be stolen without awarding the Corp credits', () => {
  const g = board(), p = add(g, 'explode_a_palooza', 'deck')
  exercise(g.access(p), d => d.side === 'corp' ? refuse(d) : pass(d))
  assert.ok(g.runner.scored.includes(p))
  assert.equal(g.corp.credits, 30)
})

test('Lotus Haze can move a rezzed region to a central or remote without another region', () => {
  for (const [destination, id] of [['Server 1', 'remote1'], ['Server 3', 'remote3'], ['Archives', 'archives']]) {
    const g = board(), p = scored(g, 'lotus_haze', 3)
    const grid = live(g, 'crisium_grid', 'hq')
    install(g, 'crisium_grid', 'rd')
    install(g, 'pad_campaign', 'new')
    install(g, 'la_costa_grid', 'new')
    install(g, 'nico_campaign', 'new')
    use(g, p, d => {
      assert.ok(d.options.every(o => o.label !== 'R&D' && o.label !== 'Server 2'))
      return pick(d, grid, destination)
    })
    assert.equal(grid.server, id)
    assert.ok(grid.rezzed)
    assert.equal(p.counters.agenda, 2)
  }
})

test('Next Big Thing can keep all four draws without returning anything', () => {
  const g = board(), p = scored(g, 'next_big_thing', 1)
  const expected = g.corp.deck.slice(0, 4)
  use(g, p, refuse)
  assert.equal(p.counters.agenda, 0)
  assert.equal(g.corp.clicks, 3)
  assert.deepEqual(g.corp.hand, expected)
})

test('Off the Books can reveal the same ice to take into HQ or install free outside another ice', () => {
  for (const place of [false, true]) {
    const g = board(), p = scored(g, 'off_the_books', 1)
    g.active = 'corp'
    const guard = live(g, 'architect', 'hq'), t = add(g, 'palisade', 'deck')
    g.corp.credits = 0
    exercise(g.emit('turnEnd'), d => {
      if (d.options.some(o => o.answer)) return d.focus !== t || place ? yes(d) : refuse(d)
      return pick(d, t, 'HQ')
    })
    assert.equal(t.zone, place ? 'installed' : 'hand')
    if (place) assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, [guard, t])
    assert.equal(g.corp.credits, 0)
    assert.equal(p.counters.agenda, 0)
    assert.ok(g.project('runner').log.some(line => line.includes('Palisade')))
  }
})

test('Aggressive Trendsetting trades a Runner click against one extra click next Corp turn', () => {
  for (const spend of [false, true]) {
    const g = board()
    scored(g, 'aggressive_trendsetting')
    const a = live(g, 'pad_campaign'), b = live(g, 'pad_campaign')
    exercise(g.trashMany([a], 'runner'), spend ? yes : refuse)
    exercise(g.trashMany([b], 'runner'))
    assert.equal(g.runner.clicks, spend ? 3 : 4)
    assert.equal(g.flags.nextClicks || 0, spend ? 0 : 1)
  }
})
