import assert from 'node:assert/strict'
import test from 'node:test'
import { purge } from '../../engine/purge.ts'
import { expose } from '../../engine/cards/shared/expose.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { positionAt } from '../../engine/effects.ts'
import { registry } from '../../registry.ts'
import {
  board, add, exercise, install, live, pass, pick, run, scored, use, yes,
} from '../rulings/legacyBoardHelpers.ts'
import { decline, amount, answerFor } from './rigChoiceHelpers.ts'

test('Acacia may stay installed while purge removes all virus counters', () => {
  const g = board(), p = install(g, 'acacia'), imp = install(g, 'imp')
  const answer = answerFor(p)
  exercise(purge(g), answer.choose)
  answer.check()
  assert.equal(p.zone, 'installed')
  assert.equal(imp.counters.virus, 0)
  assert.equal(g.runner.credits, 30)
})

test('Aeneas can leave an R&D card secret by declining its credit', () => {
  const g = board(), p = install(g, 'aeneas_informant')
  const top = add(g, 'pad_campaign', 'deck')
  const answer = answerFor(p)
  exercise(g.makeRun('rd'), answer.choose)
  answer.check()
  assert.equal(g.corp.deck[0], top)
  assert.equal(g.runner.credits, 30)
  assert.ok(!g.project('corp').log.some(l => l.includes(top.card.title)))
})

test('Declining Blackguard’s additional cost prevents the rez. Paying can forfeit an agenda', () => {
  for (const pay of [false, true]) {
    const g = board()
    install(g, 'blackguard')
    const agenda = scored(g, 'hostile_takeover')
    const ice = install(g, 'archer', 'hq')
    exercise(expose(g, add(g, 'infiltration'), ice), pay ? yes : decline)
    assert.equal(!!ice.rezzed, pay)
    assert.equal(g.corp.scored.includes(agenda), !pay)
    assert.equal(g.corp.credits, pay ? 26 : 30)
  }
})

test('An expose still reveals the target after declining Zamba income', () => {
  const g = board(), p = install(g, 'zamba')
  const ice = install(g, 'ice_wall', 'rd')
  const answer = answerFor(p)
  exercise(expose(g, add(g, 'infiltration'), ice), answer.choose)
  answer.check()
  assert.equal(g.runner.credits, 30)
  assert.equal(g.flags['exposedBy:' + ice.uid], g.serial)
})

test('Zero leaves Bug Out Bag waiting for an empty grip, while an empty Angel Arena trashes immediately', () => {
  const g = board()
  const arena = add(g, 'angel_arena')
  exercise(g.install(arena), d => pick(d, '0₡'))
  assert.equal(arena.zone, 'discard')
  const bag = add(g, 'bug_out_bag')
  exercise(g.install(bag), d => pick(d, '0₡'))
  assert.equal(bag.zone, 'installed')
  exercise(g.emit('turnEnd'), pass)
  assert.equal(bag.zone, 'discard')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.credits, 30)
})

test('Angel Arena can leave a revealed card on top while spending the last counter', () => {
  const g = board(), p = add(g, 'angel_arena')
  exercise(g.install(p), d => pick(d, '1₡'))
  const top = add(g, 'corroder', 'deck')
  use(g, p, decline)
  assert.equal(g.runner.deck[0], top)
  assert.equal(p.zone, 'discard')
  assert.ok(g.project('corp').log.some(l => l.includes(top.card.title)))
})

test('Algo Trading can hold its balance or move only part of the available three credits', () => {
  const g = board(), p = install(g, 'algo_trading')
  for (const n of [0, 1, 2]) exercise(g.emit('turnStart'), d => pick(d, n + '₡'))
  assert.equal(g.runner.credits, 27)
  assert.equal(p.counters.credit, 3)
})

test('Jackpot can cash out nothing or the entire balance. Both trash it', () => {
  for (const n of [0, 2]) {
    const g = board(), p = install(g, 'jackpot')
    p.counters.credit = 2
    exercise(g.access(add(g, 'project_atlas')), answerFor(p, amount(n)).choose)
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, 30 + n)
  }
})

test('Oracle May can correctly name each non-event type', () => {
  for (const [id, guess] of [['akamatsu_mem_chip', 'Hardware'], ['imp', 'Program'], ['kati_jones', 'Resource']]) {
    const g = board(), p = install(g, 'oracle_may')
    const top = add(g, id, 'deck')
    use(g, p, d => pick(d, guess))
    assert.equal(top.zone, 'hand')
    assert.equal(g.runner.credits, 32)
    assert.equal(g.runner.clicks, 3)
  }
})

