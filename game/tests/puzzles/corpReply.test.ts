import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { decline, move, start } from './play.ts'

const p = findPuzzle('match-point')!

function installAkhet(g: Match, replace = false) {
  move(g, 'play', 'key_performance_indicators')
  move(g, a => a.mode === 'install-ice-for-free')
  move(g, a => a.server === 'remote1')
  if (replace) move(g, 'select', 'flyswatter')
  else move(g, decline)
}

function placeCounter(g: Match) {
  move(g, a => a.mode === 'place-1-advancement-counter')
  move(g, 'select', 'lightning_laboratory')
}

test('In Match Point each breaker steals the final two points against the other plan’s defense', () => {
  const breakers = []
  for (const preferred of [0, 1]) {
    const g = start(p, false, preferred)
    installAkhet(g)
    placeCounter(g)
    move(g, 'end-turn')
    const breaker = g.rig[0].id
    breakers.push(breaker)
    if (breaker === 'cleaver') {
      move(g, 'rez', 'akhet')
      move(g, 'continue')
    } else {
      move(g, 'continue')
      move(g, 'rez', 'flyswatter')
    }
    move(g, 'continue')
    assert.equal(g.runner.scored.at(-1)?.id, 'lightning_laboratory')
    assert.equal(g.winner, 'runner')
  }
  assert.deepEqual(breakers.sort(), ['cleaver', 'unity'])
})

test('Match Point punishes keeping either piece of ice alone', () => {
  for (const preferred of [0, 1]) for (const replace of [false, true]) {
    const g = start(p, false, preferred)
    if (replace) {
      installAkhet(g, true)
      placeCounter(g)
    } else move(g, 'advance', 'lightning_laboratory')
    move(g, 'end-turn')
    assert.equal(g.rig[0].id, replace ? 'cleaver' : 'unity')
    move(g, 'rez', replace ? 'akhet' : 'flyswatter')
    move(g, 'continue')
    assert.equal(g.winner, 'runner')
    assert.equal(g.winCondition, 'points')
  }
})

test('Taking credits instead of advancing in Match Point lets Cleaver deny the needed counter', () => {
  for (const preferred of [0, 1]) {
    const g = start(p, false, preferred)
    installAkhet(g)
    move(g, a => a.mode === 'gain-2-credits')
    move(g, 'end-turn')
    assert.equal(g.rig[0].id, 'cleaver')
    move(g, 'continue')
    move(g, 'rez', 'flyswatter')
    move(g, 'continue')
    for (let i = 0; i < 3; i++) move(g, 'advance', 'lightning_laboratory')
    move(g, 'end-turn')
    assert.equal(g.winner, 'runner')
    assert.equal(g.winCondition, 'turnEnded')
  }
})
