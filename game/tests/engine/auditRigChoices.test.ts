import assert from 'node:assert/strict'
import test from 'node:test'
import { positionAt } from '../../engine/effects.ts'
import {
  board, add, exercise, install, live, pass, pick, run, scored, use, yes,
} from '../rulings/legacyBoardHelpers.ts'
import { decline, amount, answerFor } from './rigChoiceHelpers.ts'

for (const [id, damage] of [
  ['bio_modeled_network', 'net'], ['biometric_spoofing', 'core'],
  ['caldera', 'net'], ['feedback_filter', 'core'], ['airbladex_jsrf_ed', 'net'],
  ['sacrificial_clone', 'meat'], ['crash_space', 'meat'], ['citadel_sanctuary', 'meat'],
  ['heartbeat', 'net'], ['jarogniew_mercs', 'meat'], ['monolith', 'core'],
  ['plascrete_carapace', 'meat'], ['ramujan_reliant_550_bmi', 'net'],
  ['no_one_home', 'net'],
] as const) test(id + ' can keep the prevention cost and suffer the full hit', () => {
  const g = board()
  const p = install(g, id), shield = install(g, 'scrubber')
  const credits = g.runner.credits, counters = { ...p.counters }
  if (id === 'airbladex_jsrf_ed') run(g)
  for (let n = 0; n < 4; n++) add(g, 'corroder')
  const answer = answerFor(p)
  exercise(g.damage(3, damage), answer.choose)
  answer.check()
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.core, damage === 'core' ? 3 : 0)
  assert.equal(g.runner.credits, credits)
  assert.deepEqual(p.counters, counters)
  assert.equal(p.zone, 'installed')
  assert.equal(shield.zone, 'installed')
})

for (const [id, n] of [
  ['crash_space', 1], ['crash_space', 2], ['jarogniew_mercs', 3], ['plascrete_carapace', 1],
] as const) test(id + ' prevents exactly ' + n + ' when offered a larger hit', () => {
  const g = board(), p = install(g, id)
  const counters = p.counters.power
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const answer = answerFor(p, amount(n))
  exercise(g.damage(4, 'meat'), answer.choose)
  assert.equal(g.runner.hand.length, n)
  if (id === 'crash_space') assert.equal(p.zone, 'discard')
  else assert.equal(p.counters.power, counters - n)
})

for (const id of ['forger', 'decoy', 'new_angeles_city_hall', 'no_one_home']) {
  test(id + ' may decline and take both tags without spending', () => {
    const g = board(), p = install(g, id)
    const answer = answerFor(p)
    exercise(g.tag(2), answer.choose)
    answer.check()
    assert.equal(g.runner.tags, 2)
    assert.equal(g.runner.credits, 30)
    assert.equal(p.zone, 'installed')
  })
}

for (const id of ['sacrificial_construct', 'dummy_box', 'fall_guy']) {
  test(id + ' may let the Corp trash its target', () => {
    const g = board(), p = install(g, id)
    const target = install(g, id === 'fall_guy' ? 'underworld_contact' : 'corroder')
    const matching = add(g, target.id)
    exercise(g.trashMany([target], 'corp'), pass)
    assert.equal(p.zone, 'installed')
    assert.equal(matching.zone, 'hand')
    assert.equal(target.zone, 'discard')
  })
}

