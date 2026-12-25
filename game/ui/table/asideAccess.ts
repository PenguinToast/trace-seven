import { eventRef } from '../../engine/eventWindow.ts'
import type { Action, BoardEvent, View } from '../../types.ts'

function samePlay(a: BoardEvent, b: BoardEvent) {
  if (a.cause?.kind === 'card' && b.cause?.kind === 'card' &&
      a.cause.playEvent != null && b.cause.playEvent != null)
    return a.cause.id === b.cause.id && a.cause.playEvent === b.cause.playEvent
  return !!a.action && a.action.key === b.action?.key
}

// Never reconstruct a public batch from deck order. A prior steal or trash
// may have removed one of several identical prints from the original list.
export function asideBatch(v: View) {
  if (v.side !== 'runner' || !v.corp.other.length) return
  const faces = v.corp.other.filter(f => f.otherZone === 'aside')
  if (!faces.length) return
  const event = v.events?.findLast(e => e.kind === 'aside' && e.side === 'corp')
  if (event?.kind !== 'aside' || event.from !== 'deck' || !event.ids?.length) return
  const remaining = event.ids.slice()
  for (const f of faces) {
    const i = f.id && !f.facedown ? remaining.indexOf(f.id) : -1
    if (i === -1) return
    remaining.splice(i, 1)
  }
  return { event, faces, full: !remaining.length }
}

export const accessPick = (a: Action) =>
  a.kind === 'select' && (a.pickPurpose === 'access' || a.pickVerbMessage?.key === 'Access')

// Matching copies share a tile and a visible count. Don't add a second
// spread above the offer unless it includes an unselectable print.
export function coversAside(ids: readonly string[], items: readonly { copies: Action[] }[]) {
  const remaining = ids.slice()
  for (const { copies } of items) for (const a of copies) {
    const i = a.id && accessPick(a) ? remaining.indexOf(a.id) : -1
    if (i === -1) return false
    remaining.splice(i, 1)
  }
  return !remaining.length
}

// Individual set-aside accesses each start at 1. Count only accesses of
// this invocation since its disclosure. The optional second isn't owed.
export function asideAccess(v: View) {
  const { focus } = v
  if (v.phase !== 'access' || focus?.otherZone !== 'aside') return
  const batch = asideBatch(v)
  if (!batch?.faces.some(f => f.uid === focus.uid && f.id === focus.id)) return
  const { event } = batch
  const id = event.cause?.kind === 'card' ? event.cause.id : event.action?.id
  if (!id) return
  const accesses = v.events!.slice(v.events!.indexOf(event) + 1)
    .filter(e => e.kind === 'run' && e.access?.from === 'rd' && samePlay(e, event))
  const last = accesses.at(-1)
  if (last?.kind !== 'run' || last.access?.id !== focus.id) return
  return { id, ref: eventRef(v, event) ?? event.at, index: accesses.length }
}

// A shuffle alone says nothing about which cards moved. Require the
// disclosed pool to close and the deck to gain exactly the leftovers.
export function asideReturns(before: View, after: View, events: readonly BoardEvent[]) {
  if (after.side !== 'runner' || after.winner || after.corp.other.some(f => f.otherZone === 'aside')) return
  const batch = asideBatch(before)
  if (!batch) return
  const shuffles = events.filter(e => e.kind === 'shuffle' && e.side === 'corp')
  const [event] = shuffles
  if (shuffles.length !== 1 || event.kind !== 'shuffle' || event.from || !samePlay(event, batch.event)) return
  const elsewhere = new Set([...after.corp.discard, ...after.runner.scored, ...after.corp.scored,
    ...after.corp.other, ...after.runner.other].map(f => f.uid))
  const faces = batch.faces.filter(f => !elsewhere.has(f.uid))
  if (faces.length && after.corp.deck - before.corp.deck === faces.length) return { event, faces }
}
