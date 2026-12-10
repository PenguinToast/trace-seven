import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { leave, move, start, steal } from './play.ts'

test('installing both copies after the purge gets past Kessleroid but leaves too little for Bellona', () => {
  for (const early of [false, true]) {
    const g = start(findPuzzle('incubation')!)
    move(g, early ? 'play' : 'credit')
    move(g, 'end-turn')
    if (early) assert.equal(g.rig.find(p => p.id === 'botulus')!.counters.virus, 1)
    move(g, 'play', 'botulus')
    move(g, early ? 'credit' : 'play')
    move(g, 'credit')
    move(g, 'run', undefined, 'remote1')
    move(g, 'ability', 'botulus')
    move(g, 'choice')
    move(g, 'ability', 'botulus')
    move(g, 'continue')
    assert.equal(g.runner.credits, early ? 5 : 4)
    assert.equal(g.project('runner').actions.some(steal), early)
    move(g, early ? steal : leave)
    if (!early) move(g, 'end-turn')
    assert.equal(g.winCondition, early ? 'puzzleSolved' : 'turnEnded')
  }
})

test('Musical Chairs also works HQ first if Simulchip is saved until after the purge', () => {
  for (const wait of [false, true]) {
    const g = start(findPuzzle('musical-chairs')!)
    const proceed = () => move(g, 'continue')
    const swap = (barrier: string) => {
      move(g, 'choice', 'cordyceps')
      move(g, 'select', 'tithe')
      move(g, 'select', barrier)
    }
    move(g, 'run', undefined, 'hq')
    proceed()
    proceed()
    proceed()
    swap('palisade')
    move(g, 'end-turn')
    if (wait) proceed()
    move(g, 'ability', 'simulchip')
    move(g, 'select', 'cordyceps')
    assert.equal(g.rig.find(p => p.id === 'cordyceps')!.counters.virus ?? 0, wait ? 2 : 0)
    move(g, 'draw')
    move(g, 'draw')
    move(g, 'run', undefined, 'archives')
    proceed()
    proceed()
    if (wait) swap('kessleroid')
    move(g, 'run', undefined, 'remote1')
    proceed()
    proceed()
    move(g, 'dynamic-ability', 'endurance')
    proceed()
    proceed()
    if (wait) {
      proceed()
      move(g, steal)
    } else move(g, 'end-turn')
    assert.equal(g.winCondition, wait ? 'puzzleSolved' : 'turnEnded')
  }
})
