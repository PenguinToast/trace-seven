import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision, Piece } from '../../engine/api.ts'
import { reopen } from './restore.ts'
import { registry } from '../../registry.ts'
import {
  fixture,
  install,
  live,
  add,
  agenda,
  identity,
  step,
  start,
  run,
  exercise,
  pick,
  pass,
  use,
} from '../rulings/corpRulingsHelpers.ts'

// Refuse a legal Corp choice. Never fall through to the first option, which
// would silently accept some effects and decline others.
function refusal(d: Decision) {
  return d.options.findIndex(
    a => a.mode === 'decline' || a.mode === 'done' || a.label === 'No' || a.label === 'Decline' || a.label === '0',
  )
}
function decline(d: Decision) {
  const i = refusal(d)
  if (d.side !== 'corp' || d.options.length < 2 || i < 0)
    throw Error('Expected an optional Corp effect: ' + d.options.map(a => a.label).join(' / '))
  return i
}

// An accepted effect may need an install destination, a trace bid, or
// a mandatory target. Finish it so we can compare the resulting piles,
// credits and counters. When ordering R&D, choose the last card first.
function followUp(d: Decision) {
  const i = refusal(d)
  if (i >= 0) return i
  if (d.options.every(o => o.kind === 'select')) return d.options.length - 1
  return pick(d, /New remote/, d.side === 'corp' ? '1₡' : '0₡')
}

const ids = (pile: Piece[]) => pile.map(p => p.uid)

// These cards can change a pile, move a counter, or sacrifice another
// card. Leave a real target available for each kind of effect.
for (const id of [
  'api_s_keeper_isobel',
  'balanced_coverage',
  'c_i_fund',
  'charlotte_cacador',
  'clearinghouse',
  'clone_suffrage_movement',
  'cohort_guidance_program',
  'constellation_protocol',
  'corporate_town',
  'csr_campaign',
  'early_premiere',
  'executive_boot_camp',
  'federal_fundraising',
  'gaslight',
  'hearts_and_minds',
  'idiosyncresis',
  'kala_ghoda_real_tv',
  'kuwinda_k4h1u3',
  'luana_campos',
  'museum_of_history',
  'plutus',
  'rashida_jaheem',
  'reaper_function',
  'sensie_actors_union',
  'siu',
  'svyatogor_excavator',
  'tech_startup',
  'wall_to_wall',
  'warm_reception',
]) {
  test(id + ' can decline its start-of-turn effects and preserve both players’ cards and counters', () => {
    const g = fixture(),
      a = live(g, id),
      ice = live(g, 'ice_wall', 'rd')
    ice.counters.advancement = 1
    install(g, 'ice_wall', 'hq')
    install(g, 'project_junebug', 'new')
    install(g, 'daily_casts')
    add(g, 'hedge_fund', 'discard').faceup = false
    g.corp.badPub = 1
    g.corp.credits = 20
    if (['charlotte_cacador', 'clearinghouse', 'idiosyncresis'].includes(id)) a.counters.advancement = 2
    const state = () => ({
      credits: [g.corp.credits, g.runner.credits],
      badPub: g.corp.badPub,
      tags: g.runner.tags,
      damage: g.runner.core,
      hq: ids(g.corp.hand),
      rd: ids(g.corp.deck),
      archives: g.corp.discard.map(p => [p.uid, p.faceup]),
      grip: ids(g.runner.hand),
      stack: ids(g.runner.deck),
      rig: ids(g.rig),
      installed: g.installed('corp').map(p => [p.uid, p.rezzed, { ...p.counters }]),
    })
    const before = state()
    let offers = 0
    exercise(g.emit('turnStart'), d => {
      if (offers && (d.focus !== a || refusal(d) < 0)) return followUp(d)
      assert.equal(d.focus, a)
      offers++
      return decline(d)
    })
    assert.deepEqual(state(), before)
    // Each of these sources has two independent optional parts.
    assert.equal(offers, ['federal_fundraising', 'hearts_and_minds', 'warm_reception'].includes(id) ? 2 : 1)
    if (id === 'kala_ghoda_real_tv' || id === 'balanced_coverage')
      assert.ok(!g.project('corp').log.some(s => /^Top (of stack|card)/.test(s)))
  })
}

test('Declining Personalized Portal’s income still draws a card for the Runner', () => {
  const g = fixture(),
    top = g.runner.deck[0]
  live(g, 'personalized_portal')
  const before = g.corp.credits
  exercise(g.emit('turnStart'), decline)
  assert.equal(g.corp.credits, before)
  assert.equal(top.zone, 'hand')
  assert.equal(g.runner.hand.length, 6)
})

