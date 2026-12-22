import test from 'node:test'
import assert from 'node:assert/strict'
import { accessQuota } from '../../engine/access.ts'
import { canRez } from '../../engine/rez.ts'
import { reopen } from '../engine/restore.ts'
import { exercise, fixture, install, live, pass, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Older runs keep stacked HQ and R&D bonuses and a spent ice rez across two saves', () => {
  const g = fixture()
  g.active = 'runner'
  install(g, 'ice_wall', 'rd')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  g.flags.blackHat = 4
  g.run!.flags.emp = 0
  const restored = reopen(g)
  for (const game of [restored, reopen(restored)]) {
    assert.equal(accessQuota(game, 'hq'), 5)
    assert.equal(accessQuota(game, 'rd'), 5)
    assert.equal(accessQuota(game, 'archives'), 1)
    assert.equal(canRez(game, game.servers.find(s => s.id === 'rd')!.ice[0]), false)
  }
})

test('A spent click refund cannot trigger a second time after loading an old position', () => {
  const g = fixture()
  const asset = live(g, 'jeeves_model_bioroids')
  start(g)
  asset.marks.jeevesTurn = g.serial
  const game = reopen(g)
  for (let i = 0; i < 3; i++) step(game, 'credit')
  assert.equal(game.corp.clicks, 0)
})

test('A saved Şifr penalty survives an identity change and expires at the next Runner turn', () => {
  const g = fixture()
  g.active = 'runner'
  start(g)
  g.runner.identity.marks.sifr = 1
  const game = reopen(g)
  game.switchIdentity('iain_stirling_retired_spook')
  assert.equal(game.handSize('runner'), 4)
  exercise(game.beginTurn('corp', game.corp), pass)
  assert.equal(game.handSize('runner'), 4)
  exercise(game.beginTurn('runner', game.runner), pass)
  assert.equal(game.handSize('runner'), 5)
})
