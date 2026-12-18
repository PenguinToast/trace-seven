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
  assert.deepEqual(earnedAchievements(match, before, after), { runner: ['full_house', 'all_in'] })
  for (const scored of [before.runner.scored.slice(1), [...before.runner.scored, before.runner.scored[0]]])
    assert.deepEqual(earnedAchievements(match, { ...before, runner: { ...before.runner, scored } }, after), { runner: ['all_in'] })
  assert.equal(earnedAchievements(match, after.runner, after), undefined, 'cannot reuse a previous play')
  for (const runner of [
    { ...before.runner, credits: 6 }, { ...before.runner, clicks: 2 },
    { ...before.runner, hand: before.runner.hand.concat(before.runner.hand) },
  ]) assert.equal(earnedAchievements(match, { ...before, runner, centralRuns: ['hq', 'rd'] }, after), undefined)
  for (const practice of [{ puzzle: 'test' }, { chapter: 1 }, { runId: 'lessons' },
    { seats: { ...seats, runner: { ...seats.runner, owner: 'AI' } } }])
    assert.equal(earnedAchievements({ ...match, ...practice }, before, after), undefined)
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
    play(basics(g, 'corp', []).find(o => o.kind === 'play' && o.card === hedge.uid)!.exec!())
    match.revision++
    if (match.revision === 3)
      assert.deepEqual(earnedAchievements(structuredClone(match),
        { ...before, runner: { ...before.runner, points: before.corp.points + 2 } }, g.frame()), { corp: ['triple_lock'] })
    return earnedAchievements(match, before, g.frame())
  }
  assert.equal(fund(), undefined)
  g.turn++
  play(g.rez(last, Infinity))
  assert.deepEqual(fund(), { corp: ['triple_lock'] })
  assert.deepEqual(fund(), { corp: ['bull_run', 'triple_lock'] })
})