// Declining an access ability never removes the Runner's opportunity to
// trash the accessed card. The ambush may have been unrezzed the whole time.
for (const id of [
  'aggressive_secretary',
  'behold',
  'byte',
  'cerebral_overwriter',
  'edge_of_world',
  'ghost_branch',
  'neurostasis',
  'plan_b',
  'project_junebug',
  'shattered_remains',
  'snare',
  'space_camp',
  'toshiyuki_sakai',
]) {
  test(id + ' leaves the Runner able to trash it after the Corp declines on access', () => {
    const g = fixture(),
      p = install(g, id, 'new'),
      wall = install(g, 'ice_wall', p.server)
    const mimic = install(g, 'mimic'),
      computer = install(g, 'astrolabe'),
      agenda = add(g, 'hostile_takeover')
    if (!['behold', 'byte', 'edge_of_world', 'snare', 'space_camp'].includes(id)) p.counters.advancement = 2
    const corp = g.corp.credits,
      runner = g.runner.credits,
      grip = ids(g.runner.hand),
      hq = ids(g.corp.hand)
    let declined = false
    exercise(g.access(p), d => {
      if (d.side === 'corp') {
        if (declined) return followUp(d)
        declined = true
        return decline(d)
      }
      assert.ok(declined)
      return pick(d, /^Trash/)
    })
    assert.equal(p.zone, 'discard')
    assert.ok(g.corp.discard.includes(p))
    assert.equal(g.corp.credits, corp)
    assert.equal(g.runner.credits, runner - p.card.trash!)
    assert.equal(g.runner.tags + g.runner.core, 0)
    assert.deepEqual(ids(g.runner.hand), grip)
    assert.deepEqual(ids(g.corp.hand), hq)
    assert.equal(agenda.zone, 'hand')
    assert.ok(!wall.counters.advancement)
    assert.ok(g.rig.includes(mimic) && g.rig.includes(computer))
  })
}

for (const id of ['calvin_b4l3y', 'marilyn_campaign', 'nanoetching_matrix', 'vaporframe_fabricator']) {
  test(id + ' can be trashed on access without taking the optional Corp benefit', () => {
    const g = fixture(),
      a = live(g, id),
      card = add(g, 'ice_wall')
    const before = g.corp.credits,
      hq = ids(g.corp.hand),
      rd = ids(g.corp.deck)
    let declined = false
    exercise(g.access(a), d => {
      if (d.side === 'runner') return pick(d, /^Trash/)
      if (declined) return followUp(d)
      declined = true
      return decline(d)
    })
    assert.ok(declined)
    assert.equal(a.zone, 'discard')
    assert.equal(g.corp.credits, before)
    assert.equal(card.zone, 'hand')
    assert.deepEqual(ids(g.corp.hand), hq)
    assert.deepEqual(ids(g.corp.deck), rd)
  })
}

for (const id of ['amani_senai', 'team_sponsorship', 'the_powers_that_be', 'vera_ivanovna_shuyskaya']) {
  test(id + ' can decline its agenda reaction without losing the agenda', () => {
    const g = fixture(),
      p = live(g, id),
      atlas = agenda(g, 'project_atlas')
    const spare = add(g, 'ice_wall', 'discard'),
      program = install(g, 'mimic')
    const grip = ids(g.runner.hand),
      hq = ids(g.corp.hand)
    let declined = false
    exercise(g.score(atlas), d => {
      if (declined) return followUp(d)
      if (d.focus !== p) return pass(d)
      declined = true
      return decline(d)
    })
    assert.ok(declined)
    assert.equal(g.corp.points, 2)
    assert.deepEqual(ids(g.runner.hand), grip)
    assert.equal(program.zone, 'installed')
    assert.deepEqual(ids(g.corp.hand), hq)
    assert.equal(spare.zone, 'discard')
  })
}

test('Anson may leave all counters where they are when ice is rezzed', () => {
  const g = fixture(),
    anson = live(g, 'anson_rose'),
    ice = install(g, 'ice_wall', 'rd')
  anson.counters.advancement = 3
  exercise(g.rez(ice), decline)
  assert.equal(anson.counters.advancement, 3)
  assert.equal(ice.counters.advancement || 0, 0)
  assert.ok(ice.rezzed)
})

test('City Surveillance lets the Runner buy off the tag or keep their credit', () => {
  for (const avoid of [false, true]) {
    const g = fixture()
    live(g, 'city_surveillance')
    g.active = 'runner'
    g.runner.credits = 1
    exercise(g.emit('turnStart'), d => pick(d, avoid ? /^Pay/ : /^Take/))
    assert.equal(g.runner.tags, avoid ? 0 : 1)
    assert.equal(g.runner.credits, avoid ? 0 : 1)
  }
})

test('Humanoid Resources can stop after its payout, with the installs and operation separately optional', () => {
  const g = fixture(),
    card = live(g, 'humanoid_resources'),
    op = add(g, 'hedge_fund'),
    asset = add(g, 'pad_campaign')
  g.corp.clicks = 3
  const before = g.corp.credits,
    draw = g.corp.deck.slice(0, 3)
  let offers = 0
  use(g, card, d => {
    if (offers && refusal(d) < 0) return followUp(d)
    offers++
    return decline(d)
  })
  assert.equal(card.zone, 'discard')
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, before + 4)
  assert.ok([...draw, op, asset].every(p => g.corp.hand.includes(p)))
  assert.equal(offers, 2)
})

test('JK can go to HQ and pay out without installing a card', () => {
  const g = fixture(),
    card = live(g, 'janaina_jk_dumont_kindelan')
  g.corp.clicks = 3
  const before = g.corp.credits
  exercise(g.emit('turnStart'))
  use(g, card, decline)
  assert.equal(card.zone, 'hand')
  assert.equal(g.corp.clicks, 2)
  assert.equal(g.corp.credits, before + 3)
  assert.equal(g.installed('corp').length, 0)
})

