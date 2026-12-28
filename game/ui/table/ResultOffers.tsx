import { pending } from '../disabled.ts'
import { errorMessage } from '../../engine/messageError.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useRef, useState } from 'react'
import { canOfferResult, replayExpired, rewindBlock, rival, type Brief, type RoomInfo } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import type { Navigation } from '../navigation.ts'
import { boardCommand, type Connection } from '../client.ts'
import { Modal } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'

type Offer = 'share' | 'rematch' | 'swapRematch'
type Change = { offer: Offer; accept: boolean } | { offer: Offer; by: Side }
type Request = { from: Brief; change: Change; confirmed: boolean; rechecked?: boolean }

function offerChanged({ from, change }: Request, b: Brief) {
  if (from.branch !== b.branch || from.revision !== b.revision || !canOfferResult(b)) return true
  if (change.offer === 'share')
    return from.share !== b.share || from.shared !== b.shared || from.grantedView !== b.grantedView ||
      from.opponent?.share !== b.opponent?.share
  return from.rematch !== b.rematch || from.opponent?.rematch !== b.opponent?.rematch ||
    from.swapSides !== b.swapSides
}

// Votes change the result without advancing the game revision. Wait for
// both the command receipt and the changed offer, in either order. Keep
// the request and the decision to follow above the table's DOM recovery.
export function useResultOffers(b: Brief, room: RoomInfo | undefined, nav: Navigation, conn: Connection, blocked: boolean) {
  const sending = useRef<'sent' | 'observed' | undefined>(undefined)
  const [request, setRequest] = useState<Request>()
  const follow = useRef<Request | undefined>(undefined)
  const canOffer = canOfferResult(b)
  const nextSide = b.swapSides ? rival(b.side) : b.side
  const roomId = canOffer && b.rematched && room?.side === nextSide && !room.match ? room.id : undefined
  const disabled = pending(!conn.online || blocked || !!request)

  useEffect(() => {
    // The other player can already have withdrawn the offer by the
    // time our receipt arrives. Remember the intervening update.
    if (request && offerChanged(request, b)) sending.current = 'observed'
    if (request?.confirmed && (sending.current === 'observed' || request.rechecked)) {
      sending.current = undefined
      setRequest(undefined)
      if (request.change.offer !== 'share')
        follow.current = 'accept' in request.change ? request : undefined
    }
    // Never follow another tab's vote, a later branch or a different side.
    // Leaving the result for a replay also cancels automatic navigation.
    const intent = follow.current
    if (!intent) return
    if (!canOffer || !b.rematch || blocked || intent.from.branch !== b.branch ||
        intent.from.revision !== b.revision || (intent.change.offer === 'swapRematch') !== !!b.swapSides) {
      follow.current = undefined
    } else if (roomId && !disabled) {
      follow.current = undefined
      nav.room(roomId)
    }
  }, [b, blocked, canOffer, disabled, request, roomId, nav])

  useEffect(() => {
    // An offer can be made and withdrawn between two deliveries, e.g.
    // while reconnecting. Only a read ordered after the receipt can
    // distinguish that from an old board. A timer alone never frees input.
    if (!request?.confirmed || request.rechecked || !conn.online) return
    let active = true
    const check = window.setTimeout(async () => {
      try {
        const current = await conn.recheckTable(request.from.id)
        if (active && current) setRequest({ ...request, rechecked: true })
      } catch (error) {
        if (!active) return
        sending.current = undefined
        setRequest(undefined)
        conn.report(errorMessage(error))
      }
    }, 2000)
    return () => { active = false; clearTimeout(check) }
  }, [request, conn.online, conn.handoffs])

  async function submit(change: Change) {
    // The ref also covers a second press before React disables the buttons.
    if (!canOffer || disabled || sending.current) return
    sending.current = 'sent'
    const attempt = { from: b, change, confirmed: false }
    setRequest(attempt)
    try {
      if ('by' in change) await boardCommand(b, 'dismissOffer', change)
      else await boardCommand(b, change.offer, { accept: change.accept, grant: change.offer === 'share' || undefined })
      setRequest({ ...attempt, confirmed: true })
    } catch (error) {
      sending.current = undefined
      setRequest(undefined)
      conn.report(errorMessage(error))
    }
  }
  return { disabled, busy: !!request, roomId, submit }
}