test('Lewi can cost a credit to keep the Corp hand size reduction', () => {
  const g = board(), p = install(g, 'lewi_guilherme')
  exercise(g.emit('turnStart'), d => pick(d, 'Lose 1 credit'))
  assert.equal(p.zone, 'installed')
  assert.equal(g.runner.credits, 29)
  assert.equal(g.handSize('corp'), 4)
})

test('Guru prevents the hit even when the Runner trashes it instead of spending four credits', () => {
  const g = board(), p = install(g, 'guru_davinder')
  exercise(g.damage(5, 'net'), decline)
  assert.equal(g.winner, undefined)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 30)
})

test('Cacophony can hold two counters, then force the Corp to trash solely from R&D', () => {
  const g = board(), p = install(g, 'cacophony')
  const hq = add(g, 'project_atlas')
  p.counters.power = 2
  const count = g.corp.deck.length
  exercise(g.emit('actionEnd'), decline)
  assert.equal(g.corp.deck.length, count)
  assert.equal(p.counters.power, 2)
  exercise(g.emit('actionEnd'), d => d.side === 'runner' ? yes(d) : decline(d))
  assert.equal(g.corp.deck.length, count - 3)
  assert.equal(p.counters.power, 0)
  assert.equal(hq.zone, 'hand')
})

test('The Corp can sabotage HQ for Marrow and split Time Bomb between HQ and R&D', () => {
  const g = board()
  add(g, 'sure_gamble')
  install(g, 'marrow')
  g.flags['success:hq'] = 1
  const bomb = install(g, 'time_bomb')
  const card = add(g, 'project_atlas'), target = add(g, 'hostile_takeover')
  const count = g.corp.deck.length
  exercise(g.emit('score', scored(g, 'azef_protocol')), d => pick(d, card))
  assert.equal(card.zone, 'discard')
  assert.equal(g.corp.deck.length, count)
  bomb.counters.power = 3
  exercise(g.emit('turnStart'), d => pick(d, target))
  assert.equal(target.zone, 'discard')
  assert.equal(g.corp.deck.length, count - 2)
  assert.equal(bomb.zone, 'discard')
})

test('Kasi String can decline scoring on the fourth eligible run', () => {
  const g = board(), p = install(g, 'kasi_string')
  p.counters.power = 3
  const remote = install(g, 'pad_campaign', 'new')
  const answer = answerFor(p)
  exercise(g.makeRun(remote.server!), answer.choose)
  answer.check()
  assert.equal(g.runner.points, 0)
  assert.equal(p.zone, 'installed')
  assert.equal(p.counters.power, 3)
})

test('Councilman may let the Corp keep a rezzed card without spending', () => {
  const g = board(), p = install(g, 'councilman')
  const t = install(g, 'pad_campaign', 'new')
  exercise(g.rez(t), decline)
  assert.ok(t.rezzed)
  assert.equal(p.zone, 'installed')
  assert.equal(g.runner.credits, 30)
})

test('The Corp may decline the free rez when Muertos leaves play', () => {
  const g = board(), p = install(g, 'muertos_gang_member')
  const t = install(g, 'pad_campaign', 'new')
  const top = add(g, 'sure_gamble', 'deck')
  use(g, p, decline)
  assert.ok(!t.rezzed)
  assert.equal(top.zone, 'hand')
})

test('Jeitinho can remain in the heap after a bypass at threat 3', () => {
  const g = board(), p = add(g, 'jeitinho', 'discard')
  g.runner.points = g.runner.extraPoints = 3
  const ice = live(g, 'ice_wall', 'rd')
  run(g).ice = ice
  const answer = answerFor(p)
  exercise(g.emit('bypass', ice), answer.choose)
  answer.check()
  assert.equal(g.runner.clicks, 4)
  assert.equal(p.zone, 'discard')
})

test('Caldera can prevent all three net damage with one 9-credit payment', () => {
  const g = board(), p = install(g, 'caldera')
  exercise(g.damage(3, 'net'), amount(3))
  assert.equal(g.runner.credits, 21)
  assert.equal(g.winner, undefined)
  assert.equal(p.zone, 'installed')
})

test('Recon Drone can decline or prevent just one point of damage from an accessed Junebug', () => {
  for (const n of [0, 1]) {
    const g = board(), p = install(g, 'recon_drone'), trap = install(g, 'project_junebug', 'new')
    trap.counters.advancement = 1
    run(g).server = trap.server!
    for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
    exercise(g.access(trap), d => d.side === 'corp' ? yes(d) : d.focus === p ? amount(n)(d) : pass(d))
    assert.equal(g.runner.hand.length, n)
    assert.equal(g.runner.credits, 30 - n)
    assert.equal(p.zone, n ? 'discard' : 'installed')
    assert.equal(trap.zone, 'installed')
  }
})

