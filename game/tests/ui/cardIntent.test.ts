import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Action, BreakQuote } from '../../types.ts'

import type { Slot } from '../../puzzles/types.ts'
import { board } from '../../ui/table/board.ts'
import { canBuffer } from '../../ui/table/repeatAction.ts'
import { reopen } from '../engine/restore.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'
import { add, agenda, fixture, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'
import { deal, run, until } from '../matches/resourceBoard.ts'

test('An unseen access card identifies its public root slot and accesses that copy', () => {
  const g = deal([], [], { servers: [{ id: 'remote1', root: ['anoetic_void', 'snare'] }] })
  run(g, 'remote1')
  until(g, () => g.decisionState().choice.choose === 'access-order')
  const v = g.project('runner')
  const menu = board(v, v.actions)
  const picks = v.actions.map(a => cardIntent(v, menu.cards.get(a)!, [a], { quick: true })!)
  assert.deepEqual(picks.map(p => p.note), ['Access · Server 1 · root 1', 'Access · Server 1 · root 2'])
  g.apply('runner', picks[1].action!.key)
  assert.equal(g.actingSeat, 'corp')
  assert.deepEqual(g.decisionState().choice, { choose: 'spring-trap', card: 'snare' })
})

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

test('A ready agenda without an overadvancement bonus shortcuts Score and keeps Advance in review', () => {
  const g = fixture()
  const card = agenda(g, 'luminal_transubstantiation')
  start(g)
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const plays = menu.plays.get(card.uid)!
  const score = plays.find(a => a.kind === 'score')!
  const advance = plays.find(a => a.kind === 'advance')!
  const face = menu.cards.get(score)!
  const quick = cardIntent(v, face, plays, { quick: true })!
  assert.equal(quick.action, score)
  assert.equal(quick.alternatives, true)
  assert.equal(cardIntent(v, face, plays, { quick: false })!.action, undefined)
  assert.equal(cardIntent(v, face, [advance], { quick: true, taught: advance })!.action, undefined)
  assert.ok(board(v, v.actions, face).primary.includes(advance))
  g.apply('corp', quick.action!.key)
  assert.equal(card.zone, 'scored')
})

test('Agendas that reward extra advancement always review Score, even when it is the only play', () => {
  const g = fixture()
  const card = agenda(g, 'project_atlas')
  start(g)
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const plays = menu.plays.get(card.uid)!
  const score = plays.find(a => a.kind === 'score')!
  const advance = plays.find(a => a.kind === 'advance')!
  const face = menu.cards.get(score)!
  assert.equal(cardIntent(v, face, plays, { quick: true })!.action, undefined)
  assert.equal(cardIntent(v, face, [score], { quick: true })!.action, undefined)
  assert.equal(cardIntent(v, face, [score], { quick: true, taught: score })!.action, undefined)
  const options = board(v, v.actions, face)
  assert.ok(options.primary.includes(score) && options.primary.includes(advance))
  g.apply('corp', advance.key)
  assert.equal(card.counters.advancement, 4)
  assert.equal(card.zone, 'installed')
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
  g.apply('runner', a.key, { breakPlan: { ice: a.breakQuote!.ice, subs: [1, 2] } })
  assert.deepEqual(g.run!.subs.map(s => s.broken), [false, true, true])
  assert.equal(g.runner.credits, 5)
})

function encounter(ice: string, rig: Slot[]) {
  const start = findPuzzle('pressure-test')!
  const puzzle = { ...start, rig, servers: [{ id: 'hq', ice: [ice] }], runner: { ...start.runner, credits: 10, deck: ['cleaver'] } }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('card-intent', corp, runner, undefined, puzzle)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  if (g.project('runner').phase === 'approach-ice')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'continue')!.key)
  assert.equal(g.project('runner').phase, 'encounter-ice')
  return g
}

test('Leech spends exactly one virus on the encountered ice and keeps review available', () => {
  const g = encounter('pharos', [{ id: 'leech', counters: { virus: 2 } }, 'self_modifying_code'])
  const [leech, code] = g.rig
  const ice = g.run!.ice!
  for (const left of [1, 0]) {
    const v = g.project('runner')
    const menu = board(v, v.actions)
    const face = v.rig.find(f => f.uid === leech.uid)!
    const plays = menu.plays.get(face.uid)!
    const quick = cardIntent(v, face, plays, { quick: true })!
    assert.equal(quick.action, plays[0])
    assert.deepEqual(quick.boardPrice?.counter, { type: 'virus', count: 1 })
    assert.equal(cardIntent(v, face, plays, { quick: false })!.action, undefined)
    assert.equal(cardIntent(v, face, plays, { quick: true, picked: 1 })!.action, undefined)
    const alternate = { ...v, actions: [...v.actions, { ...plays[0], key: 'another', secondary: true }] }
    assert.equal(cardIntent(alternate, face, plays, { quick: true })!.action, undefined)
    const smc = v.rig.find(f => f.uid === code.uid)!
    const search = cardIntent(v, smc, menu.plays.get(code.uid)!, { quick: true })!
    assert(search.action && !canBuffer(v, search.action))
    assert.deepEqual(search.boardPrice, { trash: true, credits: 2 })
    g.apply('runner', quick.action!.key)
    assert.equal(leech.counters.virus, left)
    assert.equal(g.strength(ice), 3 + left)
  }
  assert.ok(!g.project('runner').actions.some(a => a.card === leech.uid))
})

