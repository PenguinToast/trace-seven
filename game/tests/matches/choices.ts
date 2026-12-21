import assert from 'node:assert/strict'
import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { add, start } from '../rulings/corpRulingsHelpers.ts'
import { actions, branches, move, ruleAt } from './driver.ts'

export function answer(g: Match, ...steps: (string | number | RegExp | Piece)[]) {
  for (const step of steps) {
    const { answers, rule } = branches(g)
    const branch = typeof step === 'string' ? answers.get(step) : undefined
    const action =
      branch ??
      actions(g).find(a =>
        step instanceof RegExp
          ? step.test(a.label)
          : typeof step === 'object'
          ? a.card === step.uid
          : a.server === step || a.mode === step || a.label === step,
      )
    const expected = typeof step === 'object' && !(step instanceof RegExp) ? step.id : String(step)
    assert.ok(action, rule + ' missing ' + expected + ' among ' + [...answers.keys()])
    move(g, action)
  }
}

// Fill unused clicks with credit actions. Stop if another card needs a decision.
export function through(g: Match, until: () => boolean) {
  for (let i = 0; !until(); i++) {
    const rule = ruleAt(g)
    assert.ok(i < 25, 'Still waiting at ' + rule)
    const menu = actions(g)
    const pass =
      menu.find(a => ['keep', 'continue', 'end-turn', 'discard', 'credit'].includes(a.kind)) ??
      (rule === '/discard-to-hand-size' || (menu.length === 1 && rule.endsWith('/access-card')) ? menu[0] : undefined)
    assert.ok(pass, rule + JSON.stringify(menu.slice(0, 5).map(a => [a.kind, a.label])))
    move(g, pass)
  }
}

export function playOperation(g: Match, id: string) {
  const p = add(g, id)
  g.corp.credits = 30
  start(g)
  move(g, a => a.kind === 'play' && a.card === p.uid)
  return p
}

export function turn(g: Match, side: 'corp' | 'runner') {
  through(g, () => g.active === side && g.project(side).phase === 'action')
}

export function prompt(g: Match, id: string) {
  through(g, () => ruleAt(g).startsWith(id + '/') && !ruleAt(g).endsWith('/paid-ability'))
}

export function startRun(g: Match, site: string) {
  g.active = 'runner'
  start(g)
  move(g, a => a.kind === 'run' && a.server === site)
}
