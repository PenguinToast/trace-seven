import test from 'node:test'
import assert from 'node:assert/strict'
import { findPuzzle } from '../../puzzles/index.ts'
import { move, start, leave } from './play.ts'

const deal = (id: string) => start(findPuzzle(id)!)

test('Side Channel requires the named upgrade even if Carnivore can trash another remote', () => {
  for (const target of ['nico_campaign', 'djupstad_grid']) {
    const g = deal('side-channel')
    move(g, 'play', 'pinhole_threading')
    move(g, /^Archives$/)
    move(g, 'continue')
    move(g, 'select', target)
    move(g, /Carnivore/)
    move(g, 'select', 'jailbreak')
    assert.equal(g.runner.hand.length, 0)
    assert.equal(g.corp.discard[0].id, target)
    if (target === 'nico_campaign') move(g, 'end-turn')
    else {
      const end = g.project('runner')
      const trash = end.events!.findLast(e => e.kind === 'trash' && e.id === target)!
      assert.deepEqual(end.logMessages!.findLast(l => l.kind === 'result')?.cause, { kind: 'entry', at: trash.at })
    }
    assert.equal(g.winner, target === 'nico_campaign' ? 'corp' : 'runner')
  }
})

test('Stress Fracture needs the second Leech counter to destroy the remote barrier', () => {
  const g = deal('stress-fracture')
  move(g, 'run', undefined, 'archives')
  move(g, 'continue')
  move(g, 'run', undefined, 'remote1')
  move(g, /Take 1 tag/, 'arruaceiras_crew')
  move(g, 'ability', 'leech')
  assert.ok(!g.project('runner').actions.some(a => a.id === 'arruaceiras_crew'))
  move(g, 'ability', 'leech')
  move(g, 'ability', 'arruaceiras_crew')
  assert.equal(g.corp.discard[0].id, 'palisade')
  assert.equal(g.winner, 'runner')
})

test('Trashing a matching copy from R&D does not destroy the installed target', () => {
  const p = findPuzzle('stress-fracture')!
  const g = start({
    ...p, clicks: 1, rig: ['stargate'],
    corp: { ...p.corp, deck: ['palisade', 'tithe', 'hedge_fund'] },
  })
  move(g, 'ability', 'stargate')
  move(g, 'continue')
  move(g, 'choice', 'palisade')
  assert.equal(g.corp.discard[0].id, 'palisade')
  move(g, 'end-turn')
  assert.equal(g.winner, 'corp')
})

test('Controlled Burn counts the installed upgrade, the ice and all three cards in the remote', () => {
  for (const useGourmand of [false, true]) {
    const g = deal('controlled-burn')
    move(g, 'play', 'charm_offensive')
    move(g, 'continue')
    move(g, 'choice', 'the_red_room')
    move(g, useGourmand ? /Gourmand/ : leave)
    move(g, 'select', 'pharos')
    move(g, 'ability', 'light_the_fire')
    if (!useGourmand) {
      assert.equal(g.winCondition, 'flatline')
      assert.equal(g.winner, 'corp')
      continue
    }
    assert.equal(g.runner.credits, 3)
    move(g, 'dynamic-ability', 'cleaver')
    move(g, 'continue')
    assert.equal(g.corp.discard.length, 6) // One copy of Pharos started in Archives.
    assert.equal(g.winner, 'runner')
  }
})

test('Paid in Full spends the identity payout on the tagged Runner’s hardware', () => {
  const g = deal('paid-in-full')
  move(g, 'advance', 'drago_ivanov')
  move(g, 'ability', 'drago_ivanov')
  move(g, /Gain 2/)
  move(g, 'play', 'retribution')
  move(g, 'select', 'pennyshaver')
  assert.equal(g.winner, 'corp')
})

test('Margin Call must drain enough credits to prevent Game Over rescues', () => {
  for (const both of [false, true]) {
    const g = deal('margin-call')
    move(g, 'play', 'bigger_picture')
    move(g, /Give 1 tag/)
    move(g, 'play', 'bigger_picture')
    move(g, /Remove tags/)
    move(g, both ? /^Remove 2/ : /^Remove 1/)
    move(g, 'play', 'game_over')
    move(g, /^hardware/)
    if (!both) move(g, 'end-turn')
    assert.equal(g.winner, both ? 'corp' : 'runner')
    assert.equal(g.rig.some(p => p.card.type === 'hardware'), !both)
  }
})

test('Open Pit ignores sacrificed Corp ice and requires a target for each half of Colossus', () => {
  for (const trade of ['cleaver', 'carnivore']) {
    const g = deal('open-pit')
    move(g, 'play', 'trust_operation')
    move(g, 'select', 'the_class_act')
    move(g, 'select', 'ansel_2_0')
    move(g, /^HQ$/)
    move(g, 'play', 'business_as_usual')
    move(g, /^Place 1 advancement/)
    move(g, 'select', 'colossus')
    move(g, 'select', 'kimberlite_field')
    move(g, 'score', 'kimberlite_field')
    move(g, 'select', 'ansel_2_0')
    move(g, 'select', trade)
    move(g, 'play', 'unleash')
    move(g, /^Trash 1 installed program/)
    if (trade === 'carnivore') move(g, 'select', 'cleaver')
    move(g, 'select', 'red_team')
    if (trade === 'cleaver') move(g, 'end-turn')
    assert.equal(g.winner, trade === 'cleaver' ? 'runner' : 'corp')
  }
})
