import assert from 'node:assert/strict'
import test from 'node:test'
import { positionAt } from '../../engine/effects.ts'
import { registry } from '../../registry.ts'
import { board, add, exercise, install, live, pick, pass, use, yes } from '../rulings/legacyBoardHelpers.ts'
import { answerFor, decline } from './rigChoiceHelpers.ts'

test('Counter Surveillance can pay to access an agenda in either HQ or Archives', () => {
  for (const name of ['HQ', 'Archives']) {
    const g = board(), p = install(g, 'counter_surveillance')
    const prize = add(g, 'project_atlas', name === 'HQ' ? 'hand' : 'discard')
    g.runner.tags = 1
    use(g, p, d => d.phase === 'choice' ? pick(d, name, '1', prize) : pass(d))
    assert.ok(g.runner.scored.includes(prize))
    assert.equal(g.runner.credits, 29)
    assert.equal(p.zone, 'discard')
  }
})

test('Patron and Security Testing replace only the first breach of their chosen central', () => {
  for (const id of ['patron', 'security_testing']) for (const site of ['archives', 'rd']) {
    const g = board()
    install(g, id)
    const prize = add(g, 'hostile_takeover', site === 'rd' ? 'deck' : 'discard')
    exercise(g.emit('turnStart'), d => pick(d, site === 'rd' ? 'R&D' : 'Archives'))
    exercise(g.makeRun(site), pass)
    assert.equal(g.runner.scored.length, 0)
    assert.equal(g.runner.credits, id === 'security_testing' ? 32 : 30)
    assert.equal(g.runner.hand.length, id === 'patron' ? 2 : 0)
    exercise(g.makeRun(site), pass)
    assert.ok(g.runner.scored.includes(prize))
  }
})

test('Temüjin can pay on HQ and Archives, but only at the chosen server', () => {
  for (const site of ['hq', 'archives']) {
    const g = board(), p = add(g, 'temujin_contract')
    exercise(g.install(p), d => pick(d, site === 'hq' ? 'HQ' : 'Archives'))
    const before = g.runner.credits
    exercise(g.makeRun('rd'), pass)
    assert.equal(g.runner.credits, before)
    exercise(g.makeRun(site), pass)
    assert.equal(g.runner.credits, before + 4)
    assert.equal(p.counters.credit, 16)
  }
})

test('Severnius can trade two grip cards for a second HQ access', () => {
  const g = board(), p = install(g, 'severnius_stim_implant')
  const a = add(g, 'sure_gamble'), b = add(g, 'corroder')
  add(g, 'hostile_takeover')
  add(g, 'project_atlas')
  use(g, p, d => d.phase === 'choice' ? pick(d, '2', a, b, 'HQ') : pass(d))
  assert.equal(g.runner.points, 3)
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
})

test('Bankhar replaces end-the-run only at the chosen server or nowhere if declined', () => {
  for (const site of ['archives', 'remote1', 'none']) {
    const g = board(), p = install(g, 'tsakhia_bankhar_gantulga')
    const prize = install(g, 'hostile_takeover', 'new')
    add(g, 'sure_gamble')
    for (const server of ['hq', 'rd', 'archives', prize.server!]) live(g, 'ice_wall', server)
    const answer = answerFor(p, d => site === 'none' ? decline(d)
      : pick(d, site === 'archives' ? 'Archives' : 'Server 1'))
    exercise(g.emit('turnStart'), answer.choose)
    answer.check()
    for (const server of ['hq', 'rd', 'archives', prize.server!]) {
      exercise(g.makeRun(server), pass)
      assert.equal(!!g.flags['success:' + server], site === server)
    }
    assert.equal(g.runner.hand.length, site === 'none' ? 1 : 0)
    assert.equal(g.runner.scored.includes(prize), site === 'remote1')
  }
})

test('Declining Top Hat preserves the extra R&D Interface access', () => {
  const g = board(), p = install(g, 'top_hat')
  install(g, 'r_d_interface')
  add(g, 'project_atlas', 'deck')
  add(g, 'hostile_takeover', 'deck')
  exercise(g.makeRun('rd'), answerFor(p).choose)
  assert.equal(g.runner.points, 3)
})

test('Looking with Find the Truth is private, and declining Motivation reveals no stack card', () => {
  const g = board(), truth = install(g, 'find_the_truth'), motivation = install(g, 'motivation')
  const hidden = add(g, 'corroder', 'deck'), target = add(g, 'biotic_labor', 'deck')
  exercise(g.emit('turnStart'), answerFor(motivation).choose)
  exercise(g.makeRun('hq'), answerFor(truth, yes).choose)
  for (const side of ['runner', 'corp'] as const) {
    const log = g.project(side).log.join(' ')
    assert.equal(log.includes(target.card.title), side === 'runner')
    assert.ok(!log.includes(hidden.card.title))
  }
  assert.equal(g.corp.deck[0], target)
  assert.equal(g.runner.deck[0], hidden)
})

test('One No One Home can prevent the tag but still take Snare’s full net damage', () => {
  const g = board(), p = install(g, 'no_one_home')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  exercise(registry.snare.ambush!(g, add(g, 'snare')), yes)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.winner, undefined)
})

test('Rabbit Hole can fail to find a copy after opting to search', () => {
  const g = board(), p = add(g, 'rabbit_hole'), t = add(g, 'rabbit_hole', 'deck'), uid = t.uid
  exercise(g.install(p), d => positionAt(d).choice.choose === 'install-card' ? decline(d) : yes(d))
  assert.equal(p.zone, 'installed')
  assert.equal(t.zone, 'deck')
  assert.notEqual(t.uid, uid)
  assert.equal(g.runner.credits, 28)
})

test('Declining Deep Red leaves the installed Rook unhosted and spends no click', () => {
  const g = board(), p = install(g, 'deep_red')
  live(g, 'ice_wall', 'rd')
  const rook = add(g, 'rook'), answer = answerFor(p)
  exercise(g.install(rook), answer.choose)
  answer.check()
  assert.equal(rook.zone, 'installed')
  assert.equal(rook.host, undefined)
  assert.equal(g.runner.clicks, 4)
})

test('Declining GameDragon at turn start keeps the existing host and its strength bonus', () => {
  const g = board(), a = install(g, 'corroder'), b = install(g, 'gordian_blade')
  const before = [g.strength(a), g.strength(b)]
  const dragon = add(g, 'gamedragon_pro')
  exercise(g.install(dragon), d => pick(d, a))
  const answer = answerFor(dragon)
  exercise(g.emit('turnStart'), answer.choose)
  answer.check()
  assert.equal(dragon.host, a)
  assert.deepEqual([g.strength(a), g.strength(b)], [before[0] + 1, before[1]])
})

test('Declining Patchwork pays full cost and preserves the discount for a second install', () => {
  const g = board(), p = install(g, 'patchwork')
  const a = add(g, 'corroder'), b = add(g, 'gordian_blade'), cost = add(g, 'sure_gamble')
  exercise(g.install(a), answerFor(p).choose)
  assert.equal(cost.zone, 'hand')
  assert.equal(g.runner.credits, 28)
  exercise(g.install(b), d => pick(d, cost))
  assert.equal(cost.zone, 'discard')
  assert.equal(g.runner.credits, 26)
})
