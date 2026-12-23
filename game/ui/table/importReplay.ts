import { restorePlayback, scopedMessage, invalidPosition } from '../../engine/playback.ts'
import { promoteDecisions, promoteView, replayCaption } from '../../engine/promoteReplay.ts'
import { restoreDecisions, restoreView, stripViewMessages } from '../../engine/recordedMessages.ts'
import { english, recordedMessage } from '../../engine/messages.ts'
import { legacyEnvelope, object, positionBudget, text, view } from '../../engine/replayBoard.ts'
import { collectReplayPrintings } from '../../engine/replayPrintings.ts'
import { eventStream } from '../../engine/eventWindow.ts'
import {
  compactReplayVersion, defaultCardBack, isCardBack, maxReplayBytes, playbackVersion, replayFormatVersion, tableAnimations,
  type CompactTape, type PlaybackTape, type Tape,
} from '../../protocol.ts'
import { checkReplayVersion, expandReplay, type ReplayFile } from './replayFile.ts'

// The old formats store the live menu with the position. Validate it
// before using any of its labels to recover a historical selection.
export function readLegacy(data: unknown): Tape {
  const compact = object(data) && data.formatVersion === compactReplayVersion
  if ((object(data) && 'steps' in data) || !legacyEnvelope(data, positionBudget(compact ? compactReplayVersion : replayFormatVersion)))
    throw Error('This file is missing a valid replay header.')
  const tape = data as Tape
  if (!tape.views.length || tape.views.length !== (compact ? tape.decisionMessages : tape.decisions)?.length)
    throw Error('This replay is missing positions or decisions.')
  if (compact) {
    try {
      tape.decisions = restoreDecisions(data as CompactTape)
      if (!tape.decisions.every(text)) throw Error()
    } catch {
      throw Error('This replay is missing positions or decisions.')
    }
  }
  const recordPrints = collectReplayPrintings(tape.printings, tape)
  const stream = eventStream()
  delete tape.printings
  for (const [i, v] of tape.views.entries()) {
    try {
      if (compact) {
        if (!view(v, positionBudget(compactReplayVersion))) throw Error()
        restoreView(v)
      }
      if (!view(v, positionBudget()) || !stream.accept(v)) throw Error()
      const previous = tape.views[i - 1]?.eventCount
      if (previous !== undefined && (v.eventCount === undefined || v.eventCount < previous)) throw Error()
      if (!compact) stripViewMessages(v)
      promoteView(v, true)
    } catch {
      throw invalidPosition(i)
    }
    if (tape.perspective !== 'omni' && (v.side !== tape.perspective || v.corp.deckOrder || v.runner.deckOrder ||
        (v.decision !== v.side && v.actions.length)))
      throw Error('The positions do not match the replay perspective.')
    recordPrints?.(v)
  }
  if (!compact && tape.decisionMessages) tape.decisionMessages = tape.decisionMessages.map(recordedMessage)
  promoteDecisions(tape, true)
  tape.formatVersion = replayFormatVersion
  const cardAnimations = tableAnimations(tape.cardAnimations)
  if (cardAnimations) tape.cardAnimations = cardAnimations
  else delete tape.cardAnimations
  if (tape.cardBacks) {
    for (const side of ['corp', 'runner'] as const) {
      if (!isCardBack(tape.cardBacks[side])) tape.cardBacks[side] = defaultCardBack
    }
  }
  return tape
}

function readPlayback(data: PlaybackTape) {
  const tape = restorePlayback(data, (board, i) => {
    if (!view(board, positionBudget(playbackVersion))) throw invalidPosition(i)
  })
  // The optional admin cursor belongs to a particular server report.
  delete tape.reportedMove
  if (!tape.decisions.every(text)) throw Error('This replay is missing positions or decisions.')
  const stream = eventStream()
  for (const [i, v] of tape.views.entries()) {
    if (!view(v, positionBudget()) || !stream.accept(v)) throw invalidPosition(i)
    // Old v3 downloads can contain opaque captions. Live v3 traffic
    // needs neither the historical vocabulary nor English recognition.
    if (JSON.stringify(v).includes('"key":"@legacy"')) promoteView(v)
    const move = tape.moves![i]
    if (move.kind === 'legacy') {
      const message = replayCaption(english(move.message), move.message)
      tape.moves![i] = { ...move, message }
      tape.decisionMessages![i] = scopedMessage(tape.moves![i])
    }
  }
  return tape
}

export async function importReplay(file: Blob): Promise<ReplayFile> {
  if (file.size > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
  const [a, b] = new Uint8Array(await file.slice(0, 2).arrayBuffer())
  const raw = a === 0x1f && b === 0x8b ? await expandReplay(file) : await file.text()
  let data: unknown
  try {
    data = JSON.parse(raw)
  } catch {
    throw Error('Could not read this replay. Choose a Trace Seven JSON or gzip file.')
  }
  if (object(data)) checkReplayVersion(data.formatVersion)
  // Never pass through unknown fields, duplicate JSON keys or original bytes
  // from disk when someone re-exports an imported file.
  return { tape: object(data) && data.formatVersion === playbackVersion ? readPlayback(data as PlaybackTape) : readLegacy(data) }
}