test('Declining Prāna Condenser or Reconstruction Contract allows all damage and adds no counters', () => {
  for (const id of ['prana_condenser', 'reconstruction_contract']) {
    const g = fixture(),
      p = live(g, id),
      before = g.corp.credits
    exercise(g.damage(2, id === 'prana_condenser' ? 'net' : 'meat'), decline)
    assert.equal(g.runner.hand.length, 3)
    assert.equal(g.corp.credits, before)
    assert.equal((p.counters.advancement || 0) + (p.counters.power || 0), 0)
  }
})

test('Phật still deals 1 damage when the Corp leaves both counters in place', () => {
  const g = fixture(),
    p = live(g, 'phat_gioan_baotixita'),
    atlas = agenda(g, 'project_atlas')
  p.counters.power = 2
  exercise(g.score(atlas), d => (d.focus === p ? decline(d) : pass(d)))
  assert.equal(g.runner.hand.length, 4)
  assert.equal(p.counters.power, 2)
  exercise(g.access(add(g, 'offworld_office', 'deck')))
  assert.equal(g.runner.hand.length, 4)
  assert.equal(p.counters.power, 2)
})

test('Declining Political Dealings keeps the newly drawn agenda private', () => {
  const g = fixture()
  start(g)
  live(g, 'political_dealings')
  const card = add(g, 'hostile_takeover', 'deck')
  let offered = false
  exercise(g.draw('corp', 1), d => {
    if (offered) return followUp(d)
    offered = true
    return decline(d)
  })
  assert.equal(card.zone, 'hand')
  assert.ok(!g.project('runner').log.some(line => line.includes(card.card.title)))
  assert.ok(offered)
})

test('Raman can keep a new operation and save the click and swap for a later draw that turn', () => {
  const g = fixture()
  start(g)
  live(g, 'raman_rai')
  const archived = add(g, 'product_recall', 'discard'),
    first = add(g, 'hedge_fund', 'deck')
  exercise(g.draw('corp', 1), decline)
  assert.equal(archived.zone, 'discard')
  assert.equal(first.zone, 'hand')
  assert.equal(g.corp.clicks, 3)
  const second = add(g, 'hedge_fund', 'deck')
  exercise(g.draw('corp', 1), d => pick(d, archived))
  assert.equal(archived.zone, 'hand')
  assert.equal(second.zone, 'discard')
  assert.equal(g.corp.clicks, 2)
})

test('Declining Technoco income never discounts the Runner install', () => {
  const g = fixture(),
    p = add(g, 'corroder')
  live(g, 'technoco')
  const before = g.corp.credits,
    runner = g.runner.credits
  exercise(g.install(p), decline)
  assert.equal(g.corp.credits, before)
  assert.equal(g.runner.credits, runner - p.card.cost! - 1)
  assert.equal(p.zone, 'installed')
})

test('Net Analytics can decline the draw after the Runner removes a tag', () => {
  const g = fixture()
  live(g, 'net_analytics')
  g.runner.tags = 1
  const top = g.corp.deck[0]
  exercise(g.removeTags(1), decline)
  assert.equal(g.runner.tags, 0)
  assert.equal(top.zone, 'deck')
})

test('Roughneck pays its full income even if the Corp keeps its bad publicity', () => {
  const g = fixture(),
    p = live(g, 'roughneck_repair_squad'),
    before = g.corp.credits
  g.corp.badPub = 1
  g.corp.clicks = 3
  use(g, p, decline)
  assert.equal(g.corp.credits, before + 6)
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.badPub, 1)
})

test('NÁSX can leave all the proceeds of an operation in the credit pool', () => {
  const g = fixture(),
    p = live(g, 'nasx'),
    before = g.corp.credits
  exercise(g.play(add(g, 'hedge_fund')), decline)
  assert.equal(g.corp.credits, before + 4)
  assert.ok(!p.counters.power)
})

test('Zaibatsu can decline to rez on exposure, or stay rezzed and decline to prevent it', () => {
  for (const ready of [true, false]) {
    const g = fixture(),
      p = install(g, 'zaibatsu_loyalty', 'new'),
      trap = install(g, 'project_junebug', 'new')
    if (ready) exercise(g.rez(p))
    const before = g.corp.credits
    exercise(g.emit('beforeExpose', trap), decline)
    assert.equal(!!p.rezzed, ready)
    assert.equal(p.zone, 'installed')
    assert.equal(g.corp.credits, before)
    assert.ok(!trap.marks.preventExpose)
  }
})