test('A successful Archivist trace gives no bad publicity if Flip Switch stays installed', () => {
  const g = board()
  install(g, 'the_archivist')
  const p = install(g, 'flip_switch'), answer = answerFor(p)
  g.corp.credits = 6
  exercise(g.emit('score', scored(g, 'azef_protocol')), d => d.side === 'corp' ? amount(3)(d) : answer.choose(d))
  answer.check()
  assert.equal(g.corp.credits, 3)
  assert.equal(g.corp.badPub, 0)
  assert.equal(p.zone, 'installed')
})

test('Tallie can keep quiet after a black ops play', () => {
  const g = board(), p = install(g, 'tallie_perrault'), answer = answerFor(p)
  g.runner.tags = 1
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  g.active = 'corp'
  exercise(g.play(add(g, 'scorched_earth')), answer.choose)
  answer.check()
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.runner.tags, 1)
})

test('Declining PAD Tap for the first Corp income spends its opportunity for the turn', () => {
  const g = board(), p = install(g, 'pad_tap'), answer = answerFor(p)
  g.active = 'corp'
  exercise(g.play(add(g, 'hedge_fund')), answer.choose)
  answer.check()
  exercise(g.play(add(g, 'hedge_fund')), yes)
  assert.equal(g.runner.credits, 30)
  assert.equal(g.corp.credits, 38)
})

test('Comet lets the Runner keep a playable event for later', () => {
  const g = board(), p = install(g, 'comet'), answer = answerFor(p)
  const event = add(g, 'sure_gamble')
  exercise(g.play(add(g, 'sure_gamble')), answer.choose)
  answer.check()
  assert.equal(event.zone, 'hand')
  assert.equal(g.runner.credits, 34)
})

test('Bookmark or Capstone can select zero cards after spending a click', () => {
  for (const id of ['bookmark', 'capstone']) {
    const g = board(), p = install(g, id), t = add(g, id), answer = answerFor(p)
    use(g, p, answer.choose)
    answer.check()
    assert.equal(g.runner.clicks, 3)
    assert.deepEqual(g.runner.hand, [t])
    assert.equal(g.hosted(p).length, 0)
  }
})

test('Security Chip can boost a Cloud breaker without boosting a second one', () => {
  const g = board(), p = install(g, 'security_chip')
  const a = install(g, 'gs_shrike_m2'), b = install(g, 'gs_sherman_m3')
  run(g)
  const first = g.strength(a), second = g.strength(b)
  use(g, p, d => positionAt(d).choice.choose === 'boost-breaker' ? pick(d, a) : decline(d))
  assert.ok(g.strength(a) > first)
  assert.equal(g.strength(b), second)
  assert.equal(p.zone, 'discard')
})

test('Declining the extra E3 break leaves Rototurret’s end-the-run subroutine intact', () => {
  const g = board(), p = install(g, 'e3_feedback_implants'), answer = answerFor(p)
  const mimic = install(g, 'mimic')
  live(g, 'rototurret', 'hq')
  let paid = false
  exercise(g.makeRun('hq'), d => {
    if (!paid && d.phase === 'encounter-ice' && d.options.some(o => /^Break 1/.test(o.label))) {
      paid = true
      return pick(d, /^Break 1/)
    }
    return answer.choose(d)
  })
  answer.check()
  assert.equal(mimic.zone, 'installed')
  assert.ok(!g.flags.success)
  assert.equal(g.runner.credits, 29)
})

test('Boomerang can stay in the heap after breaking ice on a successful run', () => {
  const g = board()
  live(g, 'ice_wall', 'rd')
  const p = install(g, 'boomerang')
  const deck = g.runner.deck.map(t => t.uid)
  exercise(g.makeRun('rd'), d => {
    const i = d.options.findIndex(o => o.card === p.uid && o.kind !== 'select')
    return d.phase === 'encounter-ice' && i >= 0 ? i : pass(d)
  })
  assert.equal(p.zone, 'discard')
  assert.equal(g.flags['success:rd'], 1)
  assert.deepEqual(g.runner.deck.map(t => t.uid), deck)
})

test('Patron and Security Testing may skip naming a server and breach as normal', () => {
  for (const id of ['patron', 'security_testing']) {
    const g = board(), p = install(g, id), agenda = add(g, 'hostile_takeover')
    const answer = answerFor(p, d => pick(d, /skip|decline|no server/i))
    exercise(g.emit('turnStart'), answer.choose)
    answer.check()
    exercise(g.makeRun('hq'), pass)
    assert.ok(g.runner.scored.includes(agenda))
    assert.equal(g.runner.credits, 30)
    assert.equal(g.runner.hand.length, 0)
  }
})

