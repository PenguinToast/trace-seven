import type { Message } from './messages.ts'
import type { Tape } from '../protocol.ts'
import type { Action, Face, Frame, View } from '../types.ts'
import { legacyLog } from './legacyLog.ts'
import { legacyMessage, validMessage } from './legacyMessages.ts'
import { validLog } from './logMessages.ts'

// Promote each projection in isolation. Even an omniscient recording must
// never supply extra context to a seat's hidden cards, choices or log.
export function promoteView(view: View, verify = false, inspect?: (message: Message) => void) {
  let changed = false
  function add<T extends object>(obj: T, sourceKey: keyof T, messageKey: keyof T) {
    const source = obj[sourceKey]
    const message: unknown = obj[messageKey]
    if (verify && source !== undefined && typeof source !== 'string') throw Error('Invalid recorded caption')
    if (message === undefined && typeof source === 'string') {
      Object.assign(obj, { [messageKey]: legacyMessage(source) })
      changed = true
    } else if ((verify || inspect) && message !== undefined) {
      if (typeof source !== 'string' || !validMessage(message, source)) throw Error('Invalid recorded message')
      inspect?.(message)
    }
  }
  function action(row: Action) {
    if (!row.labelMessage && row.defaultDecline === undefined && row.mode === 'decline' && row.label === 'Decline')
      row.defaultDecline = true
    add(row, 'label', 'labelMessage')
    if (row.breakQuote) add(row.breakQuote, 'otherCost', 'otherCostMessage')
    add(row, 'triggerText', 'triggerMessage')
    add(row, 'pickVerb', 'pickVerbMessage')
    add(row, 'playWarning', 'playWarningMessage')
  }
  function face(card: Face) {
    card.subs?.forEach(sub => add(sub, 'label', 'labelMessage'))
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
    add(row, 'effect', 'effectMessage')
  })
  view.cascades?.forEach(cascade => cascade.rows.forEach(row => add(row, 'label', 'labelMessage')))
  if (view.focus) face(view.focus)
  view.resources?.forEach(row => {
    add(row, 'source', 'sourceMessage')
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
    add(row, 'label', 'labelMessage')
    add(row, 'warning', 'warningMessage')
  })
  if (view.pickGroup) {
    add(view.pickGroup, 'commit', 'commitMessage')
    add(view.pickGroup, 'remainder', 'remainderMessage')
  }
  view.pickSteps?.forEach(step => {
    add(step, 'task', 'taskMessage')
    add(step, 'zone', 'zoneMessage')
  })
  if (view.psiBid) {
    add(view.psiBid, 'match', 'matchMessage')
    add(view.psiBid, 'differ', 'differMessage')
  }
  if (view.funding) add(view.funding, 'reason', 'reasonMessage')
  if (view.priorAccess) add(view.priorAccess, 'summary', 'summaryMessage')
  if (view.traceBid) add(view.traceBid, 'consequence', 'consequenceMessage')
  view.events?.forEach(event => {
    if (event.kind === 'psi' || event.kind === 'prevent') add(event, 'effect', 'effectMessage')
    if (event.kind === 'trace') add(event, 'consequence', 'consequenceMessage')
  })
  if (!view.logMessages) {
    view.logMessages = view.log.map(legacyLog)
    changed = true
  }
  if (verify && (view.logMessages.length !== view.log.length ||
    !view.logMessages.every((m, i) => validLog(m, view.log[i])))) throw Error('Invalid recorded log')
  if (inspect) for (const entry of view.logMessages) inspect(entry.message)
  return changed
}

export function promoteFrame(frame: Frame, verify = false) {
  if (verify && (frame.corp.side !== 'corp' || frame.runner.side !== 'runner')) throw Error('Invalid recorded seats')
  let changed = promoteView(frame.corp, verify)
  for (const view of [frame.runner, frame.omni, frame.spectator])
    if (view && promoteView(view, verify)) changed = true
  return changed
}

export function promoteDecisions(tape: Tape, verify = false) {
  const changed = !tape.decisionMessages
  tape.decisionMessages ??= tape.decisions.map(legacyMessage)
  if (verify && (tape.decisionMessages.length !== tape.decisions.length ||
    !tape.decisionMessages.every((m, i) => validMessage(m, tape.decisions[i]))))
    throw Error('This replay is missing positions or decisions.')
  return changed
}