for (const [id, clicks, credits, trashes] of [
  ['gaslight', 0, 0, true],
  ['tech_startup', 0, 0, true],
  ['executive_boot_camp', 0, 1, true],
  ['executive_search_firm', 1, 0, false],
  ['levy_university', 1, 1, false],
  ['lily_lockwell', 1, 0, false],
  ['mumbad_city_hall', 1, 0, false],
  ['shannon_claire', 0, 0, true],
] as const) {
  test(id + ' may find nothing when searching R&D but still pays and shuffles', () => {
    const g = fixture(),
      p = live(g, id)
    g.runner.tags = 1
    g.corp.credits = 20
    g.corp.clicks = 3
    add(g, 'director_haas', 'deck')
    add(g, 'mumba_temple', 'deck')
    const deck = g.corp.deck.map(p => p.id),
      hand = ids(g.corp.hand)
    const publicBefore = g.project('runner').log.length
    let shuffled = false
    const answer = (d: Decision) => {
      const i = d.options.findIndex(a => a.label === 'Shuffle only')
      if (i === -1) return pick(d, 'Yes', 'R&D')
      assert.ok(d.options.some(a => a.kind === 'select'))
      shuffled = true
      return i
    }
    if (id === 'gaslight' || id === 'tech_startup') exercise(g.emit('turnStart'), answer)
    else use(g, p, answer, id === 'shannon_claire' ? 1 : 0)
    if (id === 'shannon_claire' || id === 'lily_lockwell') {
      const publicAfter = g.project('runner').log.slice(publicBefore)
      const type = id === 'shannon_claire' ? 'agenda' : 'operation'
      assert.ok(!g.corp.deck.some(q => q.card.type === type && publicAfter.some(line => line.includes(q.card.title))))
    }
    assert.equal(p.zone, trashes ? 'discard' : 'installed')
    assert.equal(g.corp.credits, 20 - credits)
    assert.equal(g.corp.clicks, 3 - clicks)
    assert.equal(g.runner.tags, id === 'lily_lockwell' ? 0 : 1)
    assert.deepEqual(ids(g.corp.hand), hand)
    assert.deepEqual(g.corp.deck.map(p => p.id).sort(), deck.slice().sort())
    assert.notDeepEqual(
      g.corp.deck.map(p => p.id),
      deck,
    )
    assert.ok(shuffled)
  })
}

for (const id of ['jackson_howard', 'spin_doctor', 'moon_pool']) {
  test(id + ' can remove itself without returning a card from Archives', () => {
    const g = fixture(),
      a = live(g, id),
      agenda = add(g, 'hostile_takeover', 'discard')
    agenda.faceup = false
    const deck = g.corp.deck.map(p => p.id),
      hq = ids(g.corp.hand)
    g.corp.clicks = 1
    use(g, a, decline, id === 'jackson_howard' ? 1 : 0)
    assert.equal(a.zone, 'other')
    assert.equal(agenda.zone, 'discard')
    assert.ok(!agenda.faceup)
    assert.deepEqual(ids(g.corp.hand), hq)
    assert.deepEqual(g.corp.deck.map(p => p.id).sort(), deck.slice().sort())
    assert.notDeepEqual(
      g.corp.deck.map(p => p.id),
      deck,
    )
  })
}

test('Quarantine can stop after one discounted rez without undoing the forfeit', () => {
  const g = fixture(),
    p = live(g, 'quarantine_system')
  const a = add(g, 'hostile_takeover'),
    first = install(g, 'eli_1_0', 'rd'),
    second = install(g, 'ice_wall', 'hq')
  g.addToScore(a, 'corp')
  const before = g.corp.credits
  use(g, p, d => pick(d, a, first, 'Decline'))
  assert.ok(!g.corp.scored.includes(a))
  assert.ok(first.rezzed)
  assert.ok(!second.rezzed)
  assert.equal(g.corp.credits, before - 1)
})

test('With both Plutus costs available, the Corp may keep the agenda and reveal three HQ cards', () => {
  const g = fixture(),
    a = add(g, 'hostile_takeover'),
    plutus = install(g, 'plutus', 'new')
  g.addToScore(a, 'corp')
  g.corp.credits = 20
  const toTrash = g.corp.hand.slice(0, 3)
  let offered = false
  exercise(g.rez(plutus), d => {
    if (d.options.some(o => o.label === 'Forfeit an agenda')) offered = true
    return pick(d, /Reveal and trash/, ...toTrash)
  })
  assert.ok(offered)
  assert.ok(plutus.rezzed)
  assert.ok(g.corp.scored.includes(a))
  assert.ok(toTrash.every(p => p.zone === 'discard' && p.faceup))
  assert.equal(g.corp.credits, 20 - plutus.card.cost!)
})

test('Wall to Wall can end after its first effect even if two more are available', () => {
  const g = fixture(),
    p = live(g, 'wall_to_wall'),
    before = g.corp.credits,
    top = g.corp.deck[0]
  exercise(g.emit('turnStart'), d => pick(d, /^Gain/, 'Done'))
  assert.equal(g.corp.credits, before + 1)
  assert.equal(top.zone, 'deck')
  assert.equal(p.zone, 'installed')
})

test('Ibrahim Salem can name any card type, even one with no possible match, before privately seeing the grip', () => {
  for (const type of [
    'Event',
    'Hardware',
    'Program',
    'Resource',
    'Agenda',
    'Asset',
    'Ice',
    'Operation',
    'Upgrade',
    'Identity',
  ]) {
    const g = fixture(),
      salem = live(g, 'ibrahim_salem')
    for (const p of [...g.runner.hand]) g.move(p, 'deck')
    const grip = ['sure_gamble', 'astrolabe', 'corroder', 'daily_casts'].map(id => add(g, id))
    const target = grip.find(p => p.card.type === type.toLowerCase())
    let offered: (Piece['uid'] | undefined)[] = []
    exercise(g.emit('turnStart'), d => {
      if (d.options.some(o => o.kind === 'select')) {
        offered = d.options.map(o => o.card)
        return 0
      }
      assert.ok(!g.project('corp').log.some(line => line.includes(grip[0].card.title)))
      const i = d.options.findIndex(o => o.label === type)
      if (i < 0) throw Error('Missing card type: ' + type)
      return i
    })
    assert.deepEqual(g.runner.discard, target ? [target] : [])
    assert.equal(g.runner.hand.length, target ? 3 : 4)
    assert.deepEqual(offered, target ? [target.uid] : [])
    assert.ok(g.project('runner').log.includes(salem.card.title + ' · ' + type))
    const fullGrip = (line: string) => grip.every(p => line.includes(p.card.title))
    assert.ok(g.project('corp').log.some(fullGrip))
    assert.ok(!g.project('runner').log.some(fullGrip))
  }
})

