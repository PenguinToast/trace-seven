import assert from 'node:assert/strict'
import test from 'node:test'
import { earnedAchievements } from '../../achievements.ts'
import { basics } from '../../engine/actions.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

const seats = {
  runner: { name: 'Runner', owner: 'runner', ready: true },
  corp: { name: 'Corp', owner: 'corp', ready: true },
}

test('A three-central turn can qualify both Runner goals with one last-click, last-card gamble', () => {
  const g = fixture()
  const gamble = add(g, 'sure_gamble')
  add(g, 'hedge_fund')
  add(g, 'offworld_office', 'discard')
  add(g, 'offworld_office', 'discard')
  g.runner.credits = 5
  for (const server of ['hq', 'rd', 'archives'])
    play(basics(g, 'runner', []).find(o => o.kind === 'run' && o.server === server)!.exec!())
  const before = g.project('runner')
  play(basics(g, 'runner', []).find(o => o.kind === 'play' && o.card === gamble.uid)!.exec!())
  const after = g.frame()
  const match = { seats, revision: 17 }
  // Neither the public play nor its prerequisites need a log window.
  for (const v of [before, after.runner]) {
    v.log = []
    delete v.logMessages
    delete v.logCount
    delete v.events
  }
  assert.deepEqual(earnedAchievements(match, before, after, g.moveOutcomes), { runner: ['full_house', 'all_in'] })
  for (const scored of [before.runner.scored.slice(1), [...before.runner.scored, before.runner.scored[0]]])
    assert.deepEqual(earnedAchievements(match, { ...before, runner: { ...before.runner, scored } }, after, g.moveOutcomes), { runner: ['all_in'] })
  assert.equal(earnedAchievements(match, after.runner, after), undefined, 'cannot reuse a previous play')
  for (const runner of [
    { ...before.runner, credits: 6 }, { ...before.runner, clicks: 2 },
    { ...before.runner, hand: before.runner.hand.concat(before.runner.hand) },
  ]) assert.equal(earnedAchievements(match, { ...before, runner, centralRuns: ['hq', 'rd'] }, after, g.moveOutcomes), undefined)
  for (const practice of [{ puzzle: 'test' }, { chapter: 1 }, { runId: 'lessons' },
    { seats: { ...seats, runner: { ...seats.runner, owner: 'AI' } } }])
    assert.equal(earnedAchievements({ ...match, ...practice }, before, after, g.moveOutcomes), undefined)
})

test('Triple lock needs a rezzed piece on each central. Bull run cannot span turns.', () => {
  const g = fixture()
  add(g, 'send_a_message', 'discard')
  play(basics(g, 'runner', []).find(o => o.kind === 'run' && o.server === 'archives')!.exec!())
  assert.equal(g.runner.points, 3)
  g.active = 'corp'
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'rd')
  const last = put(g, 'palisade', 'archives')
  const match = { seats, revision: 0 }
  const fund = () => {
    const hedge = add(g, 'hedge_fund')
    const before = g.project('corp')
    const start = g.moveOutcomes.length
    play(basics(g, 'corp', []).find(o => o.kind === 'play' && o.card === hedge.uid)!.exec!())
    const outcomes = g.moveOutcomes.slice(start)
    match.revision++
    if (match.revision === 3)
      assert.deepEqual(earnedAchievements(structuredClone(match),
        { ...before, runner: { ...before.runner, points: before.corp.points + 2 } }, g.frame(), outcomes), { corp: ['triple_lock'] })
    return earnedAchievements(match, before, g.frame(), outcomes)
  }
  assert.equal(fund(), undefined)
  g.turn++
  play(g.rez(last, Infinity))
  assert.deepEqual(fund(), { corp: ['triple_lock'] })
  assert.deepEqual(fund(), { corp: ['bull_run', 'triple_lock'] })
})

test('Full palette counts installed programs on ice, but not facedown or stored cards or the click lost to the event', () => {
  const g = fixture()
  rez(g, 'palisade', 'hq')
  put(g, 'botulus')
  put(g, 'docklands_pass')
  put(g, 'unity')
  const commission = add(g, 'creative_commission')
  g.runner.clicks = 1
  const before = g.project('runner')
  play(basics(g, 'runner', []).find(o => o.card === commission.uid && o.kind === 'play')!.exec!())
  const goals = () => earnedAchievements({ seats, revision: 3 }, before, g.frame(), g.moveOutcomes)
  assert.deepEqual(goals(), { runner: ['full_palette'] })
  before.runner.clicks = 2
  assert.equal(goals(), undefined)
  before.runner.clicks = 1
  const botulus = before.servers.find(s => s.id === 'hq')!.ice[0].hosted![0]
  botulus.facedown = true
  assert.equal(goals(), undefined)
  delete botulus.facedown
  botulus.hostedState = 'held'
  assert.equal(goals(), undefined)
})

test('Nothing to lose uses the grip before the Corp chooses money or cards', () => {
  for (const answer of [0, 1]) {
    const g = fixture()
    g.runner.tags = 1
    const strike = add(g, 'wildcat_strike')
    const before = g.project('runner')
    play(g.play(strike), () => answer)
    const goals = () => earnedAchievements({ seats, revision: 4 }, before, g.frame(), g.moveOutcomes)
    assert.deepEqual(goals(), { runner: ['nothing_to_lose'] })
    before.runner.tags = 0
    assert.equal(goals(), undefined)
    before.runner.tags = 1
    before.runner.hand.push({ uid: 'other' })
    assert.equal(goals(), undefined)
  }
})