for (const id of [
  'aesops_pawnshop', 'amelia_earhart', 'bloo_moose', 'globalsec_security_clearance',
  'jackpot', 'jak_sinclair', 'joshua_b', 'motivation', 'qianju_pt', 'solidarity_badge',
  'the_nihilist', 'tsakhia_bankhar_gantulga', 'chop_bot_3000', 'alarm_clock', 'friday_chip',
  'urban_art_vernissage',
]) test('Declining ' + id + ' at turn start preserves cards, counters and clicks', () => {
  const g = board()
  const target = install(g, 'imp')
  const heap = add(g, 'sure_gamble', 'discard')
  const top = add(g, 'tread_lightly', 'deck')
  if (id === 'globalsec_security_clearance') install(g, 'access_to_globalsec')
  if (id === 'urban_art_vernissage') {
    const host = live(g, 'ice_wall', 'rd')
    const trojan = add(g, 'hush')
    exercise(g.install(trojan, undefined, Infinity), d => pick(d, host))
  }
  const p = install(g, id)
  if (id === 'amelia_earhart' || id === 'solidarity_badge') p.counters.power = 3
  if (id === 'friday_chip') p.counters.virus = 1
  const answer = answerFor(p)
  const counters = { ...p.counters }
  exercise(g.emit('turnStart'), answer.choose)
  answer.check()
  assert.equal(g.runner.credits, 30)
  assert.equal(g.corp.credits, 30)
  assert.equal(g.runner.clicks, 4)
  assert.ok(!g.flags.runs)
  assert.equal(g.runner.deck[0], top)
  assert.equal(p.zone, 'installed')
  assert.equal(target.zone, 'installed')
  assert.equal(heap.zone, 'discard')
  assert.deepEqual(p.counters, counters)
  assert.equal(target.counters.virus, 2)
  if (id === 'qianju_pt') {
    exercise(g.tag(1))
    assert.equal(g.runner.tags, 1)
  }
  if (id === 'joshua_b') {
    exercise(g.emit('turnEnd'))
    assert.equal(g.runner.tags, 0)
  }
})

for (const id of ['trickster_taka', 'fencer_fueno', 'mystic_maemi']) {
  test(id + ' can be trashed instead of paying its upkeep even if affordable', () => {
    const g = board(), p = install(g, id)
    const grip = add(g, 'sure_gamble')
    p.counters.credit = 3
    const answer = answerFor(p, d => pick(d, /trash (this|Trickster|Fencer|Mystic)/i, 'No'))
    exercise(g.emit('turnEnd'), answer.choose)
    assert.equal(p.zone, 'discard')
    assert.equal(grip.zone, 'hand')
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.credits, 30)
  })
}

for (const id of ['underdome_irregulars', 'chop_bot_3000']) {
  test(id + ' can remove a tag instead of drawing', () => {
    const g = board(), p = install(g, id)
    const sacrifice = install(g, 'corroder')
    const top = add(g, 'sure_gamble', 'deck')
    g.runner.tags = 2
    live(g, 'ice_wall', 'rd')
    const answer = answerFor(p, d => pick(d, sacrifice, /remove/i))
    exercise(g.emit(id === 'chop_bot_3000' ? 'turnStart' : 'actionEnd'), answer.choose)
    assert.equal(g.runner.tags, 1)
    assert.equal(g.runner.deck[0], top)
    assert.equal(sacrifice.zone, id === 'chop_bot_3000' ? 'discard' : 'installed')
  })
}

test('Valentina may gain credits even with a tag available to remove', () => {
  const g = board()
  g.runner.points = g.runner.extraPoints = 3
  g.runner.tags = 1
  exercise(g.install(add(g, 'valentina_ferreira_carvalho'), undefined, Infinity), d => pick(d, /Gain 2/))
  assert.equal(g.runner.credits, 32)
  assert.equal(g.runner.tags, 1)
})

