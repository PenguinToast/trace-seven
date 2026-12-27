import { validOpaqueId } from '../types.ts'
import { readLogEntry, restoreLog, validLog } from '../engine/logMessages.ts'
import { english, type Message } from '../engine/messages.ts'
import { visitCaptions } from '../engine/recordedMessages.ts'
import type { View } from '../types.ts'

// Only expand freshly decoded live boards. The UI still uses English captions
// for display fallbacks and text measurement. Keep the messages themselves for
// localization, and leave signed keys, card links and server names untouched.
export function decodeLiveView(wire: unknown): View {
  const view = wire as View
  visitCaptions(view, (row, text, key) => {
    if (row[text] !== undefined) return
    const message = row[key] as Message | undefined
    if (message) Object.assign(row, { [text]: english(message) })
  })
  if (view.logMessages) {
    const log = view.log
    if (log && view.logMessages.length !== log.length) throw Error('Inconsistent live log')
    view.logMessages = view.logMessages.map((entry, i) => {
      if (entry.raw === undefined) return restoreLog(entry)
      // Earlier servers and the puzzle editor can send expanded messages.
      const row = readLogEntry(entry)
      if (!validLog(row, log ? log[i] : row.raw)) throw Error('Invalid live log')
      return row
    })
    view.log = view.logMessages.map(entry => entry.raw)
  }
  return view
}

// Live seat and spectator pushes, watch replies and puzzle editor previews.
// Playback deltas and log pages have their own readers.
export function decodeLiveFrame<T extends object>(frame: T): T {
  type Board = { view: unknown }
  const { snapshot, adminBoard, value } = frame as {
    snapshot?: Board
    adminBoard?: Board
    value?: Board & { offer?: { board: unknown } }
  }
  if (snapshot) decodeLiveView(snapshot.view)
  if (adminBoard) decodeLiveView(adminBoard.view)
  if (value?.view) {
    decodeLiveView(value.view)
    if (value.offer) decodeLiveView(value.offer.board)
  }
  return frame
}

// A failed decoder can leave partially expanded captions in the frame.
// Only the board stamp is useful for matching the delivery on this socket.
export function failedBoard(frame: unknown) {
  type Board = { brief?: { id?: unknown; revision?: unknown } }
  if (!frame || typeof frame !== 'object') return
  const { snapshot, adminBoard, value } = frame as { snapshot?: Board; adminBoard?: Board; value?: Board }
  const { id, revision } = (snapshot ?? adminBoard ?? value)?.brief ?? {}
  if (validOpaqueId(id) && id.length === 24 &&
      typeof revision === 'number' && Number.isSafeInteger(revision) && revision >= 0)
    return { match: id, revision }
}
