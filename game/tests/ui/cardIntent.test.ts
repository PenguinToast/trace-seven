import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Action, BreakQuote } from '../../types.ts'

import { board } from '../../ui/table/board.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'
import { add, agenda, fixture, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Cohort Guidance Program distinguishes trashing from HQ from revealing the same title in Archives', () => {
  const g = fixture()
  const asset = live(g, 'cohort_guidance_program')
  const held = add(g, 'petty_cash')
  const archived = add(g, 'petty_cash', 'discard')
  archived.faceup = false
  step(g, 'keep')
  step(g, 'keep')
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const intent = (uid: string) => {
    const plays = menu.plays.get(uid)!
    return cardIntent(v, menu.cards.get(plays[0])!, plays, { quick: true })!
  }
  assert.equal(intent(held.uid).trash, true)
  const reveal = intent(archived.uid)
  assert.equal(reveal.trash, false)
  g.apply('corp', reveal.action!.key)
  assert.equal(archived.faceup, true)
  assert.equal(held.zone, 'hand')
  assert.equal(asset.counters.advancement, 1)
})

test('A ready agenda keeps overadvancement available, even when a lesson only shows Score', () => {
  const g = fixture()
  const card = agenda(g, 'luminal_transubstantiation')
  start(g)
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const plays = menu.plays.get(card.uid)!
  const score = plays.find(a => a.kind === 'score')!
  const advance = plays.find(a => a.kind === 'advance')!
  const face = menu.cards.get(score)!
  assert.equal(cardIntent(v, face, plays, { quick: true })!.action, undefined)
  assert.equal(cardIntent(v, face, [score], { quick: true, taught: score })!.action, undefined)
  const options = board(v, v.actions, face)
  assert.ok(options.primary.includes(score) && options.primary.includes(advance))
  g.apply('corp', advance.key)
  assert.equal(card.counters.advancement, 4)
  assert.equal(card.zone, 'installed')
})

test('Choosing an expendable card keeps both the install targets and the HQ ability available', () => {
  const g = fixture()
  const card = add(g, 'slash_and_burn_agriculture')
  install(g, 'urtica_cipher', 'new')
  start(g)
  const v = g.project('corp')
  const face = v.corp.hand.find(f => f.uid === card.uid)!
  const plays = board(v, v.actions).plays.get(card.uid)!
  const intent = cardIntent(v, face, plays, { quick: true, inHand: true })!
  assert.equal(intent.action, undefined)
  assert.equal(intent.badge, 'Install / Expend')
  const options = board(v, v.actions, face)
  assert.equal(options.targets.size, 2)
  const expend = options.primary.find(a => a.kind === 'expend')!
  g.apply('corp', expend.key)
  assert.equal(card.zone, 'discard')
})

test('Score cards can spend counters in one click but forfeiting is always a separate choice', () => {
  const g = fixture()
  scored(g, 'false_lead')
  const edition = scored(g, 'remastered_edition', 1)
  install(g, 'urtica_cipher', 'new')
  start(g)
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const intent = (id: string, quick: boolean) => {
    const face = v.corp.scored.find(f => f.id === id)!
    return cardIntent(v, face, menu.plays.get(face.uid)!, { quick, scored: true })!
  }
  assert.equal(intent('false_lead', true).action, undefined)
  assert.equal(intent('remastered_edition', false).action, undefined)
  g.apply('corp', intent('remastered_edition', true).action!.key)
  assert.equal(edition.counters.agenda, 0)
  assert.equal(g.corp.scored.length, 2)
})

test('A selected break replaces the full-break shortcut without paying for the other rows', () => {
  const start = findPuzzle('pressure-test')!
  const puzzle = { ...start, runner: { ...start.runner, credits: 10 } }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('break-options', corp, runner, undefined, puzzle)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const v = g.project('runner')
  const face = v.rig.find(f => f.id === 'cleaver')!
  const plays = board(v, v.actions).plays.get(face.uid)!
  const full = cardIntent(v, face, plays, { quick: true })!
  assert.equal(full.action?.dynamic, 'auto-pump-and-break')
  assert.ok(full.alternatives)
  const sources = plays.filter((a): a is Action & { breakQuote: BreakQuote } => !!a.breakQuote)
  const selected = cardIntent(v, face, plays, { quick: true, picked: 2, sources })!
  assert.ok(selected.partial)
  const a = selected.action!
  g.record('runner', a.key, { breakPlan: { ice: a.breakQuote!.ice, subs: [1, 2] } })
  assert.deepEqual(g.run!.subs.map(s => s.broken), [false, true, true])
  assert.equal(g.runner.credits, 5)
})
