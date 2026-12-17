import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { exercise, start } from '../rulings/corpRulingsHelpers.ts'

function lastClick(ice: string, matchPoint = false) {
  const decks = { corp: library['adv-hb'], runner: library['adv-shaper'] }
  const g = new Match('last-click purge', decks.corp, decks.runner)
  for (const f of g.corp.hand.slice()) g.move(f, 'deck')
  const inDeck = (id: string) => g.corp.deck.find(f => f.id === id)!
  const bass = inDeck('bass_ch1r180g4')
  const agenda = inDeck('project_ingatan')
  exercise(g.install(bass, 'new', Infinity))
  exercise(g.install(agenda, 'new', Infinity))
  g.move(inDeck('seamless_launch'), 'hand')
  g.move(inDeck(ice), 'deck')
  const conduit = g.runner.deck.concat(g.runner.hand).find(f => f.id === 'conduit')!
  exercise(g.install(conduit, undefined, Infinity))
  conduit.counters.virus = 5
  g.runner.credits = 2
  g.runner.extraPoints = g.goal - 2
  if (matchPoint) g.corp.extraPoints = g.goal - 2
  g.check()
  start(g)
  const memory = { corp: {}, runner: {} }
  for (let i = 0; i < 32 && !g.winner && g.active === 'corp'; i++) {
    const side = g.actingSeat
    const list = decks[side === 'corp' ? 'runner' : 'corp'].cards
    const { action } = decide(g.project(side), 'hard', memory[side], list)
    g.apply(side, action.key)
  }
  assert.ok(g.corp.scored.includes(agenda))
  return { g, bass, conduit }
}

test('After scoring, Bass and a distinct fourth action clear a lethal Conduit through non-stopping ice', () => {
  const { g, bass, conduit } = lastClick('bumi_1_0')
  assert.equal(g.active, 'runner')
  assert.equal(g.corp.credits, 0)
  assert.ok(g.corp.discard.includes(bass))
  assert.equal(conduit.counters.virus ?? 0, 0)
})

test('Keep Bass when a funded stop or a winning score already answers the threat', () => {
  const { g, bass } = lastClick('palisade')
  assert.ok(!bass.rezzed && g.installed('corp').includes(bass))
  assert.ok(g.servers.find(s => s.id === 'rd')!.ice.some(f => f.id === 'palisade'))
  assert.equal(lastClick('bumi_1_0', true).g.winner, 'corp')
})
