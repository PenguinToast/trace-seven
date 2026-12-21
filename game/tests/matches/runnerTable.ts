import assert from 'node:assert/strict'
import type { Match } from '../../engine.ts'
import { choiceValue, type Piece } from '../../engine/api.ts'
import type { Action } from '../../types.ts'
import { add } from '../rulings/rigCases.ts'
import { fixture, start, step } from '../rulings/corpRulingsHelpers.ts'
import { actions, branches, move } from './driver.ts'

export function board(id: string, zone: 'deck' | 'hand' = 'hand') {
  const g = fixture()
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  g.corp.hand.length = 0
  step(g, 'end-turn')
  for (const side of ['runner', 'corp'] as const) {
    g[side].credits = 30
    g[side].hand.length = g[side].deck.length = 0
    for (let i = 0; i < 8; i++) add(g, side === 'corp' ? 'hedge_fund' : 'sure_gamble', 'deck')
  }
  g.runner.clicks = 6
  const e = add(g, id, zone)
  return { g, e, balance: g.runner.credits - (e.card.cost ?? 0) }
}

type Pick = string | number | Piece | ((a: Action) => boolean)

// For optional nested decisions, specify which answers to use if the
// question comes up. Each is available once. This strategy stops on
// returning to priority in the action phase, never spending another click.
export const whenOffered = (...responses: Pick[]) => ({ responses })
type Step = Pick | ReturnType<typeof whenOffered>

function requested(g: Match, list: Action[], pick: Pick) {
  if (typeof pick === 'function') return list.find(pick)
  if (typeof pick === 'object') return list.find((a) => a.kind !== 'rez' && a.card === pick.uid)

  const named = branches(g).answers.get(String(pick))
  if (named) return named
  // Some choices, such as run destinations, have a private rule value
  // and only a projected key. Always submit the real key through move().
  const index = g['current'].options.findIndex((o) => o[choiceValue] === pick || o.mode === pick)
  if (index >= 0) {
    const key = g.wireKey(index)
    return list.find((a) => a.key === key)
  }
  return list.find(
    (a) => a.amountOffer?.value === pick || a.mode === pick || a.kind === pick || a.server === pick,
  )
}

// Pass priority between scripted answers. An unexpected menu with more
// than one choice must fail instead of silently choosing the first option.
export function finish(g: Match, ...picks: Step[]) {
  for (let steps = 0; picks.length || (!g.winner && g.project(g.actingSeat).phase !== 'action'); steps++) {
    assert.ok(!g.winner && steps < 100, 'Unresolved decisions')
    const list = actions(g)
    const pick = picks[0]
    let next
    if (typeof pick === 'object' && 'responses' in pick) {
      assert.equal(picks.length, 1, 'Conditional answers finish an action')
      if (g.project(g.actingSeat).phase === 'action') return
      for (let i = 0; i < pick.responses.length; i++) {
        next = requested(g, list, pick.responses[i])
        if (next) {
          pick.responses.splice(i, 1)
          break
        }
      }
    } else if (pick !== undefined) {
      next = requested(g, list, pick)
      if (next) picks.shift()
    }
    const answer =
      next ?? list.find((a) => a.kind === 'continue') ?? (list.length === 1 ? list[0] : undefined)
    if (!answer) {
      const { rule, answers } = branches(g)
      const expected = typeof pick === 'object' ? ('id' in pick ? pick.id : 'follow-up') : (pick ?? 'action')
      assert.fail(
        rule +
          ' expected ' +
          expected +
          ' among ' +
          [...answers.keys()] +
          ' (' +
          list.map((a) => a.label).join(', ') +
          ')',
      )
    }
    move(g, answer)
  }
}

// Cards are arranged after the Runner turn opens. Refresh the action offer
// to include those fixture cards before submitting any real moves.
export function refresh(g: Match) {
  g['next'](-1)
}

export function play(g: Match, e: Piece, ...picks: Step[]) {
  refresh(g)
  move(g, (a) => a.kind === 'play' && a.card === e.uid)
  finish(g, ...picks)
}

export function run(g: Match, server: string, ...answers: Step[]) {
  move(g, (a) => a.kind === 'run' && a.server === server)
  finish(g, ...answers)
}

export function endTurn(g: Match, ...choices: Step[]) {
  const clicks = g[g.actingSeat].clicks
  for (let n = 0; n < clicks; n++) move(g, (a) => a.kind === 'credit')
  move(g, (a) => a.kind === 'end-turn')
  finish(g, ...choices)
}

export const either = [false, true]

export const ask = (yes: boolean) => (yes ? 'yes' : 'no')

export const take = (yes: boolean, p: Piece) => (yes ? p : 'decline')

export const success = (g: Match) => {
  for (const site of ['hq', 'rd', 'archives']) g.flags['success:' + site] = 1
  g.flags.success = 3
}

export const trash = (a: Action) => a.access === 'trash'

export function denyRez(g: Match) {
  while (g.run) {
    assert.ok(actions(g).every((a) => a.kind !== 'rez'))
    move(g, (a) => a.kind === 'continue' || a.access === 'steal')
  }
}

export const use = (id: string) => (a: Action) => a.kind === 'ability' && a.id === id
