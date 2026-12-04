import { isDeepStrictEqual } from 'node:util'
import type { Frame } from '../types.ts'

// Keep the hidden hands, deck order, run position, card state, mission,
// decision owner and timing. A different menu order, wording or log entry
// doesn't change these. Normalize optional fields as in the stored JSON.
// The facedown badge describes visibility already captured in the seat
// views. Older recordings lack it, including those with positional menus.
// Sources explain changes. Compare the actual hand limits and resource balances.
// Install timing and run-event history are derived from replaying the inputs.
// A change to takeback eligibility can't change a recorded position.
const feedback = ['winCondition', 'choices', 'reversible', 'identityAbility', 'pause', 'accessing', 'priorAccess', 'preventedStop', 'reaction', 'trigger', 'triggerText', 'triggerIncome', 'effectChoices', 'pickHint', 'pickSteps', 'pickVerb', 'pickGain', 'pickGroup', 'subEffect', 'events', 'resources', 'clickChanges', 'advancements', 'cascades', 'facedown', 'hostedState', 'installedThisTurn', 'playedRunEvent', 'traversal', 'runSource', 'otherZone', 'traceBid', 'funding', 'incomingDamage', 'psiBid', 'playWarning']
const display = new Set([...feedback, 'actions', 'prompt', 'log', 'logCount', 'label', 'title', 'reason', 'agendaWin', 'flatline', 'failedDraw'])
const hints = new Set([
  ...feedback, 'singleClick', 'iceInstall', 'serverInstall', 'fixedServer', 'runTargets', 'iceHosts', 'rigHosts', 'breakQuote', 'subIndex', 'emptyPurge',
  'discardCount', 'pickPurpose', 'pickByTitle', 'deckPosition', 'mode', 'access', 'accessSource', 'accessUid', 'answer', 'creditCost', 'poolAfter', 'breakCount', 'abilityMode',
])
function positionalFrame(frame: Frame) {
  return JSON.stringify(frame, function (key, value) {
    // Basic runs and modal costs gained quotes. Keep checking other click costs.
    if (key === 'clickCost' && (this.kind === 'run' || this.kind === 'choice' ||
        (this.kind === 'ability' && this.runTargets))) return undefined
    return hints.has(key) ? undefined : value
  })
}
function board(frame: Frame) {
  return JSON.parse(JSON.stringify(frame, (key, value) => display.has(key) ? undefined : value))
}

// Frozen fallback for positions written before private state digests.
// A branch can contain both formats, regardless of the match-level version.
export function legacyMatches(actual: Frame, savedFrame: Frame, positional: boolean, spectators = false) {
  // These optional summaries identify modifiers already represented by
  // the cards, counters, points and hand limit. Old projections lack them.
  for (const perspective of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const view = actual[perspective], saved = savedFrame[perspective]
    if (!view || !saved) continue
    for (const side of ['corp', 'runner'] as const) {
      const p = view[side], old = saved[side]
      if (!old.handSizeSources) delete p.handSizeSources
      for (const [i, card] of p.scored.entries())
        if (old.scored[i]?.scoreEffect === undefined) delete card.scoreEffect
    }
  }
  // Rewind can reach an older frame after a match has upgraded. Compare
  // every selection and limit present before order and hosting summaries.
  for (const seat of ['corp', 'runner', 'omni'] as const) {
    const view = actual[seat], saved = savedFrame[seat]?.pickProgress
    if (!view?.pickProgress) continue
    if (!saved) delete view.pickProgress
    else if (!saved.orderedPrints && view.pickProgress.orderedPrints)
      view.pickProgress = { picked: view.pickProgress.picked, limit: view.pickProgress.limit }
  }
  // Either seat can revoke spectating. Earlier recordings can still
  // contain public views, but all seat and omniscient checks remain.
  if (!spectators && savedFrame.spectator) savedFrame = { ...savedFrame, spectator: undefined }
  return positional ? positionalFrame(actual) === positionalFrame(savedFrame)
    : isDeepStrictEqual(board(actual), board(savedFrame))
}
