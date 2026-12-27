import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { board, nextActionView, playDrop } from '../../ui/table/board.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'

const samples = examples('nextAction')

test('Planning an advance on an ambush cannot take its paid rez, even with Quick Play', () => {
  const trap = { uid: '86UT8AlWwvFZes', id: 'urtica_cipher', server: 'remote1' }
  const replacement = { uid: '4Fm3phWnDRyggb', id: 'nico_campaign' }
  const paid = samples.view('planning-advance-ambush-cannot-take/paid')
  const next = nextActionView(paid)!
  const site = paid.servers.find(s => s.id === trap.server)!
  const now = board(paid, paid.actions).plays.get(trap.uid)!
  const later = board(next, next.actions).plays.get(trap.uid)!
  assert.deepEqual(now.map(a => a.kind), ['rez'])
  assert.deepEqual(later.map(a => a.kind), ['advance'])
  assert.deepEqual(paid.unavailable![trap.uid].map(a => a.kind), ['advance'])
  assert.deepEqual(next.unavailable![trap.uid].map(a => a.kind), ['rez'])
  assert.equal(cardIntent(paid, site.root[0], now, { quick: true })?.action, undefined)
  assert.equal(cardIntent(next, site.root[0], later, { quick: true })?.action, later[0])
  const hand = next.corp.hand.find(f => f.uid === replacement.uid)!
  const installHere = board(next, next.actions, hand).targets.get(site.id)!
  assert.deepEqual(installHere.serverInstall?.required, [trap.uid])
  assert.ok(next.actions.every(a => a.key.startsWith('next/')))
  assert.equal(nextActionView(samples.view('planning-advance-ambush-cannot-take/runner')), undefined)
  assert.equal(nextActionView(next), undefined)
})

test('Planning a run exposes the quoted server and play drops without the current paid plays', () => {
  const lunch = { uid: '86UT8AlWwvFZes', id: 'no_free_lunch' }
  const event = { uid: '4Fm3phWnDRyggb', id: 'sure_gamble' }
  const paid = samples.view('planning-run-exposes-the-quoted/paid')
  const next = nextActionView(paid)!
  const menu = board(next, next.actions)
  assert.ok(board(paid, paid.actions).plays.has(lunch.uid))
  assert.equal(menu.plays.has(lunch.uid), false)
  assert.equal(menu.targets.get('rd')?.kind, 'run')
  assert.equal(playDrop(next, next.actions, event.uid)?.kind, 'play')
  assert.equal(nextActionView(samples.view('planning-run-exposes-the-quoted/runner')), undefined)
  assert.equal(nextActionView(samples.view('planning-run-exposes-the-quoted/corp')), undefined)
})