for (const [id, site] of [
  ['minds_eye', 'rd'], ['psych_mike', 'rd'], ['mirror', 'rd'],
  ['knobkierie', 'rd'], ['doppelganger', 'rd'], ['whistleblower', 'rd'],
  ['paragon', 'rd'], ['find_the_truth', 'hq'], ['polyhistor', 'hq'],
  ['rotary', 'rd'], ['detente', 'hq'], ['crypt', 'archives'],
  ['maglectric_rapid_748_mod', 'hq'], ['pretty_mary_da_silva', 'rd'],
  ['mu_safecracker', 'rd'], ['knickknack_obrian', 'rd'], ['methuselah', 'rd'],
  ['masterwork_v37', 'rd'], ['top_hat', 'rd'], ['record_reconstructor', 'archives'],
  ['archives_interface', 'archives'], ['maya', 'rd'], ['hijacked_router', 'archives'],
] as const) test('Declining ' + id + ' preserves the ordinary ' + site + ' breach', () => {
  const g = board(), p = install(g, id)
  const hardware = add(g, 'akamatsu_mem_chip')
  const top = add(g, 'sure_gamble', 'deck')
  const hq = add(g, 'hedge_fund')
  const archive = add(g, 'hostile_takeover', 'discard')
  const beyond = add(g, 'project_atlas', 'deck')
  if (id === 'pretty_mary_da_silva') {
    install(g, 'r_d_interface')
    add(g, 'hedge_fund', 'deck')
  }
  const first = add(g, 'hedge_fund', 'deck')
  const ice = live(g, 'ice_wall', 'archives')
  if (site === 'archives') exercise(g.trash(ice))
  const credit = install(g, 'scrubber')
  credit.counters.credit = 0
  const virus = install(g, 'imp')
  if (id === 'mu_safecracker') {
    install(g, 'ghost_runner')
  }
  const answer = answerFor(p)
  const counters = { ...p.counters }
  exercise(g.makeRun(site), answer.choose)
  answer.check()
  assert.equal(g.flags.runs, 1)
  assert.equal(g.flags.success, 1)
  assert.equal(g.runner.credits, 30)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.deck[0], first)
  assert.equal(beyond.zone, 'deck')
  assert.equal(g.runner.deck[0], top)
  assert.equal(hardware.zone, 'hand')
  assert.equal(hq.zone, 'hand')
  assert.equal(p.zone, 'installed')
  assert.equal(credit.zone, 'installed')
  assert.equal(credit.counters.credit, 0)
  assert.equal(virus.counters.virus, 2)
  assert.deepEqual(p.counters, counters)
  if (site === 'archives') assert.ok(g.runner.scored.includes(archive))
  else assert.ok(ice.rezzed)
  if (id === 'find_the_truth') assert.ok(!g.project('runner').log.some(l => l.includes('Top of R&D')))
})

for (const [id, site, zone] of [
  ['eden_shard', 'rd', 'deck'], ['hades_shard', 'archives', 'discard'], ['utopia_shard', 'hq', 'hand'],
] as const) test(id + ' may stay in the grip to steal an agenda normally', () => {
  const g = board(), shard = add(g, id)
  const agenda = add(g, 'hostile_takeover', zone)
  const answer = answerFor(shard)
  exercise(g.makeRun(site), answer.choose)
  answer.check()
  assert.equal(shard.zone, 'hand')
  assert.ok(g.runner.scored.includes(agenda))
})

test('Paragon can keep the inspected card at the top after taking the credit', () => {
  const g = board(), p = install(g, 'paragon')
  const top = add(g, 'sure_gamble', 'deck')
  exercise(g.makeRun('rd'), d => d.focus === p ? yes(d) : decline(d))
  assert.equal(g.runner.credits, 31)
  assert.equal(g.runner.deck[0], top)
  assert.ok(!g.project('corp').log.some(l => l.includes(top.card.title)))
})

for (const id of ['lilypad', 'cookbook', 'bazaar', 'lago_paranoa_shelter', 'replicator', 'bling']) {
  test('Declining ' + id + ' on installation leaves the grip, stack and counters untouched', () => {
    const g = board(), p = install(g, id)
    const copy = add(g, 'akamatsu_mem_chip')
    const top = add(g, 'akamatsu_mem_chip', 'deck')
    const target = add(g, id === 'lago_paranoa_shelter' ? 'pad_campaign' :
      ['bazaar', 'replicator'].includes(id) ? 'akamatsu_mem_chip' : 'imp')
    const answer = answerFor(p)
    exercise(g.install(target, target.owner === 'corp' ? 'new' : undefined, Infinity), answer.choose)
    answer.check()
    assert.equal(target.zone, 'installed')
    assert.equal(copy.zone, 'hand')
    assert.equal(g.runner.deck[0], top)
    assert.equal(g.runner.credits, 30)
    if (target.id === 'imp') assert.equal(target.counters.virus, 2)
  })
}

