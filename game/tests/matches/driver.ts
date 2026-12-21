import { answerCategory } from '../audit/answerCategories.mjs'
import { selectionKey } from '../../engine/decisionIdentity.ts'
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import type { Match } from '../../engine.ts'
import type { Action, MovePlan } from '../../types.ts'
import { packBoard } from '../../engine/playback.ts'
import { captureEngine } from '../../engine/restore/engineState.ts'
import { comparePrivate } from './compare.ts'
import { reopen, save } from '../engine/restore.ts'
export { reopen, save }

export const actions = (g: Match) => g.project(g.actingSeat).actions

let submitting: Match | undefined
export const checkedSubmission = (g: Match) => submitting === g

// After the normal comparison passes, the offline audit replays a test
// with one other legal key. Only the scenario's assertions count then.
type Substitute = (g: Match, key: string) => string
let substitute: Substitute | undefined
export async function probeAnswers(replace: Substitute, run: () => Promise<void>) {
  substitute = replace
  try {
    await run()
  } finally {
    substitute = undefined
  }
}

function compare(actual: unknown, expected: unknown) {
  // Stored JSON omits optional fields whose value was undefined.
  if (!isDeepStrictEqual(actual, expected))
    assert.deepEqual(JSON.parse(JSON.stringify(actual)), JSON.parse(JSON.stringify(expected)))
}

// Use the same projected key on both paths. Keep the original alive so
// assertions about the installed copies and delayed effects remain valid.
export function move(g: Match, pick: Action | string | ((a: Action) => boolean), plan?: MovePlan) {
  const side = g.actingSeat
  const before = g.frame()
  const action = typeof pick === 'function' ? before[side].actions.find(pick) : pick
  assert.ok(action, 'Missing action at ' + JSON.stringify(g.decisionState().choice))
  const key = typeof action === 'string' ? action : action.key
  assert.ok(
    before[side].actions.some(a => a.key === key),
    'Action absent from acting seat’s menu',
  )
  if (substitute) {
    g.apply(side, substitute(g, key), plan)
    return g
  }
  const cold = save(g, before)()
  compare(cold.frame(), before)
  let result
  submitting = g
  try {
    result = g.apply(side, key, plan)
  } finally {
    submitting = undefined
  }
  assert.deepEqual(cold.apply(side, key, plan), result)
  const frame = g.frame()
  compare(cold.frame(), frame)
  if (!g.winner) {
    const boards = { corp: packBoard(frame.corp), runner: packBoard(frame.runner) }
    comparePrivate(captureEngine(cold, boards), captureEngine(g, boards))
  }
  return g
}

export function ruleAt(g: Match) {
  const { choice, selection } = g.decisionState()
  const d = g['current']
  const source = choice.card ?? (selection as { p?: { id: string } }).p?.id ?? g.effectSource?.id ?? d.focus?.id
  const key = selectionKey(choice)
  return choice.card || !source ? key : source + '/' + key.replace(/^\//, '')
}

export function branches(g: Match) {
  const { choice, selection } = g.decisionState()
  const rule = ruleAt(g)
  const answers = new Map<string, Action>()
  const offered = new Map(actions(g).map(a => [a.key, a]))
  const d = g['current']
  d.options.forEach((o, i) => {
    const action = offered.get(g.wireKey(i))
    if (!action) return
    const branch = answerCategory(rule, o, selection, d, choice)
    if (!answers.has(branch)) answers.set(branch, action)
  })
  return { rule, answers }
}
