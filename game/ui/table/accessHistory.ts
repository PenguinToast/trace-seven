import type { BoardEvent, CardAccess, EventRef, Face, Server, View } from '../../types.ts'
import { findCardCopy } from '../../decisionLabels.ts'
import { coversEvents, eventCursor, eventRef } from '../../engine/eventWindow.ts'
import { departingHQ } from './agendaFeedback.ts'

// A native push may contain only this decision's receipts. Keep a contiguous
// suffix starting at the first access or public spread, for board motion only.
// The caller resets on timeline or seat changes. Never patch the saved view.
export function accessWindow(before: View, v: View): View {
  if (before === v || before.side !== 'runner' || v.side !== 'runner' ||
      before.eventCount === undefined || v.eventCount === undefined ||
      !before.events?.length || !v.events) return v
  const batch = v.corp.other.some(f => f.otherZone === 'aside')
  if (!batch && !v.accessing && !v.priorAccess) return v
  if (!coversEvents(v, eventCursor(before))) return v
  const overlap = v.events.length - (v.eventCount - before.eventCount)
  const end = before.events.length - overlap
  if (end <= 0) return v
  const starts = (e: BoardEvent) => batch ? e.kind === 'aside' && e.side === 'corp' && e.from === 'deck' :
    e.kind === 'run' && (!!e.start || !!e.outcome || e.access?.index === 1)
  if (v.events.some(starts)) return v
  const start = before.events.findLastIndex(starts)
  if (start < 0 || start >= end || end - start > 128) return v
  return { ...v, events: [...before.events.slice(start, end), ...v.events] }
}

export type Pull = CardAccess & {
  focus: Face; ref: EventRef; zone: 'hand' | 'deck' | 'installed' | 'aside'
}

// Installed children share the host's root. A stored card can appear in
// the same attachment list without being installed in that server.
export function accessRoot(server?: Server, uid?: string) {
  if (!server || !uid) return
  for (const root of server.root) {
    const face = findCardCopy(root, uid)
    if (face === root || face?.hostedState === 'installed') return face
  }
}

// A notice to the other seat isn't a card. Archives already has its own
// chooser. Installed upgrades, even on centrals, always come from the root.
export function runnerAccess(v: View): Pull | undefined {
  const focus = v.focus
  if (v.side !== 'runner' || v.phase !== 'access' || !focus?.id) return
  const e = v.events?.findLast(e => e.kind === 'run' && e.access)
  if (e?.kind !== 'run' || e.access?.id !== focus.id) return
  const a = e.access
  if (v.accessing && (v.accessing.index !== a.index || v.accessing.from !== a.from || v.accessing.id !== a.id)) return
  const root = accessRoot(v.servers.find(s => s.id === a.from), focus.uid)
  const zone = root ? 'installed' : focus.otherZone === 'aside' ? 'aside' :
    a.from === 'rd' ? 'deck' : a.from === 'hq' && v.corp.hand.some(f => f.uid === focus.uid && f.id === a.id) ? 'hand' : undefined
  if (zone) return { ...a, zone, focus, ref: eventRef(v, e) ?? e.at }
}

// Receipts can reassign a private hand handle, or introduce a new public
// handle on a score. Only the exact focused access can bridge that change.
export function accessLoss(a: Pull, before: View, events: readonly BoardEvent[], after?: View) {
  for (const e of events) {
    if (e.kind === 'run' && (e.access || e.start)) break
    if (e.kind !== 'steal' && e.kind !== 'trash' && e.kind !== 'addToScore' && e.kind !== 'remove') continue
    if (e.id !== a.id || e.side !== (e.kind === 'trash' || e.kind === 'remove' ? 'corp' : 'runner')) continue
    if (a.zone === 'installed' || a.zone === 'aside') {
      if (e.uid === a.focus.uid) return e
      if (a.zone === 'aside' && !e.uid && e.kind === 'trash' && e.zone === 'other' && e.from === a.from &&
          after?.corp.discard.some(f => f.uid === a.focus.uid && f.id === a.id)) return e
    } else if (e.from === a.from) {
      if (a.zone === 'hand') {
        if ((e.kind === 'steal' || e.kind === 'trash') && departingHQ(e, before.corp.hand, a.focus)?.uid === a.focus.uid) return e
      } else if (e.kind === 'steal' || e.kind === 'addToScore' || ('zone' in e && e.zone === 'deck')) return e
    }
  }
}

export function consecutive(a: Pull, next: Pull, v: View, events: readonly BoardEvent[]) {
  return a.zone !== 'aside' && next.zone !== 'aside' && next.from === a.from &&
    next.index === a.index + 1 && v.priorAccess?.index === a.index && v.priorAccess.id === a.id &&
    !events.some(e => e.kind === 'run' && (e.outcome || e.start))
}

// Don't return a hidden card through a shuffle, draw or unrelated pile
// change. When the projection is ambiguous just restore the real board.
export function staysAtSource(a: Pull, before: View, after: View, events: readonly BoardEvent[], loss?: Pull) {
  if (a.zone === 'aside') return false // the public group owns its return
  if (a.zone === 'installed') return !!accessRoot(after.servers.find(s => s.id === a.from), a.focus.uid)
  const size = (v: View) => a.zone === 'hand' ? v.corp.hand.length : v.corp.deck
  return size(after) === size(before) - Number(loss?.zone === a.zone) &&
    !events.some(e => (e.kind === 'draw' || e.kind === 'shuffle' || e.kind === 'transfer' || e.kind === 'sabotage') && e.side === 'corp')
}