export function ResultOffers({ b, nav, actions }: {
  b: Brief; nav: Navigation; actions: ReturnType<typeof useResultOffers>
}) {
  const { disabled, busy, roomId, submit } = actions
  const { t } = useLanguage()
  const [dialog, open] = useState<'rematch' | 'share'>()
  const other = rival(b.side)
  const canOffer = canOfferResult(b)
  const shareOffered = canOffer && !!b.opponent?.share
  const legacyOffer = shareOffered && !b.grantedView && !b.shared
  const rewindOpen = !rewindBlock(b)
  const matchOffered = canOffer && !!b.opponent?.rematch
  const rematch = b.swapSides ? 'swapRematch' : 'rematch'
  useEffect(() => {
    open(undefined)
  }, [b.branch, b.revision, shareOffered, matchOffered, b.share, b.rematch, b.swapSides, b.grantedView, disabled])

  function vote(offer: Offer, accept: boolean) {
    open(undefined)
    return submit({ offer, accept })
  }
  function dismiss(offer: Offer, by: Side) {
    open(undefined)
    return submit({ offer, by })
  }
  const incoming = matchOffered && !b.rematched
  const sameSide = t('Play {0} again', { 0: t(sideName(b.side)) })
  const switchSides = t(`Switch to ${sideName(other)}` as const)
  return (
    <section className="resultOffers" aria-label={t('Multiplayer options')} aria-busy={busy}>
      <div className="replayAccess" aria-live="polite">
        <span>{replayExpired(b) ? t('Replay expired') : b.shared ? t('Full replay shared with opponent · Rewind closed') :
          b.grantedView === b.side ? t('Your view shared with opponent · Rewind closed') :
          b.grantedView === other ? t('Opponent’s view shared · Rewind closed') :
          canOffer && b.share ? t('Replay sharing requested') : legacyOffer ? t('Opponent offered a full replay') : t('Replay · Your view only')}</span>
        {!canOffer ? null : b.shared || b.grantedView === b.side ? <Glyph name="check" /> : b.share ? (
          <button className="bare" disabled={disabled} onClick={() => dismiss('share', b.side)}>{t('Withdraw')}</button>
        ) : (
          <button className="bare" disabled={disabled} aria-haspopup="dialog" onClick={() => open('share')}>
            {legacyOffer ? t('Review offer') : t('Share my view')}
          </button>
        )}
      </div>
      <div aria-live="polite">
        {b.rematched && !b.shared && !b.grantedView && <p className="rematchStatus">{t('Rematch accepted · Rewind closed')}</p>}
        {canOffer && !b.rematched && (incoming || b.rematch) && (
          <p className="rematchStatus">
            <b>{incoming ? t('Rematch offered') : t('Waiting for opponent')} · {b.swapSides ? switchSides : sameSide}</b>
            {incoming && <span>{t(rewindOpen ? 'Accept to reopen your room and close rewind.' : 'Accept to reopen your room.')}</span>}
          </p>
        )}
      </div>
      <div className="resultFooter">
        {!canOffer ? null : b.rematched ? (
          roomId && <button className="primary" disabled={disabled} onClick={() => nav.room(roomId)}>{t('Return to room')}</button>
        ) : incoming ? (
          <>
            <button className="primary" disabled={disabled} onClick={() => vote(rematch, true)}>{t('Accept rematch')}</button>
            <button disabled={disabled} onClick={() => dismiss(rematch, other)}>{t('Decline')}</button>
          </>
        ) : b.rematch ? (
          <button disabled={disabled} onClick={() => dismiss(rematch, b.side)}>{t('Withdraw rematch')}</button>
        ) : (
          <button className="primary" disabled={disabled} aria-haspopup="dialog" onClick={() => open('rematch')}>{t('Rematch')}</button>
        )}
        <button className="bare" onClick={() => nav.go('lobby')}>{t('Lobby')}</button>
      </div>
      {canOffer && dialog === 'rematch' && (
        <Modal label={t('Offer rematch')} close={() => open(undefined)}>
          <h2>{t('Offer a rematch')}</h2>
          <p>{t('If your opponent accepts, you both return to your room.')}{rewindOpen && ' ' + t('Rewind will close for this match.')}</p>
          <div className="offerChoices">
            <button className={b.side} disabled={disabled} onClick={() => vote('rematch', false)}>
              <Glyph name={b.side} /> {sameSide}
            </button>
            <button className={other} disabled={disabled} onClick={() => vote('swapRematch', false)}>
              <Glyph name={other} /> {switchSides}
            </button>
          </div>
        </Modal>
      )}
      {canOffer && dialog === 'share' && (
        <Modal label={t('Share my view')} close={() => open(undefined)}>
          <h2>{t('Share your view with your opponent?')}</h2>
          <p>{t('Your opponent can see and download your private cards and decisions for this match. When you both share, you can also see both deck orders.')}
            {' '}{t(rewindOpen ? 'Sharing is permanent and closes rewind.' : 'Sharing is permanent.')}</p>
          <div className="offerChoices">
            {legacyOffer && <button disabled={disabled} onClick={() => dismiss('share', other)}>{t('Decline')}</button>}
            <button className="primary" disabled={disabled} onClick={() => vote('share', shareOffered)}>{t('Share my view')}</button>
          </div>
        </Modal>
      )}
    </section>
  )
}
