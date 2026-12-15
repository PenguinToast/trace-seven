import assert from 'node:assert/strict'
import test from 'node:test'
import { board, nextActionView, playDrop } from '../../ui/table/board.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'
import { add, fixture, install, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Planning an advance on an ambush cannot take its paid rez, even with Quick Play', () => {
  const g = fixture()
  const trap = install(g, 'urtica_cipher', 'new')
  const replacement = add(g, 'nico_campaign')
  install(g, 'stoneship_chart_room')
  step(g, 'keep')
  step(g, 'keep')
  step(g, 'continue')
  const paid = g.project('corp')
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
  assert.equal(nextActionView(g.project('runner')), undefined)
  assert.equal(nextActionView(next), undefined)
})

test('Planning a run exposes the quoted server and play drops without the current paid plays', () => {
  const g = fixture()
  g.active = 'runner'
  scored(g, 'false_lead')
  const lunch = install(g, 'no_free_lunch')
  const event = add(g, 'sure_gamble')
  start(g)
  step(g, 'credit')
  step(g, 'credit')
  const paid = g.project('runner')
  const next = nextActionView(paid)!
  const menu = board(next, next.actions)
  assert.ok(board(paid, paid.actions).plays.has(lunch.uid))
  assert.equal(menu.plays.has(lunch.uid), false)
  assert.equal(menu.targets.get('rd')?.kind, 'run')
  assert.equal(playDrop(next, next.actions, event.uid)?.kind, 'play')
  step(g, 'continue')
  assert.equal(nextActionView(g.project('runner')), undefined)
  assert.equal(nextActionView(g.project('corp')), undefined)
})
