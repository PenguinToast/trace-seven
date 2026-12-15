import test from 'node:test'
import assert from 'node:assert/strict'
import { basics } from '../../engine/actions.ts'
import { handReason } from '../../engine/playPlan.ts'
import { needClicks, needCredits } from '../../engine/requirements.ts'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

test('A direct play needs the action click as well as any extra clicks; a granted play needs only the extra clicks', () => {
  const g = fixture()
  const op = add(g, 'corporate_hospitality')
  const offered = () => basics(g, 'corp', []).some(o => o.card === op.uid)
  g.corp.clicks = 1
  assert.ok(g.canPlay(op))
  assert.deepEqual(handReason(g, op), needClicks(2, 1))
  assert.equal(offered(), false)
  live(g, 'synchrocyclotron')
  assert.equal(handReason(g, op), undefined)
  assert.ok(offered())
})

test('Install requirements apply the best available host discount and require a legal host for a trojan', () => {
  const g = fixture()
  const artist = add(g, 'the_artist'), trojan = add(g, 'botulus')
  install(g, 'hackerspace')
  g.runner.clicks = 1
  g.runner.credits = 2
  assert.equal(g.canInstall(artist), false)
  assert.deepEqual(handReason(g, artist), needCredits(3, 2))
  assert.ok(g.canInstall(artist, 1))
  assert.equal(handReason(g, trojan)?.key, 'No eligible ice')
  install(g, 'palisade', 'hq')
  assert.equal(handReason(g, trojan), undefined)
  g.runner.credits++
  assert.equal(handReason(g, artist), undefined)
  const offers = basics(g, 'runner', [])
  assert.ok(offers.some(o => o.card === artist.uid && o.rigHosts?.[0].cost === 3))
  assert.ok(offers.some(o => o.card === trojan.uid && o.iceHosts?.length))
})