test('Revolver offers counters directly but never defaults to trash after the last counter', () => {
  const g = encounter('karuna', [{ id: 'revolver', counters: { power: 1 } }])
  g.apply('runner', g.project('runner').actions.find(a => a.dynamic === 'pump')!.key)
  const intent = () => {
    const v = g.project('runner')
    const face = v.rig.find(f => f.id === 'revolver')!
    const plays = board(v, v.actions).plays.get(face.uid)!
    const sources = plays.filter((a): a is Action & { breakQuote: BreakQuote } => !!a.breakQuote)
    return cardIntent(v, face, plays, { quick: true, picked: 1, sources })!
  }
  const selected = intent()
  assert.equal(selected.action!.abilityMode, 'power')
  assert.match(selected.note, /1 power counter/)
  g.apply('runner', selected.action!.key, { breakPlan: { ice: g.run!.ice!.uid, subs: [0] } })
  const empty = intent()
  assert.equal(empty.action, undefined)
  assert.equal(empty.trash, true)
})

test('A Corp asset can gain or store credits directly when only a click is due', () => {
  for (const [id, stored] of [['capital_investors', 0], ['marked_accounts', 3], ['reboot_marked_accounts', 4]] as const) {
    const g = fixture()
    const p = live(g, id)
    start(g)
    const v = g.project('corp'), menu = board(v, v.actions)
    const plays = menu.plays.get(p.uid)!
    const intent = cardIntent(v, menu.cards.get(plays[0])!, plays, { quick: true })!
    assert.ok(intent.action?.singleClick, id)
    assert.deepEqual(intent.boardPrice, { clicks: 1 }, id)
    g.apply('corp', intent.action.key)
    assert.equal(g.corp.clicks, v.corp.clicks - 1)
    assert.equal(g.corp.credits, v.corp.credits + (stored ? 0 : 2))
    assert.equal(p.counters.credit ?? 0, stored)
  }
})

test('Only fully priced compound abilities can shortcut a deliberate tap, never a queued repeat', () => {
  for (const [id, price] of [
    ['magnum_opus', 'simple'], ['zona_sul_shipping', 'simple'],
    ['technical_writer', { clicks: 1, trash: true }], ['gorman_drip_v1', { clicks: 1, trash: true }],
    ['hemorrhage', { clicks: 1, counter: { type: 'virus', count: 2 } }],
    ['self_modifying_code', { credits: 2, trash: true }],
    ['reclaim', { clicks: 1, trash: true, grip: 1 }],
    ['kati_jones', 'review'], ['zer0', 'review'],
  ] as const) {
    const g = fixture()
    g.active = 'runner'
    const p = install(g, id)
    if (['technical_writer', 'zona_sul_shipping', 'kati_jones'].includes(id)) p.counters.credit = 3
    if (['gorman_drip_v1', 'hemorrhage'].includes(id)) p.counters.virus = 3
    start(g)
    const v = g.project('runner'), menu = board(v, v.actions)
    const plays = menu.plays.get(p.uid)!
    assert.equal(plays.length, id === 'kati_jones' ? 2 : 1, id)
    const intent = cardIntent(v, menu.cards.get(plays[0])!, plays, { quick: true })!
    assert.equal(plays.some(a => a.singleClick), price === 'simple', id)
    assert.equal(canBuffer(v, plays[0]), price === 'simple', id)
    assert.equal(intent.action, price === 'review' ? undefined : plays[0], id)
    if (typeof price === 'object') assert.deepEqual(intent.boardPrice, price, id)
    if (id === 'technical_writer') {
      const match = reopen(g)
      assert.deepEqual(match.project('runner').actions.find(a => a.key === plays[0].key), plays[0])
      match.apply('runner', plays[0].key)
      assert.equal(match.runner.clicks, v.runner.clicks - 1)
      assert.equal(match.runner.credits, v.runner.credits + 3)
      assert(match.runner.discard.some(t => t.uid === p.uid))
    }
  }
})

test('A compound counter price cannot authorize a shortcut when another card can pay', () => {
  const g = fixture()
  g.active = 'runner'
  const p = install(g, 'hemorrhage')
  p.counters.virus = 2
  install(g, 'hivemind').counters.virus = 1
  start(g)
  const v = g.project('runner'), menu = board(v, v.actions)
  const [play] = menu.plays.get(p.uid)!
  assert(play.terms?.boardPrice && !play.quickAbility)
  assert(!cardIntent(v, menu.cards.get(play)!, [play], { quick: true })!.action)
})
