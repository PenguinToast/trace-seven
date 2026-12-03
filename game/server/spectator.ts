import { timingSafeEqual } from 'node:crypto'
import { playerName, type Perspective, type Snapshot } from '../protocol.ts'
import { matchBacks, seatView, type Head, type Match } from './model.ts'
import { check, identifier, type Fields } from './validation.ts'

export type Subscription = { match: string; revision: number; perspective: Perspective; fullKey?: string }

// Public listings and ordinary links grant access to the table only. The
// independent, per-match capability is never part of a spectator snapshot.
export function permitsViewing(m: Match, s: Subscription) {
  if (m.id !== s.match || !m.room || m.spectators !== true) return false
  if (s.perspective === 'public') return true
  return !!m.fullKey && !!s.fullKey && s.fullKey.length === m.fullKey.length &&
    timingSafeEqual(Buffer.from(s.fullKey), Buffer.from(m.fullKey))
}

export function subscribe(m: Match, p: Fields): Subscription {
  const perspective = p.perspective ?? 'public'
  check(perspective === 'public' || perspective === 'runner' || perspective === 'corp' || perspective === 'omni')
  check(p.fullKey === undefined || identifier(p.fullKey))
  const s: Subscription = { match: m.id, revision: m.revision, perspective, fullKey: p.fullKey }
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
  return {
    spectator: { corp: playerName(m.seats.corp), runner: playerName(m.seats.runner) },
    cardBacks: matchBacks(m),
    step: head.rev,
    view,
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
    const { holding, manualFunding, manualWindows, stops, ...board } = view
    snap.view = { ...board, actions: [] }
    snap.brief.side = view.side
    if (perspective !== 'omni') snap.decklist = m.seats[perspective].deck?.cards
  }
  return snap
}
