import { timingSafeEqual } from 'node:crypto'
import { playerName, type Snapshot, type WatchTarget } from '../protocol.ts'
import type { View } from '../types.ts'
import { matchBacks, matchViewing, publicFullViewing, seatView, withoutPlans, type Head, type Match, type Seat } from './model.ts'
import { spectatorChatEnabled } from './chat.ts'
import { check, identifier, type Fields } from './validation.ts'

export type Subscription = WatchTarget & { revision: number; chatNumber?: number }

function matches(expected?: string, supplied?: string) {
  return !!expected && !!supplied && supplied.length === expected.length &&
    timingSafeEqual(Buffer.from(supplied), Buffer.from(expected))
}

// Match IDs appear in replay URLs. A private feed needs its own key.
export function permitsViewing(m: Match, s: Subscription) {
  if (m.id !== s.match || !m.room || m.spectators !== true) return false
  if (s.perspective === 'public' &&
      (m.listed || m.publicSpectators || matches(m.watchKey, s.watchKey))) return true
  return publicFullViewing(m) || matches(m.fullKey, s.fullKey)
}

export function subscribe(m: Match, p: Fields): Subscription {
  const perspective = p.perspective ?? 'public'
  check(perspective === 'public' || perspective === 'runner' || perspective === 'corp' || perspective === 'omni')
  check(p.fullKey === undefined || identifier(p.fullKey))
  check(p.watchKey === undefined || identifier(p.watchKey))
  const s: Subscription = { match: m.id, revision: m.revision, perspective, fullKey: p.fullKey,
    watchKey: p.watchKey, chatNumber: spectatorChatEnabled(m) ? m.messages?.at(-1)?.n : undefined }
  check(permitsViewing(m, s), 'This watch link is unavailable.')
  return s
}

// Never fall back to a seat, even on a finished table with a shared replay.
// The public recording has its own transcript and no actionable decisions.
export function spectatorSnapshot(m: Match, head: Head): Snapshot {
  const view = head.frame.spectator
  check(m.room && m.spectators && view && !view.actions.length &&
    !view.decklist && !view.focus && !view.prompt && !view.stops &&
    !view.corp.deckOrder && !view.runner.deckOrder, 'Spectating unavailable')
  return { ...observerSnapshot(m, head, view), ...matchViewing(m) }
}

// The caller supplies the authorized perspective. A read-only board has
// no play controls, pending seat preferences, room keys or chat grants.
function readOnly(view: View): View {
  const { holding, reviewPrograms, programInstall, manualFunding, manualWindows, stops, responses, unavailable, ...board } = withoutPlans(view)
  return { ...board, actions: [] }
}

export function observerSnapshot(m: Match, head: Head, view: View): Snapshot {
  const name = (seat: Seat) => seat.owner === 'AI' ? seat.name : playerName(seat)
  return {
    spectator: { corp: name(m.seats.corp), runner: name(m.seats.runner) },
    cardBacks: matchBacks(m),
    step: head.rev,
    recordedAt: head.recordedAt,
    view: readOnly(view),
    undo: false,
    brief: {
      id: m.id, title: m.title, at: m.at, revision: m.revision, branch: m.branch,
      side: view.side, winner: view.winner, winCondition: view.winCondition, reason: view.reason,
      shared: false, share: false, rematch: false,
    },
  }
}

export function viewingSnapshot(m: Match, head: Head, s: Subscription): Snapshot {
  check(permitsViewing(m, s), 'This watch link is unavailable.')
  const snap = spectatorSnapshot(m, head)
  const { perspective } = s
  snap.perspective = perspective
  if (perspective !== 'public') {
    const view = perspective === 'omni' ? head.frame.omni : seatView(head.frame, perspective)
    check(view, 'Perspective unavailable')
    snap.view = readOnly(view)
    snap.brief.side = view.side
    if (perspective !== 'omni') snap.decklist = m.seats[perspective].deck?.cards
  }
  return snap
}