test('Hannah may choose the second remote and decline its extra run cost', () => {
  const g = board(), p = install(g, 'hannah_wheels_pilintra')
  const agenda = install(g, 'hostile_takeover', 'new')
  const tax = live(g, 'cold_site_server', 'new')
  tax.counters.power = 1
  const answer = answerFor(p, d => positionAt(d).choice.choose === 'run-server'
    ? pick(d, /2/) : decline(d))
  use(g, p, answer.choose)
  answer.check()
  assert.ok(!g.flags['ran:' + tax.server])
  assert.equal(agenda.zone, 'installed')
  assert.equal(g.runner.tags, 0, 'a run that never began is not unsuccessful')
  assert.equal(g.runner.clicks, 4)
  assert.equal(g.runner.credits, 30)
})

test('Poison Vial may stop after one additional break even with another subroutine available', () => {
  const g = board(), p = install(g, 'poison_vial'), ice = live(g, 'pharos', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  r.subs[0].broken = true
  const ability = registry.poison_vial.abilities!(g, p, 'runner', 'encounter-ice')[0]
  exercise(ability.exec!(), d => pick(d, 'Done'))
  assert.equal(p.counters.power, 2)
  assert.equal(r.subs.filter(s => s.broken).length, 2)
  assert.ok(!r.subs[2].broken)
})

test('Beth pays only the reward for the Corp’s exact credit band', () => {
  for (const [bank, credit, card, click] of [
    [4, 0, 0, 0], [5, 1, 0, 0], [9, 1, 0, 0], [10, 0, 1, 0], [14, 0, 1, 0], [15, 0, 0, 1],
  ]) {
    const g = board()
    install(g, 'beth_kilrain_chang')
    g.corp.credits = bank
    exercise(g.emit('turnStart'))
    assert.deepEqual([g.runner.credits, g.runner.hand.length, g.runner.clicks], [30 + credit, card, 4 + click])
  }
})

test('Ice Analyzer spends its credit on a program but not on hardware', () => {
  const g = board(), p = install(g, 'ice_analyzer')
  live(g, 'ice_wall', 'rd')
  g.runner.credits = 1
  const program = add(g, 'corroder'), hardware = add(g, 'rabbit_hole')
  assert.equal(g.canInstall(hardware), false)
  exercise(g.install(program), pass)
  assert.equal(program.zone, 'installed')
  assert.equal(p.counters.credit, 0)
  assert.equal(g.runner.credits, 0)
})

test('Oracle May can name a Corp type or Identity to deliberately trash the top card', () => {
  for (const guess of ['Agenda', 'Asset', 'Ice', 'Operation', 'Upgrade', 'Identity']) {
    const g = board(), p = install(g, 'oracle_may')
    const top = add(g, 'sure_gamble', 'deck')
    use(g, p, d => pick(d, guess))
    assert.equal(top.zone, 'discard')
    assert.equal(g.runner.credits, 30)
    assert.equal(g.runner.clicks, 3)
    assert.ok(g.project('corp').log.some(line => line.includes(top.card.title)))
  }
})

test('Older Oracle May predictions keep the original four options and their order', () => {
  const g = board(), p = install(g, 'oracle_may'), t = add(g, 'imp', 'deck')
  Object.assign(g, { cardPoolVersion: 5 })
  use(g, p, d => {
    assert.deepEqual(d.options.map(o => o.label), ['Event', 'Program', 'Resource', 'Hardware'])
    return 1
  })
  assert.equal(t.zone, 'hand')
  assert.equal(g.runner.credits, 32)
})

test('Security Chip can boost zero Cloud icebreakers, without refunding its trash cost', () => {
  for (const legacy of [false, true]) {
    const g = board(), p = install(g, 'security_chip')
    if (legacy) Object.assign(g, { cardPoolVersion: 5 })
    const a = install(g, 'gs_shrike_m2'), b = install(g, 'corroder')
    run(g)
    const first = g.strength(a), second = g.strength(b)
    use(g, p, d => {
      assert.equal(d.options.some(o => o.mode === 'decline'), !legacy)
      return legacy ? pick(d, b) : decline(d)
    })
    assert.equal(g.strength(a), first)
    if (legacy) assert.ok(g.strength(b) > second)
    else assert.equal(g.strength(b), second)
    assert.equal(p.zone, 'discard')
  }
})
