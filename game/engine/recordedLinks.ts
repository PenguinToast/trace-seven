import { eventByRef, eventRef } from './eventWindow.ts'
import type { BoardEvent, EffectCause, EventRef, ResourceChange, View } from '../types.ts'

// Earlier withdrawals recorded the debited account as their source.
// A payment's source and funding account can be different cards.
export function resourceBank(change: Pick<ResourceChange, 'kind' | 'amount' | 'reason' | 'bankUid' | 'sourceUid'>) {
  if (change.kind !== 'storedCredits') return
  return change.bankUid ?? (change.amount < 0 && !change.reason ? change.sourceUid : undefined)
}

type Window = Pick<View, 'logMessages' | 'logCount' | 'eventCount' | 'events'>

// Only the explicitly owned caption in this viewer's window is usable.
// A silent event has its own cause even when it shares a caption's cursor.
export function captionCause(view: Window, at: number) {
  const { logMessages, logCount } = view
  if (logMessages && logCount !== undefined)
    return logMessages[at - logCount + logMessages.length - 1]?.cause
}

// A semantic owner can outlive its caption. Only a retained, captioned
// event can supply an ordinal for display in the log.
export function captionOrdinal(view: Window, ref?: EventRef) {
  const e = eventByRef(view, ref)
  return e && !e.offset ? e.at : undefined
}

// Resolving events in older saves can finish without an action key.
// A decisive event, when supplied, takes precedence over any old caption.
export function winningStealCause(view: Window & Pick<View, 'resultCause' | 'agendaWin'>) {
  const win = view.agendaWin
  if (!win) return
  const ref = win.event ?? (view.resultCause?.kind === 'event' ? view.resultCause.event : undefined)
  if (ref !== undefined) {
    const e = eventByRef(view, ref)
    return e?.kind === 'steal' && e.id === win.source ? e.cause : undefined
  }
  if (win.at !== undefined) return captionCause(view, win.at)
}

// Counted events have their own lifetime. A migrated row without a cause
// keeps its explicit fields even when a caption still happens to be visible.
function eventCause(view: Window, e: BoardEvent) {
  return view.eventCount !== undefined || e.offset ? e.cause : captionCause(view, e.at)
}

export function trashOwner(view: Window, e: Extract<BoardEvent, { kind: 'trash' }>) {
  if (e.role && e.cause?.kind === 'event')
    return captionOrdinal(view, e.cause.event) ?? (typeof e.cause.event === 'number' ? e.owner : undefined)
  if (e.owner !== undefined || !e.role) return e.owner
  const cause = eventCause(view, e)
  if (cause?.kind === 'entry') return cause.at
}

export function boostOwner(e: Extract<BoardEvent, { kind: 'run' }>) {
  if (e.cause?.kind === 'entry') return e.cause.at
  // Early recordings used a separate ordinal or the boost's own cursor.
  if (e.eventId === undefined) return e.boost?.paymentAt ?? (e.cause ? undefined : e.at)
}

// No accidental equality between an opaque key and a numeric old recording.
export function receiptKey(event?: EventRef, caption?: number) {
  return typeof event === 'string' ? 'id:' + event : event !== undefined ? 'e' + event : caption ? 'c' + caption : undefined
}

export function paymentKey(r: ResourceChange) {
  // Standalone charges may share the firing instruction as a cause.
  // That does not make them accounts of one combined payment.
  if (typeof r.owner === 'string') return
  return receiptKey(r.cause?.kind === 'event' ? r.cause.event : undefined,
    typeof r.owner === 'number' ? r.owner : undefined)
}

export function boostKey(e: Extract<BoardEvent, { kind: 'run' }>) {
  return e.cause?.kind === 'event' ? receiptKey(e.cause.event) : receiptKey(undefined, boostOwner(e))
}

// The previous counted format has event numbers but its payments still
// refer to captions. The debit chooses which namespace to look up.
export function breakKeys(view: Window, e: BoardEvent) {
  const key = receiptKey(eventRef(view, e))
  if (e.eventId !== undefined && key) return [key]
  return [key, receiptKey(undefined, e.at)].filter(k => k !== undefined)
}

// Earlier frames put some movement links in a separate receipt. Never
// treat a silent event's cursor, on its own, as the owner of the move.
export function movementOwner(view: View, e: BoardEvent, since: number) {
  const facts = view.boardReceipts
  if (e.kind === 'resolve' && (e.eventId || typeof e.ownerEvent === 'string')) return captionOrdinal(view, e.ownerEvent)
  if (e.kind === 'transfer' && (e.eventId || typeof e.revealEvent === 'string')) return captionOrdinal(view, e.revealEvent)
  if (e.kind === 'resolve')
    return captionOrdinal(view, e.ownerEvent) ?? e.owner ?? facts?.findLast(r => r.kind === 'resolve' && r.uid === e.uid)?.at
  if (e.kind === 'transfer' && e.revealed)
    return captionOrdinal(view, e.revealEvent) ?? e.revealAt ?? facts?.find(r => r.kind === 'transfer' && r.side === e.side &&
      r.eventAt === e.at && r.offset === e.offset)?.at
  if (e.kind === 'return') {
    const move = facts?.find(r => r.kind === 'move' && r.uid === e.uid && (r.event !== undefined || r.at > since))
    return e.eventId ? captionOrdinal(view, move?.event) : move?.at
  }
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
    // Only older, caption-owned receipts can borrow a caption's source.
    // A clipped event leaves its payment's explicit disclosure intact.
    const cause = r.cause?.kind === 'event' ? eventByRef(view, r.cause.event)?.cause
      : r.cause ?? (r.transactionId === undefined && typeof r.owner === 'number' && !r.fundingEvent
        ? captionCause(view, r.owner) : undefined)
    sourceLink(r, 'sourceId', cause, write)
  }
}
