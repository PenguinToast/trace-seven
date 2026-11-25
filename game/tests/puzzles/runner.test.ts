import test from 'node:test'
import assert from 'node:assert/strict'
import { runnerPuzzles } from '../../puzzles/runner.ts'
import { start, move } from './play.ts'

const attempt = (id: string) => start(runnerPuzzles.find((p) => p.id === id)!)

test('Cover Charge accepts different ways to earn the toll, including empty Archives', () => {
  for (const central of [/^Archives$/, /^HQ$/]) {
    const g = attempt('cover-charge')
    move(g, 'play', 'clean_getaway')
    move(g, central)
    move(g, 'continue')
    if (g.project('runner').phase === 'access') move(g, /Leave/)
    move(g, 'run', undefined, 'remote1')
    move(g, 'continue')
    move(g, /Pay 5/)
    move(g, (a) => !!a.card && !a.id)
    move(g, /Steal/)
    assert.equal(g.winner, 'runner')
  }
})

test('Change of Address counts two separate steals after Tāo swaps the ice', () => {
  const g = attempt('change-of-address')
  move(g, 'run', undefined, 'hq')
  move(g, 'dynamic-ability', 'unity')
  move(g, 'continue')
  move(g, /Steal/)
  assert.equal(g.winner, undefined)
  move(g, 'select', 'flyswatter')
  move(g, 'run', undefined, 'remote1')
  move(g, 'dynamic-ability', 'unity')
  move(g, 'continue')
  move(g, /Steal/)
  assert.equal(g.winner, 'runner')
})

test('Third from the Top reaches a buried agenda by trashing and then using Conduit', () => {
  const g = attempt('third-from-the-top')
  move(g, 'run', undefined, 'rd')
  move(g, 'dynamic-ability', 'cleaver')
  move(g, 'continue')
  move(g, /Gourmand/)
  move(g, /Yes/)
  move(g, 'ability', 'conduit')
  move(g, 'dynamic-ability', 'cleaver')
  move(g, 'continue')
  move(g, /Leave/)
  move(g, /Steal/)
  assert.equal(g.winner, 'runner')
})

test('Seed Money finances a breaker and a final-click steal against the Corp bot', () => {
  const g = attempt('seed-money')
  move(g, 'play', 'jailbreak')
  move(g, /^HQ$/)
  move(g, 'continue')
  move(g, /Jailbreak/)
  for (let i = 0; i < 3; i++) move(g, /Leave/)
  move(g, /Yes/)
  move(g, 'ability', 'pennyshaver')
  move(g, 'play', 'mutual_favor')
  move(g, 'select', 'carmen')
  move(g, /Yes/)
  move(g, 'run', undefined, 'remote1')
  move(g, 'dynamic-ability', 'carmen')
  move(g, 'continue')
  move(g, /Steal/)
  assert.equal(g.winner, 'runner')
})

test('Pressure Test trades a tag for the last credit needed to steal twice with Deep Dive', () => {
  const g = attempt('pressure-test')
  move(g, 'ability', 'red_team')
  move(g, /^Archives$/)
  move(g, 'continue')
  move(g, 'run', undefined, 'rd')
  move(g, 'continue')
  move(g, /Leave/)
  move(g, 'play', 'overclock')
  move(g, /^HQ$/)
  move(g, /strength/, 'cleaver')
  move(g, /strength/, 'cleaver')
  move(g, /^Break/, 'cleaver')
  move(g, /End the run/)
  move(g, /End the run/)
  move(g, 'continue')
  move(g, 'continue')
  move(g, /Leave/)
  assert.deepEqual([g.runner.tags, g.runner.clicks, g.runner.credits], [1, 2, 2])
  move(g, 'play', 'deep_dive')
  for (const agenda of ['offworld_office', 'orbital_superiority']) {
    move(g, 'select', agenda)
    move(g, /Steal/)
  }
  assert.equal(g.runner.points, 7)
  assert.equal(g.winner, 'runner')
})
