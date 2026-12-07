import { compactReplayVersion, replayFormatVersion, type CompactTape, type Tape } from '../protocol.ts'
import type { Action, Face, Frame, View } from '../types.ts'
import { compactLog, restoreLog } from './logMessages.ts'
import { english, validMessageData } from './messages.ts'

type Caption = <T extends object>(row: T, text: keyof T, message: keyof T, required?: boolean) => void

function actionCaptions(row: Action, add: Caption) {
  add(row, 'label', 'labelMessage', true)
  if (row.breakQuote) add(row.breakQuote, 'otherCost', 'otherCostMessage')
  add(row, 'triggerText', 'triggerMessage')
  add(row, 'pickVerb', 'pickVerbMessage')
  add(row, 'playWarning', 'playWarningMessage')
}

// This is the shared list of reversible fields for historical promotion,
// storage and playback. Fields like a server's label or a card title have
// independent meanings and must never be removed by a generic key filter.
export function visitCaptions(view: View, add: Caption, beforeAction?: (action: Action) => void) {
  function action(row: Action) {
    beforeAction?.(row)
    actionCaptions(row, add)
  }
  function face(card: Face) {
    card.subs?.forEach(sub => add(sub, 'label', 'labelMessage', true))
    card.hosted?.forEach(face)
  }
  for (const player of [view.corp, view.runner]) {
    face(player.identity)
    for (const pile of [player.hand, player.discard, player.scored, player.other]) pile.forEach(face)
  }
  for (const site of view.servers) {
    site.root.forEach(face)
    site.ice.forEach(face)
  }
  view.rig.forEach(face)
  view.choices?.forEach(row => {
    add(row, 'value', 'valueMessage')
    add(row, 'effect', 'effectMessage', true)
  })
  view.cascades?.forEach(cascade => cascade.rows.forEach(row => add(row, 'label', 'labelMessage', true)))
  if (view.focus) face(view.focus)
  view.resources?.forEach(row => {
    add(row, 'source', 'sourceMessage', true)
    add(row, 'bank', 'bankMessage')
  })
  add(view, 'prompt', 'promptMessage')
  add(view, 'pickHint', 'pickHintMessage')
  view.actions.forEach(action)
  view.responses?.forEach(action)
  view.prepare?.actions.forEach(action)
  view.nextActions?.forEach(action)
  if (view.nextAction) action(view.nextAction)
  view.effectChoices?.rows.forEach(row => {
    add(row, 'label', 'labelMessage', true)
    add(row, 'warning', 'warningMessage')
  })
  if (view.pickGroup) {
    add(view.pickGroup, 'commit', 'commitMessage', true)
    add(view.pickGroup, 'remainder', 'remainderMessage')
  }
  view.pickSteps?.forEach(step => {
    add(step, 'task', 'taskMessage', true)
    add(step, 'zone', 'zoneMessage', true)
  })
  if (view.psiBid) {
    add(view.psiBid, 'match', 'matchMessage', true)
    add(view.psiBid, 'differ', 'differMessage', true)
  }
  if (view.funding) add(view.funding, 'reason', 'reasonMessage', true)
  if (view.priorAccess) add(view.priorAccess, 'summary', 'summaryMessage', true)
  if (view.traceBid) add(view.traceBid, 'consequence', 'consequenceMessage', true)
  view.events?.forEach(event => {
    if (event.kind === 'psi' || event.kind === 'prevent') add(event, 'effect', 'effectMessage', event.kind === 'prevent')
    if (event.kind === 'trace') add(event, 'consequence', 'consequenceMessage', true)
  })
}

// A focus card can also be in a pile. Defer edits until all occurrences
// have been checked, including repeated references in structured clones.
function transform(visit: (add: Caption) => void, writing: boolean) {
  const edits: (() => void)[] = []
  visit((row, text, key, required) => {
    const message: unknown = row[key]
    if (!required && message === undefined && row[text] === undefined) return
    if (!validMessageData(message)) throw Error('Invalid recorded message')
    if (writing) {
      if (english(message) !== row[text]) throw Error('Inconsistent recorded caption')
      edits.push(() => { delete row[text] })
    } else {
      if (row[text] !== undefined) throw Error('Duplicate recorded caption')
      edits.push(() => { Object.assign(row, { [text]: english(message) }) })
    }
  })
  for (const edit of edits) edit()
}

export function compactAction(action: Action): unknown {
  const copy = structuredClone(action)
  transform(add => actionCaptions(copy, add), true)
  return copy
}

export function restoreAction(value: unknown): Action {
  const action = value as Action
  transform(add => actionCaptions(action, add), false)
  return action
}

export function compactView(view: View): unknown {
  const copy = structuredClone(view)
  transform(add => visitCaptions(copy, add), true)
  const { log, logMessages, ...board } = copy
  if (!logMessages || logMessages.length !== log.length || logMessages.some((line, i) => line.raw !== log[i]))
    throw Error('Inconsistent recorded log')
  return { ...board, logMessages: logMessages.map(compactLog) }
}

// Read a compact view in place. Downloaded files first pass the bounded
// board schema, then the fully restored captions are size-checked as well.
export function restoreView(value: unknown): View {
  const view = value as View
  if (view.log !== undefined || !Array.isArray(view.logMessages)) throw Error('Invalid recorded log')
  transform(add => visitCaptions(view, add), false)
  view.logMessages = view.logMessages.map(restoreLog)
  view.log = view.logMessages.map(entry => entry.raw)
  return view
}

export function compactFrame(frame: Frame) {
  return {
    ...frame, corp: compactView(frame.corp), runner: compactView(frame.runner),
    ...(frame.omni && { omni: compactView(frame.omni) }),
    ...(frame.spectator && { spectator: compactView(frame.spectator) }),
  }
}

export function restoreFrame(value: unknown): Frame {
  const frame = value as Frame
  if (frame.corp.side !== 'corp' || frame.runner.side !== 'runner') throw Error('Invalid recorded seats')
  for (const view of [frame.corp, frame.runner, frame.omni, frame.spectator]) if (view) restoreView(view)
  return frame
}

export function compactTape(tape: Tape): CompactTape {
  const { decisions, decisionMessages, views, moves, ...header } = tape
  if (!decisionMessages || decisionMessages.length !== views.length || decisions.length !== views.length ||
      !decisionMessages.every((m, i) => validMessageData(m) && english(m) === decisions[i]))
    throw Error('Inconsistent recorded decisions')
  return { ...header, formatVersion: compactReplayVersion, decisionMessages, views: views.map(compactView) }
}

export function restoreDecisions(tape: CompactTape): string[] {
  if (tape.formatVersion !== compactReplayVersion || 'decisions' in tape || !Array.isArray(tape.decisionMessages) ||
      tape.decisionMessages.length !== tape.views.length || !tape.decisionMessages.every(validMessageData))
    throw Error('This replay is missing positions or decisions.')
  return tape.decisionMessages.map(english)
}

export function restoreTape(tape: CompactTape): Tape {
  return { ...tape, formatVersion: replayFormatVersion, decisions: restoreDecisions(tape), views: tape.views.map(restoreView) }
}