test('A pool 5 Salem decision retains its four original named types', () => {
  const g = fixture()
  Object.assign(g, { cardPoolVersion: 5 })
  live(g, 'ibrahim_salem')
  const target = add(g, 'mimic')
  exercise(g.emit('turnStart'), d => {
    if (d.options[0].kind === 'choice')
      assert.deepEqual(
        d.options.map(o => o.label),
        ['Event', 'Hardware', 'Program', 'Resource'],
      )
    return pick(d, 'Program', target)
  })
  assert.equal(target.zone, 'discard')
})

for (const id of ['kuwinda_k4h1u3', 'siu', 'amani_senai', 'broadcast_square']) {
  test(id + ' boosted trace succeeds by one but fails on a tie', () => {
    for (const success of [false, true]) {
      const g = fixture(),
        a = live(g, id),
        t = agenda(g, 'project_atlas'),
        r = install(g, 'mimic')
      g.runner.credits = g.corp.credits = 8
      if (id === 'kuwinda_k4h1u3') a.counters.power = 3
      exercise(
        id === 'broadcast_square' ? g.badPublicity(3) : id === 'amani_senai' ? g.score(t) : g.emit('turnStart'),
        d => pick(d, 'Yes', d.side === 'corp' ? '2₡' : success ? '4₡' : '5₡', r),
      )
      assert.equal(g.corp.credits, 6)
      assert.equal(g.runner.credits, success ? 4 : 3)
      if (id === 'siu') {
        assert.equal(a.zone, 'discard')
        assert.equal(g.runner.tags, success ? 1 : 0)
      } else if (id === 'kuwinda_k4h1u3') {
        assert.equal(g.runner.core, success ? 1 : 0)
        assert.equal(a.zone, success ? 'discard' : 'installed')
        if (!success) assert.equal(a.counters.power, 4)
      } else if (id === 'broadcast_square') assert.equal(g.corp.badPub, success ? 0 : 3)
      else assert.equal(r.zone, success ? 'hand' : 'installed')
    }
  })
}

test('A matched nonzero Psychic Field bid costs both players but preserves the grip', () => {
  const g = fixture(),
    p = install(g, 'psychic_field', 'new')
  g.corp.credits = g.runner.credits = 5
  const cards = ids(g.runner.hand)
  exercise(g.access(p), d => pick(d, '2₡', 'Leave card'))
  assert.deepEqual([g.corp.credits, g.runner.credits], [3, 3])
  assert.deepEqual(ids(g.runner.hand), cards)
  assert.equal(p.zone, 'installed')
})

test('Federal Fundraising can draw without looking first or reorder without drawing', () => {
  for (const look of [false, true]) {
    const g = fixture()
    start(g)
    live(g, 'federal_fundraising')
    const first = add(g, 'project_atlas', 'deck'),
      last = g.corp.deck[2],
      h = g.corp.hand.length
    let stage = 0
    exercise(g.emit('turnStart'), d => {
      if (d.options[0].kind === 'select') return pick(d, last)
      if (stage++ === 0) return pick(d, look ? 'Yes' : 'No')
      if (!look) assert.ok(!d.prompt?.includes(first.card.title))
      return pick(d, look ? 'No' : 'Yes')
    })
    assert.equal(stage, 2)
    assert.equal(first.zone, look ? 'deck' : 'hand')
    assert.equal(g.corp.hand.length, look ? h : h + 1)
    if (look) assert.equal(g.corp.deck[0], last)
  }
})

test('With no ice on Hearts and Minds, moving a counter and placing one are independent choices', () => {
  for (const move of [false, true]) {
    const g = fixture(),
      from = live(g, 'ice_wall', 'rd'),
      to = install(g, 'project_junebug', 'new')
    live(g, 'hearts_and_minds')
    from.counters.advancement = 1
    exercise(g.emit('turnStart'), d => {
      if (d.prompt?.startsWith('Move')) return move ? pick(d, from, to) : decline(d)
      return move ? decline(d) : pick(d, to)
    })
    assert.equal(from.counters.advancement, move ? 0 : 1)
    assert.equal(to.counters.advancement, 1)
  }
})

test('Warm Reception can leave HQ intact and still derez a different rezzed card', () => {
  const g = fixture(),
    a = live(g, 'warm_reception'),
    p = live(g, 'ice_wall', 'hq'),
    card = add(g, 'project_atlas')
  exercise(g.emit('turnStart'), d => (d.options.some(o => o.card === p.uid) ? pick(d, p) : decline(d)))
  assert.equal(card.zone, 'hand')
  assert.ok(!a.rezzed && !p.rezzed)
})

