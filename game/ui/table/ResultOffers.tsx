import type { NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useRef, useState } from 'react'
import { canOfferResult, replayExpired, rewindBlock, rival, type Brief, type RoomInfo } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import type { Navigation } from '../navigation.ts'
import { boardCommand } from '../client.ts'
import { Modal } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'

type Offer = 'share' | 'rematch' | 'swapRematch'

export function ResultOffers({ b, disabled, nav, room }: {
  b: Brief
  disabled: NativeDisabled
  nav: Navigation
  room?: RoomInfo
}) {
  const { t } = useLanguage()
  const [dialog, open] = useState<'rematch' | 'share'>()
  const other = rival(b.side)
  const canOffer = canOfferResult(b)
  const shareOffered = canOffer && !!b.opponent?.share
  const legacyOffer = shareOffered && !b.grantedView && !b.shared
  const rewindOpen = !rewindBlock(b)
  const matchOffered = canOffer && !!b.opponent?.rematch
  const rematch = b.swapSides ? 'swapRematch' : 'rematch'
  const nextSide = b.swapSides ? other : b.side
  const roomId = canOffer && b.rematched && room?.side === nextSide && !room.match ? room.id : undefined
  // A result opened from history, replay or another tab stays put. Only
  // follow an agreement made here, and only into an unstarted room.
  const follow = useRef(false)
  useEffect(() => {
    if (!b.rematch) follow.current = false
    if (follow.current && roomId) nav.room(roomId)
  }, [b.rematch, roomId])
  useEffect(() => {
    open(undefined)
  }, [b.revision, shareOffered, matchOffered, b.share, b.rematch, b.grantedView, disabled])

  async function vote(topic: Offer, accept: boolean) {
    open(undefined)
    if (topic !== 'share') follow.current = true
    try {
      await boardCommand(b, topic, { accept, grant: topic === 'share' || undefined })
    } catch (err) {
      if (topic !== 'share') follow.current = false
      throw err
    }
  }
  function dismiss(offer: Offer, by: Side) {
    open(undefined)
    if (offer !== 'share') follow.current = false
    return boardCommand(b, 'dismissOffer', { offer, by })
  }
  const incoming = matchOffered && !b.rematched
  const sameSide = t('Play {0} again', { 0: t(sideName(b.side)) })
  const switchSides = t(`Switch to ${sideName(other)}` as const)
  return (
    <section className="resultOffers" aria-label={t('Multiplayer options')}>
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
          roomId && <button className="primary" onClick={() => nav.room(roomId)}>{t('Return to room')}</button>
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
            <button className={b.side} onClick={() => vote('rematch', false)}>
              <Glyph name={b.side} /> {sameSide}
            </button>
            <button className={other} onClick={() => vote('swapRematch', false)}>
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
            {legacyOffer && <button onClick={() => dismiss('share', other)}>{t('Decline')}</button>}
            <button className="primary" onClick={() => vote('share', shareOffered)}>{t('Share my view')}</button>
          </div>
        </Modal>
      )}
    </section>
  )
}