for (const id of ['daeg_first_net_cat', 'pantograph', 'turntable', 'jackpot', 'film_critic']) {
  test(id + ' can decline while still scoring the stolen agenda', () => {
    const g = board(), p = install(g, id)
    const corp = scored(g, 'hostile_takeover')
    const offered = add(g, 'akamatsu_mem_chip')
    const charged = install(g, 'earthrise_hotel')
    const stolen = add(g, 'project_atlas')
    if (id === 'jackpot') p.counters.credit = 2
    const answer = answerFor(p)
    exercise(g.access(stolen), answer.choose)
    answer.check()
    assert.equal(p.zone, 'installed')
    assert.ok(g.runner.scored.includes(stolen))
    assert.ok(g.corp.scored.includes(corp))
    assert.equal(offered.zone, 'hand')
    assert.equal(charged.counters.power, 3)
    assert.equal(g.runner.credits, id === 'pantograph' ? 31 : 30)
    if (id === 'jackpot') assert.equal(p.counters.credit, 2)
  })
}

for (const id of ['district_99', 'mache', 'friday_chip']) {
  test('A trash need not put counters on ' + id, () => {
    const g = board(), p = install(g, id)
    const answer = answerFor(p)
    if (id === 'district_99') {
      const t = add(g, 'corroder')
      exercise(g.trash(t), answer.choose)
      assert.equal(t.zone, 'discard')
    } else {
      const t = install(g, 'pad_campaign', 'new')
      exercise(g.access(t), d => d.phase === 'access' ? pick(d, /^Trash/) : answer.choose(d))
      assert.equal(t.zone, 'discard')
      assert.equal(g.runner.credits, 26)
    }
    answer.check()
    assert.ok(!p.counters.virus && !p.counters.power)
  })
}

for (const id of ['supercorridor', 'jeitinho', 'crowdfunding']) {
  test('Declining ' + id + ' at turn end preserves the current score, credits and rig', () => {
    const g = board(), p = id === 'crowdfunding' ? add(g, id, 'discard') : install(g, id)
    g.flags.success = 3
    for (const site of ['hq', 'rd', 'archives']) g.flags['success:' + site] = 1
    const answer = answerFor(p)
    exercise(g.emit('turnEnd'), answer.choose)
    answer.check()
    assert.equal(g.runner.credits, 30)
    assert.equal(g.runner.points, 0)
    assert.equal(p.zone, id === 'crowdfunding' ? 'discard' : 'installed')
  })
}

for (const id of ['amanuensis', 'thunder_art_gallery']) {
  test('Removing a tag need not spend counters or install cards with ' + id, () => {
    const g = board(), p = install(g, id)
    const target = add(g, 'corroder')
    g.runner.tags = 1
    if (id === 'amanuensis') p.counters.power = 1
    const answer = answerFor(p)
    exercise(g.removeTags(1), answer.choose)
    answer.check()
    assert.equal(g.runner.tags, 0)
    assert.deepEqual(g.runner.hand, [target])
    assert.equal(g.runner.credits, 30)
    if (id === 'amanuensis') assert.equal(p.counters.power, 1)
  })
}

for (const id of ['security_nexus', 'backstitching', 'fransofia_ward', 'devil_charm', 'sifr', 'hunting_grounds']) {
  test('Declining ' + id + ' leaves the encounter and its subroutine intact', () => {
    const g = board(), p = install(g, id)
    const toll = id === 'hunting_grounds'
    const ice = live(g, toll ? 'tollbooth' : 'ice_wall', 'rd')
    g.flags['mark:rd'] = 1
    const answer = answerFor(p)
    exercise(g.makeRun('rd'), answer.choose)
    answer.check()
    assert.equal(g.runner.credits, toll ? 27 : 30)
    assert.equal(g.runner.tags, 0)
    assert.equal(g.handSize('runner'), 5)
    assert.ok(!g.flags.success)
    assert.equal(p.zone, 'installed')
    assert.ok(ice.rezzed)
    assert.ok(!p.marks.removed)
  })
}

test('Charlatan can keep its credits and face the rezzed barrier', () => {
  const g = board(), p = install(g, 'charlatan')
  live(g, 'ice_wall', 'hq')
  use(g, p, d => d.options.some(o => o.label === 'HQ') ? pick(d, 'HQ') : decline(d))
  assert.equal(g.runner.credits, 30)
  assert.equal(g.runner.clicks, 2)
  assert.ok(!g.flags.success)
})

