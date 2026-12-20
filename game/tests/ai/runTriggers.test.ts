import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { launch } from '../../ai/runner/passage.ts'
import { rezReplies } from '../../ai/runner/remoteOdds.ts'
import { rezFee } from '../../engine/rez.ts'
import { cardHints } from '../../registry.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

test('A second pass on an unrezzed host returns the click program. Rezzing to stop the run denies all pass and jack rewards', () => {
  for (const stop of [false, true]) {
    const g = fixture(), wall = put(g, 'ice_wall', 'hq')
    const damage = rez(g, 'georgia_emelyov')
    const clicks = put(g, 'pichacao'), cash = put(g, 'kyuban'), jack = put(g, 'au_revoir')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    g.runner.clicks = 1
    g.runner.credits = 0
    const reward = cardHints[clicks.id]!.passHost!
    const income = cardHints[cash.id]!.passHost!.credits! + cardHints[jack.id]!.jackIncome!
    const hit = cardHints[damage.id]!.failedRunNet!
    function visit(rezWall: boolean) {
      const run = g['clickActions']('runner').find(o => o.server === 'hq')!
      play(run.exec!(), d => {
        const take = d.options.findIndex(o => o.kind === 'jack-out' ||
          rezWall && o.kind === 'rez' && o.card === wall.uid)
        return take < 0 ? next(d) : take
      })
    }
    visit(false)
    assert.equal(wall.rezzed, false)
    assert.equal(g.runner.clicks, reward.clicks)
    assert.equal(g.runner.credits, income)
    assert.equal(g.runner.hand.length, 2 - hit)
    assert.equal(clicks.zone, 'installed')

    visit(stop)
    const passes = stop ? 1 : 2
    const returned = !stop && !!reward.returnOnRepeat
    assert.equal(wall.rezzed, stop)
    assert.equal(g.runner.clicks, passes * reward.clicks! - 1)
    assert.equal(g.runner.credits, passes * income)
    // The returned program may itself be lost to the run-end damage.
    assert.equal(clicks.zone !== 'installed', returned)
    assert.equal(g.runner.hand.length, 2 - 2 * hit + Number(returned))
  }
})

test('Running Interference adds the printed price without doubling another tax', () => {
  const g = fixture(), wall = put(g, 'ice_wall', 'hq')
  put(g, 'xanadu')
  const event = add(g, 'running_interference')
  g.corp.credits = 3
  const x = context(g.project('runner'), 'hard', {})
  const p = launch(x, x.server('hq')!, event.id)!
  assert.deepEqual([...rezReplies(p, new Map([['ice_wall', 1], ['tollbooth', 1]]))],
    [{ id: 'ice_wall', fee: 3 }, undefined])
  play(g.play(event), d => {
    const take = d.options.findIndex(o => o.kind === 'rez' && o.card === wall.uid || o.server === 'hq')
    return take < 0 ? next(d) : take
  })
  assert.ok(wall.rezzed)
  assert.equal(g.corp.credits, 0)
})

test('Other servers and scored counters can bring a hidden guard within the Corp budget', () => {
  for (const id of ['reverb', 'ivik', 'next_diamond']) {
    const g = fixture(), guard = put(g, id, 'hq')
    rez(g, 'next_bronze', 'rd')
    put(g, 'ice_wall', 'rd')
    const discount = add(g, 'braintrust')
    g.move(discount, 'scored')
    discount.counters.agenda = 1
    const fee = rezFee(g, guard)
    g.corp.credits = fee
    const x = context(g.project('runner'), 'hard', {})
    const p = launch(x, x.server('hq')!)!
    assert.deepEqual([...rezReplies(p, new Map([[id, 1], ['tollbooth', 0]]))], [{ id, fee }, undefined])
  }
})

test('An optional forfeit can defeat a plan that assumes a broke Corp must leave the ice dark', () => {
  const g = fixture()
  const guard = put(g, 'tithonium', 'hq')
  g.corp.credits = 0
  function replies() {
    const x = context(g.project('runner'), 'hard', {})
    return [...rezReplies(launch(x, x.server('hq')!)!, new Map([[guard.id, 1]]))]
  }
  assert.deepEqual(replies(), [undefined])
  g.move(add(g, 'offworld_office'), 'scored')
  assert.deepEqual(replies(), [null, undefined])
  play(g.rez(guard))
  assert.ok(guard.rezzed)
  assert.equal(g.corp.scored.length, 0)
})