test('Moon Pool can choose to skip either advancement from two recycled agendas', () => {
  for (const skip of [1, 2]) {
    const g = fixture(),
      a = live(g, 'moon_pool'),
      target = install(g, 'project_junebug', 'new')
    const agendas = [add(g, 'hostile_takeover', 'discard'), add(g, 'project_atlas', 'discard')]
    let placed = 0
    use(g, a, d => {
      switch (d.options[0].pickPurpose) {
        case 'trash':
          return decline(d)
        case 'recycle':
          return pick(d, ...agendas)
        default:
          return ++placed === skip ? decline(d) : pick(d, target)
      }
    })
    assert.ok(agendas.every(c => c.zone === 'deck'))
    assert.equal(target.counters.advancement, 1)
    assert.equal(a.zone, 'other')
  }
})

test('Balanced Coverage reveals only matching types with permission, keeping nonmatches private', () => {
  const topByType: Record<string, string> = {
    asset: 'project_junebug',
    ice: 'ice_wall',
    agenda: 'project_atlas',
    operation: 'hedge_fund',
    upgrade: 'caprice_nisei',
  }
  for (const type of [...Object.keys(topByType), 'resource', 'event', 'program', 'hardware', 'identity']) {
    for (const accept of type in topByType ? [false, true] : [true]) {
      const g = fixture()
      live(g, 'balanced_coverage')
      const card = add(g, topByType[type] || 'project_atlas', 'deck')
      const n = g.corp.credits
      const reveal = accept && card.card.type === type
      let chosen = false
      exercise(g.emit('turnStart'), d => {
        if (chosen) return pick(d, accept ? 'Yes' : 'No')
        chosen = true
        const i = d.options.findIndex(a => a.label === type)
        if (i < 0) throw Error('Missing card type: ' + type)
        return i
      })
      assert.equal(g.corp.credits, n + (reveal ? 2 : 0))
      assert.equal(
        g.project('runner').log.some(s => s.includes(card.card.title)),
        reveal,
      )
      assert.ok(g.project('corp').log.some(s => s.includes(card.card.title)))
      assert.equal(g.corp.deck[0], card)
    }
  }
})

test('Drudge Work can reveal a facedown Archives agenda and trashes itself on the last counter', () => {
  const g = fixture(),
    w = live(g, 'drudge_work'),
    chosen = add(g, 'project_atlas', 'discard'),
    spare = add(g, 'hostile_takeover')
  chosen.faceup = false
  w.counters.power = 1
  g.corp.clicks = 1
  const n = g.corp.credits
  use(g, w, d => pick(d, chosen))
  assert.equal(chosen.zone, 'deck')
  assert.equal(spare.zone, 'hand')
  assert.equal(w.zone, 'discard')
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, n + 2)
  assert.ok(g.project('runner').log.some(s => s.includes(chosen.card.title)))
})

test('Alexa can shuffle all of HQ for free; even excess Runner payments protect at most the starting hand', () => {
  for (const bid of [0, 1, 2, 12]) {
    const g = fixture(),
      a = live(g, 'alexa_belsky'),
      hq = g.corp.hand.slice(),
      n = g.corp.deck.length
    g.runner.credits = 12
    use(g, a, d => pick(d, String(bid)))
    const kept = Math.min(hq.length, Math.floor(bid / 2))
    assert.equal(g.runner.credits, 12 - bid)
    assert.equal(g.corp.hand.length, kept)
    assert.equal(g.corp.deck.length, n + hq.length - kept)
    assert.ok(hq.every(p => g.corp.hand.includes(p) || g.corp.deck.includes(p)))
    assert.equal(a.zone, 'discard')
  }
})

test('City Hall reveals and installs an Alliance asset without spending a second click', () => {
  const g = fixture(),
    city = live(g, 'mumbad_city_hall'),
    target = add(g, 'pad_factory', 'deck')
  add(g, 'consulting_visit', 'deck')
  const other = add(g, 'pad_campaign', 'deck')
  g.corp.clicks = 2
  use(g, city, d => {
    assert.ok(!d.options.some(o => o.card === other.uid))
    return pick(d, target, /New remote/)
  })
  assert.equal(target.zone, 'installed')
  assert.ok(!target.rezzed && target.server !== city.server)
  assert.equal(other.zone, 'deck')
  assert.equal(g.corp.clicks, 1)
  assert.ok(g.project('runner').log.some(s => s.includes(target.card.title)))
})

test('Worlds Plaza holds three rezzed assets and frees one slot when a hosted asset leaves', () => {
  const g = fixture(),
    plaza = live(g, 'worlds_plaza')
  g.corp.clicks = 4
  g.corp.credits = 10
  const ads = ['pad_campaign', 'adonis_campaign', 'eve_campaign', 'regolith_mining_license'].map(id => add(g, id))
  for (const p of ads.slice(0, 3)) use(g, plaza, d => pick(d, p))
  assert.ok(ads.slice(0, 3).every(p => p.host === plaza && p.rezzed))
  assert.equal(g.corp.clicks, 1)
  assert.ok(!registry[plaza.id].abilities!(g, plaza, 'corp', 'action').some(a => a.exec))
  exercise(g.trash(ads[0]))
  use(g, plaza, d => pick(d, ads[3]))
  assert.ok(ads[3].host === plaza && ads[3].rezzed)
  assert.equal(g.hosted(plaza).length, 3)
})

