import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import type { Piece } from '../../engine/api.ts'
import type { Action } from '../../types.ts'
import { actions, branches, move, ruleAt } from './driver.ts'

type Pick = (a: Action) => boolean
export const opt = (yes: boolean): Pick => a => a.answer === yes
export const target = (p: Piece): Pick => a => a.card === p.uid
export const mode = (value: string | number): Pick => a => a.mode === value
export const label = (re: RegExp): Pick => a => re.test(a.label)
export const decline: Pick = a => a.answer === false || a.mode === 'decline' || a.mode === 'done'

export function choose(g: Match, pick: Pick) {
  const options = actions(g)
  const chosen = options.find(pick)
  if (!chosen) throw Error(JSON.stringify([g.decisionState().choice, options.map(o => [o.label, o.mode])]))
  move(g, chosen)
}

// Pass ordinary timing windows, but never silently resolve a printed choice.
export function proceed(g: Match) {
  for (let n = 0; n < 40; n++) {
    const { card, choose: question } = g.decisionState().choice
    if (card || question === 'action') return
    const next = actions(g).find(a => a.kind === 'continue' || a.access === 'leave' ||
      question === 'bid' && a.mode === 0)
    if (!next) return
    move(g, next)
  }
  throw Error('Unexpected timing loop')
}

export function answer(g: Match, root: Piece, pick: Pick) {
  proceed(g)
  assert.equal(ruleAt(g).split('/')[0], root.id, actions(g).map(o => o.label).join(' / '))
  choose(g, pick)
}

export function attack(g: Match, root: Piece) {
  g.active = 'runner'
  start(g)
  choose(g, a => a.kind === 'run' && a.server === root.server)
}

export function finish(g: Match) {
  proceed(g)
  assert.equal(g.decisionState().choice.choose, 'action')
  assert.equal(g.run, undefined)
}

export function begin(g: Match) {
  choose(g, a => a.kind === 'keep')
  choose(g, a => a.kind === 'keep')
  proceed(g)
}

export function start(g: Match) {
  begin(g)
  assert.equal(g.decisionState().choice.choose, 'action')
}

export function branch(g: Match, root: Piece, category: string) {
  proceed(g)
  const { rule, answers } = branches(g)
  const action = answers.get(category)
  assert.ok(rule.startsWith(root.id + '/') && action, rule + ' offered ' + [...answers.keys()].join(', '))
  move(g, action)
}

export function rezRoot(g: Match, root: Piece) {
  choose(g, a => a.kind === 'rez' && a.card === root.uid)
}

export function use(g: Match, root: Piece, tag = /./) {
  choose(g, a => a.kind === 'ability' && a.card === root.uid && tag.test(a.label))
}

// Stop before the requested paid option or access. This never auto-answers
// card questions, including an interrupt raised by passing priority.
export function during(g: Match, pick: Pick) {
  for (let n = 0; n < 32; n++) {
    if (actions(g).some(pick)) return choose(g, pick)
    choose(g, a => a.kind === 'continue')
  }
  throw Error('Option did not become available')
}

// Tracking of certain events depends on the starting deck list.
export function withCorpCard(id: string) {
  const corp = decks['starter-corp']
  return new Match('listeners', { ...corp, cards: { ...corp.cards, [id]: 1 } }, decks['starter-runner'])
}

// Resolve dependent choices only while that printed ability is pending.
export function pending(g: Match, source: Piece, name: string) {
  const { choice } = g.decisionState()
  return choice.card === source.id && choice.choose === name
}
