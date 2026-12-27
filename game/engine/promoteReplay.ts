import { english, type Message } from './messages.ts'
import type { Tape } from '../protocol.ts'
import type { View } from '../types.ts'
import { legacyLog } from './legacyLog.ts'
import { legacyMessage, validMessage } from './legacyMessages.ts'
import { visitCaptions } from './recordedMessages.ts'
import { validLog } from './logMessages.ts'
import { mappedReplayMessage } from './replayPhraseMap.ts'
import { fullyStructured, replaySelection } from './replaySelection.ts'

export function replayCaption(source: string, recorded = legacyMessage(source)): Message {
  let mapped = mappedReplayMessage(recorded, 'caption')
  // An early importer could keep the whole caption as one opaque leaf.
  // Retry only marked captions, never a literal argument or a partial match.
  if (mapped.key === '@legacy') {
    const recovered = mappedReplayMessage(legacyMessage(source), 'caption')
    if (fullyStructured(recovered)) mapped = recovered
  }
  if (mapped === recorded || !validMessage(recorded, source)) return recorded
  if (!validMessage(mapped, source)) throw Error('Replay translation changed a recorded caption')
  return mapped
}

// Promote each projection in isolation. Even an omniscient recording must
// never supply extra context to a seat's hidden cards, choices or log.
export function promoteView(view: View, verify = false, inspect?: (message: Message) => void) {
  let changed = false
  function add<T extends object>(obj: T, sourceKey: keyof T, messageKey: keyof T) {
    const source = obj[sourceKey]
    const message: unknown = obj[messageKey]
    if (verify && source !== undefined && typeof source !== 'string') throw Error('Invalid recorded caption')
    if ((verify || inspect) && message !== undefined) {
      if (typeof source !== 'string' || !validMessage(message, source)) throw Error('Invalid recorded message')
    }
    if (typeof source === 'string') {
      const mapped = replayCaption(source, message as Message | undefined)
      if (mapped !== message) {
        Object.assign(obj, { [messageKey]: mapped })
        changed = true
      }
      inspect?.(mapped)
    }
  }
  visitCaptions(view, add, row => {
    if (!row.labelMessage && row.defaultDecline === undefined && row.mode === 'decline' && row.label === 'Decline')
      row.defaultDecline = true
  })
  if (!view.logMessages) {
    view.logMessages = view.log.map(legacyLog)
    changed = true
  }
  if (verify && (view.logMessages.length !== view.log.length ||
    !view.logMessages.every((m, i) => validLog(m, view.log[i])))) throw Error('Invalid recorded log')
  for (const [i, entry] of view.logMessages.entries()) {
    const mapped = mappedReplayMessage(entry.message, 'log')
    if (mapped !== entry.message && validLog(entry, view.log[i])) {
      const updated = { ...entry, message: mapped }
      if (!validLog(updated, view.log[i])) throw Error('Replay translation changed a recorded log')
      view.logMessages[i] = updated
      changed = true
    }
    // Expanded imports may carry a verified older English companion.
    // Normalize once on read so the next download has the same captions.
    const line = view.logMessages[i]
    const raw = english(line.message)
    if (raw !== line.raw) {
      view.logMessages[i] = { ...line, raw }
      view.log[i] = raw
      changed = true
    }
    inspect?.(line.message)
  }
  return changed
}

export function promoteDecisions(tape: Tape, verify = false) {
  let changed = !tape.decisionMessages
  tape.decisionMessages ??= tape.decisions.map(legacyMessage)
  if (verify && (tape.decisionMessages.length !== tape.decisions.length ||
    !tape.decisionMessages.every((m, i) => validMessage(m, tape.decisions[i]))))
    throw Error('This replay is missing positions or decisions.')
  for (const [i, message] of tape.decisionMessages.entries()) {
    const source = tape.decisions[i]
    if (typeof source !== 'string') continue
    const mapped = replaySelection(tape.views[i - 1], tape.perspective, source, message) ?? replayCaption(source, message)
    if (mapped !== message) {
      tape.decisionMessages[i] = mapped
      changed = true
    }
  }
  return changed
}