test('Levy actually tutors an ice to HQ and reveals it to the Runner', () => {
  const g = fixture(),
    p = live(g, 'levy_university'),
    target = add(g, 'ice_wall', 'deck')
  g.corp.clicks = 2
  const n = g.corp.credits
  use(g, p, d => pick(d, target))
  assert.equal(target.zone, 'hand')
  assert.equal(g.corp.clicks, 1)
  assert.equal(g.corp.credits, n - 1)
  assert.ok(g.project('runner').log.some(line => line.includes(target.card.title)))
})

test('Vaporframe can install ice on an already protected central for free when the Runner trashes it', () => {
  const g = fixture(),
    p = live(g, 'vaporframe_fabricator'),
    inner = install(g, 'ice_wall', 'rd'),
    target = add(g, 'ice_wall')
  g.corp.credits = 0
  exercise(g.access(p), d => (d.side === 'runner' ? pick(d, /^Trash/) : pick(d, target, 'R&D')))
  assert.equal(target.server, 'rd')
  assert.equal(inner.server, 'rd')
  assert.equal(g.corp.credits, 0)
  assert.equal(p.zone, 'discard')
})

test('A Runner who accesses the replacement for Sakai suffers all damage from the transferred counters', () => {
  const g = fixture(),
    p = install(g, 'toshiyuki_sakai', 'new'),
    trap = add(g, 'urtica_cipher')
  p.counters.advancement = 2
  exercise(g.access(p), d => pick(d, trap, 'Yes', 'Leave card'))
  assert.equal(p.zone, 'hand')
  assert.equal(trap.zone, 'installed')
  assert.equal(trap.counters.advancement, 2)
  assert.equal(g.runner.hand.length, 1)
})

test('At zero credits spent on Shi.Kyū the Runner can choose zero damage without losing any points', () => {
  const g = fixture(),
    trap = add(g, 'shi_kyu', 'discard')
  exercise(g.access(trap), d => pick(d, '0', /net damage/))
  assert.equal(g.corp.credits, 5)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(g.runner.points, 0)
  assert.equal(trap.zone, 'discard')
})

test('Reconstruction Contract can trash itself without moving any of its advancements', () => {
  const g = fixture(),
    c = live(g, 'reconstruction_contract'),
    target = install(g, 'offworld_office', 'new')
  c.counters.advancement = 2
  use(g, c, d => pick(d, target, '0'))
  assert.equal(target.counters.advancement || 0, 0)
  assert.equal(c.zone, 'discard')
})

test('Withdrawing zero from Long-Term Investment or Sealed Vault consumes the click but keeps the savings', () => {
  for (const id of ['long_term_investment', 'sealed_vault']) {
    const g = fixture(),
      p = live(g, id)
    g.corp.clicks = 1
    const n = g.corp.credits
    p.counters.credit = 8
    use(g, p, d => pick(d, '0'), id === 'sealed_vault' ? 1 : 0)
    assert.equal(g.corp.clicks, 0)
    assert.equal(p.counters.credit, 8)
    assert.equal(g.corp.credits, n)
  }
})

test('Sealed Vault at zero still charges the deposit fee and loses its stored credits on trash', () => {
  const g = fixture(),
    p = live(g, 'sealed_vault')
  g.corp.clicks = 2
  const n = g.corp.credits
  p.counters.credit = 3
  use(g, p, d => pick(d, '0'))
  assert.equal(g.corp.credits, n - 1)
  assert.equal(p.counters.credit, 3)
  use(g, p, d => pick(d, '0'), 2)
  assert.equal(p.zone, 'discard')
  assert.equal(g.corp.credits, n - 1)
  assert.equal(g.corp.clicks, 2)
})

test('Moon Pool shuffling an agenda and an operation grants only one advancement', () => {
  const g = fixture(),
    pool = live(g, 'moon_pool'),
    target = install(g, 'ice_wall', 'rd'),
    operation = add(g, 'hedge_fund', 'discard'),
    selected = add(g, 'hostile_takeover', 'discard'),
    spare = add(g, 'project_atlas', 'discard')
  use(g, pool, d => {
    if (d.options[0].pickPurpose === 'trash') return decline(d)
    return pick(d, operation, selected, target)
  })
  assert.equal(target.counters.advancement, 1)
  assert.equal(operation.zone, 'deck')
  assert.equal(selected.zone, 'deck')
  assert.equal(spare.zone, 'discard')
  assert.ok(!spare.faceup)
})

test('Vaporframe can protect its own remote with ice even though it cannot install into that root', () => {
  const g = fixture(),
    v = live(g, 'vaporframe_fabricator'),
    site = v.server!,
    inner = install(g, 'ice_wall', site),
    outer = add(g, 'eli_1_0')
  g.corp.credits = 0
  exercise(g.access(v), d => {
    if (d.side === 'runner') return pick(d, /^Trash/)
    return pick(d, outer, 'Server 1', 'Decline')
  })
  assert.equal(v.zone, 'discard')
  assert.equal(g.corp.credits, 0)
  assert.equal(outer.server, site)
  assert.equal(inner.zone, 'installed')
})