test('Junk bonds requires exactly seven credits and two bad publicity before the payout', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.credits = 7
  g.corp.badPub = 2
  const fund = add(g, 'vulture_fund')
  const before = g.project('corp')
  play(g.play(fund))
  const goals = () => earnedAchievements({ seats, revision: 5 }, before, g.frame(), g.moveOutcomes)
  assert.deepEqual(goals(), { corp: ['junk_bonds'] })
  before.corp.badPub = 1
  assert.equal(goals(), undefined)
  before.corp.badPub = 3
  before.corp.credits = 8
  assert.equal(goals(), undefined)
})

test('Hat trick needs the third Jeitinho finish, even when the acting view belongs to the Corp', () => {
  const g = fixture()
  for (let n = 1; n <= 3; n++, g.serial += 2) {
    put(g, 'jeitinho')
    for (const server of ['hq', 'rd', 'archives']) g.flags['success:' + server] = 1
    const before = g.project('corp')
    const score = () => play(g.emit('turnEnd'))
    if (n === 3) assert.throws(score, () => g.winner === 'runner')
    else score()
    const frame = g.frame()
    if (n === 3) {
      const award = frame.corp.events!.findLast(e => e.kind === 'score')!
      assert.equal(award.action?.id, 'jeitinho')
      assert.deepEqual(frame.runner.resultAction, award.action)
      assert.deepEqual(frame.corp.logMessages!.findLast(l => l.kind === 'result')?.cause, { kind: 'entry', at: award.at })
    }
    assert.deepEqual(earnedAchievements({ seats, revision: n }, before, frame), n === 3 ? { runner: ['hat_trick'] } : undefined)
    assert.equal(earnedAchievements({ seats, revision: n }, frame.corp, frame), undefined)
  }
})

test('Cold calculation uses the source and grip on the fatal damage receipt', () => {
  for (const grip of [2, 3, 4]) {
    const g = fixture()
    g.active = 'corp'
    g.runner.tags = 1
    for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
    const operation = add(g, 'end_of_the_line')
    const before = g.project('corp')
    const hit = () => play(g.play(operation))
    if (grip < 4) assert.throws(hit, () => g.winner === 'corp')
    else hit()
    const after = g.frame()
    const qualify = () => earnedAchievements({ seats, revision: 8 }, before, after)
    assert.deepEqual(qualify(), grip === 3 ? { corp: ['cold_calculation'] } : undefined)
    if (after.corp.flatline?.kind === 'damage') {
      after.corp.flatline = { ...after.corp.flatline, source: 'orbital_superiority' }
      assert.equal(qualify(), undefined)
    }
  }
})

test('Ground control needs the Orbital flatline one point from the Runner goal, even with competing score effects', () => {
  for (const end of ['orbital', 'grid', 'two-short', 'corp-points']) {
    const g = fixture()
    g.active = 'corp'
    // The starter goal is six, so the Runner needs five points here.
    g.addToScore(add(g, 'offworld_office'), 'runner')
    g.addToScore(add(g, end === 'two-short' ? 'offworld_office' : 'send_a_message'), 'runner')
    if (end === 'corp-points') {
      g.addToScore(add(g, 'offworld_office'))
      g.addToScore(add(g, 'offworld_office'))
    }
    const agenda = put(g, 'orbital_superiority', 'new')
    agenda.counters.advancement = g.advancement(agenda)
    if (end === 'grid') rez(g, 'djupstad_grid', agenda.server)
    else g.runner.tags = 1
    const before = g.project('corp')
    assert.throws(() => play(g.score(agenda)), () => g.winner === 'corp')
    const after = g.frame()
    assert.equal(after.corp.winCondition, end === 'corp-points' ? 'points' : 'flatline')
    assert.deepEqual(earnedAchievements({ seats, revision: 9 }, before, after),
      end === 'orbital' ? { corp: ['ground_control'] } : undefined)
  }
})

test('Only a fresh Chastushka sabotage taking a card from R&D qualifies for Burn after reading', () => {
  for (const hq of [3, 4]) {
    const g = fixture()
    for (let i = 0; i < hq; i++) add(g, 'hedge_fund')
    g.corp.deck.length = 1
    const event = add(g, 'chastushka')
    const before = g.project('runner')
    play(g.play(event))
    const after = g.frame()
    const match = { seats, revision: 7 }
    assert.deepEqual(earnedAchievements(match, before, after, g.moveOutcomes), hq === 3 ? { runner: ['burn_after_reading'] } : undefined)
    assert.equal(earnedAchievements(match, after.runner, after), undefined)
    if (hq === 3) {
      assert.equal(g.corp.deck.length, 0)
      assert.throws(() => play(g.draw('corp', 1)), () => g.winCondition === 'exhaustion')
      assert.deepEqual(g.project('runner').logMessages!.findLast(l => l.kind === 'result')?.cause,
        { kind: 'rule', rule: 'draw' })
    }
  }
})