for (const expose of [false, true]) {
  test('GPI Net Tap may stay installed ' + (expose ? 'after exposing' : 'without exposing'), () => {
    const g = board(), p = install(g, 'gpi_net_tap')
    const ice = install(g, 'ice_wall', 'rd')
    exercise(g.makeRun('rd'), d => expose && positionAt(d).choice.choose === 'expose' ? yes(d) : decline(d))
    assert.equal(!!g.flags['exposedBy:' + ice.uid], expose)
    assert.equal(p.zone, 'installed')
    assert.equal(g.flags.success, 1)
  })
}

test('Slipstream can stay installed or jack out after moving to the chosen central ice', () => {
  for (const [move, jack] of [[false, false], [true, false], [true, true]]) {
    const g = board(), p = install(g, 'slipstream')
    const first = live(g, 'ice_wall', 'rd'), other = live(g, 'ice_wall', 'hq')
    const r = run(g)
    r.ice = first
    exercise(g.emit('passIce', first), d => !move ? decline(d)
      : d.options.some(o => o.card === other.uid) ? pick(d, other) : !jack && positionAt(d).choice.choose === 'jack-out' ? decline(d) : yes(d))
    assert.equal(r.server, move ? 'hq' : 'rd')
    assert.equal(!!r.ended, jack)
    assert.equal(p.zone, move ? 'discard' : 'installed')
  }
})

test('Alarm Clock may start a run but keep both clicks for later actions', () => {
  const g = board(), p = install(g, 'alarm_clock')
  live(g, 'ice_wall', 'hq')
  const answer = answerFor(p, d => positionAt(d).choice.choose === 'spend-clicks-to-bypass' ? decline(d) : yes(d))
  exercise(g.emit('turnStart'), answer.choose)
  assert.equal(g.flags.runs, 1)
  assert.equal(g.runner.clicks, 4)
  assert.ok(!g.flags.success)
})

test('Paying Counter Surveillance does not require spending all the accesses', () => {
  for (const n of [0, 1]) {
    const g = board(), p = install(g, 'counter_surveillance')
    g.runner.tags = 2
    add(g, 'project_atlas', 'deck')
    add(g, 'project_atlas', 'deck')
    use(g, p, d => d.phase === 'choice' ? pick(d, 'R&D', String(n)) : pass(d))
    assert.equal(g.runner.credits, 28)
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.scored.length, n)
  }
})

test('Bank Job taking zero credits still replaces the breach, unlike declining', () => {
  for (const mode of ['breach', 0]) {
    const g = board(), p = install(g, 'bank_job')
    const prize = install(g, 'project_atlas', 'new')
    exercise(g.makeRun(prize.server!), d => d.options[0].mode === 'breach'
      ? d.options.findIndex(o => o.mode === mode) : pass(d))
    assert.equal(p.counters.credit, 8)
    assert.equal(g.runner.scored.includes(prize), mode === 'breach')
  }
})

test('Détente returns the two hosted cards as a cost even if the Runner declines access', () => {
  const g = board(), p = install(g, 'detente')
  const prizes = [add(g, 'project_atlas'), add(g, 'hostile_takeover')]
  for (const prize of prizes) g.host(p, prize)
  use(g, p, decline)
  assert.ok(prizes.every(t => g.corp.hand.includes(t)))
  assert.equal(g.runner.scored.length, 0)
  assert.equal(g.runner.clicks, 3)
})

test('The Corp can trash the protecting ice and deny the extra accesses from Climactic Showdown', () => {
  const g = board(), p = install(g, 'climactic_showdown')
  const wall = install(g, 'ice_wall', 'rd')
  const prize = add(g, 'project_atlas', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.emit('turnStart'), d => pick(d, 'R&D', wall))
  assert.ok(p.marks.removed)
  assert.equal(wall.zone, 'discard')
  exercise(g.makeRun('rd'), pass)
  assert.equal(prize.zone, 'deck')
})