test('Assembly Lines can pay to install an outer ice, but cannot install an agenda or fire during a run', () => {
  const g = fixture(),
    line = live(g, 'advanced_assembly_lines'),
    inner = install(g, 'ice_wall', 'rd'),
    outer = add(g, 'eli_1_0'),
    atlas = add(g, 'project_atlas')
  const n = g.corp.credits
  run(g)
  assert.ok(!registry[line.id].abilities!(g, line, 'corp', 'action').some(o => o.exec))
  g.run = undefined
  use(g, line, d => {
    assert.ok(!d.options.some(o => o.card === atlas.uid))
    return pick(d, outer, 'R&D', 'Decline')
  })
  assert.equal(g.corp.credits, n - 1)
  assert.equal(line.zone, 'discard')
  assert.equal(atlas.zone, 'hand')
  assert.equal(outer.server, 'rd')
  assert.equal(inner.zone, 'installed')
})

test('An empty Reconstruction Contract stays quiet in Smart timing but can still pay its trash cost', () => {
  for (const amount of [0, 2]) {
    for (const manual of [false, true]) {
      const g = fixture(),
        p = live(g, 'reconstruction_contract')
      p.counters.advancement = amount
      g.active = 'runner'
      if (manual) g.apply('corp', 'windows')
      exercise(g.makeRun('archives'), d => {
        const i = d.options.findIndex(o => o.card === p.uid && o.kind === 'ability')
        if (i < 0) return pass(d)
        assert.equal(d.options[i].playWarning, amount ? 'No target' : 'No advancement counters')
        return i
      })
      assert.equal(p.zone, manual ? 'discard' : 'installed')
    }
  }
})

test('Reconstruction Contract preserves its counters across a save and can advance the Ob install', () => {
  let g = fixture()
  identity(g, 'ob_superheavy_logistics_extract_export_excel')
  const p = live(g, 'reconstruction_contract'),
    wall = install(g, 'ice_wall', 'rd')
  p.counters.advancement = 3
  start(g)
  step(g, 'ability', p)
  assert.equal(p.zone, 'discard')
  for (const label of ['Yes', 'Urtica Cipher', 'Urtica Cipher', '2']) {
    g = reopen(g)
    const option = g.project('corp').actions.find(o => o.label === label)
    if (!option) throw Error('Missing option: ' + label)
    g.apply('corp', option.key)
  }
  const installed = g.installed('corp').find(t => t.id === 'urtica_cipher')
  assert.ok(installed?.rezzed)
  assert.equal(installed.counters.advancement, 2)
  assert.ok(!g.installed('corp').find(t => t.uid === wall.uid)!.counters.advancement)
  assert.equal(g.corp.discard.filter(t => t.id === p.id).length, 1)
})

test('A pool 6 Reconstruction Contract save keeps the transfer decision before the trash cost', () => {
  let g = fixture()
  Object.assign(g, { cardPoolVersion: 6 })
  const p = live(g, 'reconstruction_contract'),
    target = install(g, 'project_atlas', 'new')
  assert.ok(!registry[p.id].abilities!(g, p, 'corp', 'action').some(o => o.exec))
  p.counters.advancement = 3
  start(g)
  step(g, 'ability', p)
  assert.equal(p.zone, 'installed')
  g = reopen(g)
  g.apply('corp', g.project('corp').actions.find(o => o.label === '2')!.key)
  assert.equal(g.installed('corp').find(t => t.uid === target.uid)!.counters.advancement, 2)
  assert.equal(g.corp.discard.filter(t => t.id === p.id).length, 1)
})

test('Mumbad Construction still spends two credits on an empty transfer and requires the full cost', () => {
  const g = fixture(),
    co = live(g, 'mumbad_construction_co'),
    hidden = install(g, 'project_junebug', 'new')
  g.corp.credits = 5
  use(g, co)
  assert.equal(g.corp.credits, 3)
  assert.ok(!co.counters.advancement)
  exercise(g.emit('turnStart'))
  use(g, co)
  assert.equal(g.corp.credits, 1)
  assert.equal(co.counters.advancement, 1)
  assert.ok(!hidden.counters.advancement)
  assert.ok(!registry[co.id].abilities!(g, co, 'corp', 'action').some(o => o.exec))
})

test('Mumbad Construction can resume a transfer to a faceup Runner card without charging twice', () => {
  for (const version of [6, 7]) {
    let g = fixture()
    Object.assign(g, { cardPoolVersion: version })
    const co = live(g, 'mumbad_construction_co'),
      ice = live(g, 'ice_wall', 'rd'),
      target = install(g, 'daily_casts')
    start(g)
    const before = g.corp.credits
    step(g, 'ability', co)
    assert.equal(g.corp.credits, version === 6 ? before : before - 2)
    g = reopen(g)
    const option = g.project('corp').actions.find(o => o.card === target.uid)
    if (!option) throw Error('Missing faceup target')
    g.apply('corp', option.key)
    assert.equal(g.corp.credits, before - 2)
    assert.equal(g.rig.find(t => t.uid === target.uid)!.counters.advancement, 1)
    assert.equal(g.installed('corp').find(t => t.uid === co.uid)!.counters.advancement, 0)
    assert.ok(!g.installed('corp').find(t => t.uid === ice.uid)!.counters.advancement)
  }
})
