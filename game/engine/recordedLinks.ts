import type { BoardEvent, EffectCause, ResourceChange, View } from '../types.ts'

// Earlier withdrawals recorded the debited account as their source.
// A payment's source and funding account can be different cards.
export function resourceBank(change: Pick<ResourceChange, 'kind' | 'amount' | 'reason' | 'bankUid' | 'sourceUid'>) {
  if (change.kind !== 'storedCredits') return
  return change.bankUid ?? (change.amount < 0 && !change.reason ? change.sourceUid : undefined)
}

type Window = Pick<View, 'logMessages' | 'logCount' | 'eventCount'>

// Only the explicitly owned caption in this viewer's window is usable.
// A silent event has its own cause even when it shares a caption's cursor.
export function captionCause(view: Window, at: number) {
  const { logMessages, logCount } = view
  if (logMessages && logCount !== undefined)
    return logMessages[at - logCount + logMessages.length - 1]?.cause
}

// Match the source print and its specific play, even after the play
// itself has left the rolling log. An activated ability has no playAt.
export function playOwner(view: Window, at: number, id: string) {
  const cause = captionCause(view, at)
  return cause?.kind === 'card' && cause.id === id ? cause.playAt : undefined
}

// Counted events have their own lifetime. A migrated row without a cause
// keeps its explicit fields even when a caption still happens to be visible.
function eventCause(view: Window, e: BoardEvent) {
  return view.eventCount !== undefined || e.offset ? e.cause : captionCause(view, e.at)
}

export function trashOwner(view: Window, e: Extract<BoardEvent, { kind: 'trash' }>) {
  if (e.owner !== undefined || !e.role) return e.owner
  const cause = eventCause(view, e)
  if (cause?.kind === 'entry') return cause.at
}

export function boostOwner(e: Extract<BoardEvent, { kind: 'run' }>) {
  if (e.cause?.kind === 'entry') return e.cause.at
  // Early recordings used a separate ordinal or the boost's own cursor.
  return e.boost?.paymentAt ?? (e.cause ? undefined : e.at)
}

// Earlier frames put some movement links in a separate receipt. Never
// treat a silent event's cursor, on its own, as the owner of the move.
export function movementOwner(view: View, e: BoardEvent, since: number) {
  const facts = view.boardReceipts
  if (e.kind === 'resolve')
    return e.owner ?? facts?.findLast(r => r.kind === 'resolve' && r.uid === e.uid)?.at
  if (e.kind === 'transfer' && e.revealed)
    return e.revealAt ?? facts?.find(r => r.kind === 'transfer' && r.side === e.side &&
      r.eventAt === e.at && r.offset === e.offset)?.at
  if (e.kind === 'return')
    return facts?.find(r => r.kind === 'move' && r.uid === e.uid && r.at > since)?.at
}

type Source = {
  id?: string; uid?: string
  source?: string; sourceId?: string; sourceUid?: string; bankUid?: string; identity?: string
  via?: 'card' | 'copy' | 'identity' | 'bank'
}

// "via" says exactly what the original recipient could see. In particular,
// a print-only link never acquires the cause's handle. Without the marker,
// an omitted source stays omitted, including on all older recordings.
function sourceLink(row: Source, id: 'source' | 'sourceId' | 'id', cause: EffectCause | undefined, write: boolean) {
  const uid = id === 'id' ? 'uid' : 'sourceUid'
  if (write) {
    if (cause?.kind !== 'card' || row[id] !== cause.id ||
        (row[uid] && row[uid] !== cause.uid) ||
        (row.identity && (row.identity !== cause.id || row[uid]))) return
    row.via = row.identity ? 'identity' : row[uid] ? 'copy'
      : row.bankUid && row.bankUid === cause.uid ? 'bank' : 'card'
    delete row[id]
    delete row[uid]
    delete row.identity
    if (row.via === 'bank') delete row.bankUid
  } else if (row.via) {
    if (cause?.kind !== 'card' || row[id] || row[uid] || row.identity ||
        (row.via === 'bank' && (row.bankUid || !cause.uid)) ||
        (row.via === 'copy' && !cause.uid)) throw Error('Invalid recorded source link')
    row[id] = cause.id
    if (row.via === 'copy') row[uid] = cause.uid
    if (row.via === 'identity') row.identity = cause.id
    if (row.via === 'bank') row.bankUid = cause.uid
    delete row.via
  }
}

// The caller owns a clone. Never edit a stored delta or inherit a source
// from a target, payer, adjacent caption or a later reveal.
export function recordedLinks(view: View, mode: 'compact' | 'expand') {
  const write = mode === 'compact'
  for (const event of view.events ?? []) {
    const cause = eventCause(view, event)
    if (event.kind === 'prevent' || event.kind === 'psi' || event.kind === 'trace')
      sourceLink(event, 'id', cause, write)
    else if ('source' in event || 'via' in event) sourceLink(event as Source, 'source', cause, write)
    if (event.kind === 'run') {
      if (event.start) sourceLink(event.start, 'sourceId', cause, write)
      // The active run can share a replacement object with the event.
      // Keep that live state independent of the historical caption.
      for (const key of ['break', 'replacement'] as const) {
        const detail = event[key]
        if (!detail) continue
        const source = { ...detail.source }
        sourceLink(source, 'id', cause, write)
        Object.assign(event, { [key]: { ...detail, source } })
      }
    }
    if ((event.kind === 'run' || event.kind === 'successfulRun') && event.outcome)
      sourceLink(event.outcome, 'sourceId', cause, write)
    if (event.kind === 'trash' && event.role && cause?.kind === 'entry') {
      const link: { owner?: number } = event
      if (write && link.owner === cause.at) delete link.owner
      if (!write) link.owner ??= cause.at
    }
  }
  for (const r of view.resources ?? []) {
    const cause = typeof r.owner === 'number' ? captionCause(view, r.owner) : r.cause
    sourceLink(r, 'sourceId', cause, write)
  }
}
