import { useEffect, useRef, useState } from 'react'
import { rewindBlock, rival, type Brief, type RoomInfo } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import type { Navigation } from '../navigation.ts'
import { boardCommand } from '../client.ts'
import { Modal } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'

type Offer = 'share' | 'rematch' | 'swapRematch'

export function ResultOffers({ b, disabled, nav, room }: {
  b: Brief
  disabled: boolean
  nav: Navigation
  room?: RoomInfo
}) {
  const [dialog, open] = useState<'rematch' | 'share'>()
  const other = rival(b.side)
  const shareOffered = !!b.opponent?.share
  const legacyOffer = shareOffered && !b.grantedView && !b.shared
  const rewindOpen = !rewindBlock(b)
  const matchOffered = !!b.opponent?.rematch
  const rematch = b.swapSides ? 'swapRematch' : 'rematch'
  const nextSide = b.swapSides ? other : b.side
  const roomId = b.rematched && room?.side === nextSide && !room.match ? room.id : undefined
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
  const seat = b.swapSides ? 'Switch to ' + sideName(nextSide) : 'Play ' + sideName(nextSide) + ' again'
  return (
    <section className="resultOffers" aria-label="Multiplayer options">
      <div className="replayAccess" aria-live="polite">
        <span>{b.shared ? 'Full replay shared with opponent · Rewind closed' :
          b.grantedView === b.side ? 'Your view shared with opponent · Rewind closed' :
          b.grantedView === other ? 'Opponent’s view shared · Rewind closed' :
          b.share ? 'Replay sharing requested' : legacyOffer ? 'Opponent offered a full replay' : 'Replay · Your view only'}</span>
        {b.shared || b.grantedView === b.side ? <Glyph name="check" /> : b.share ? (
          <button className="bare" disabled={disabled} onClick={() => dismiss('share', b.side)}>Withdraw</button>
        ) : (
          <button className="bare" disabled={disabled} aria-haspopup="dialog" onClick={() => open('share')}>
            {legacyOffer ? 'Review offer' : 'Share my view'}
          </button>
        )}
      </div>
      <div aria-live="polite">
        {b.rematched && !b.shared && !b.grantedView && <p className="rematchStatus">Rematch accepted · Rewind closed</p>}
        {!b.rematched && (incoming || b.rematch) && (
          <p className="rematchStatus">
            <b>{incoming ? 'Rematch offered' : 'Waiting for opponent'} · {seat}</b>
            {incoming && <span>Accept to reopen your room{rewindOpen && ' and close rewind'}.</span>}
          </p>
        )}
      </div>
      <div className="resultFooter">
        {b.rematched ? (
          roomId && <button className="primary" onClick={() => nav.room(roomId)}>Return to room</button>
        ) : incoming ? (
          <>
            <button className="primary" disabled={disabled} onClick={() => vote(rematch, true)}>Accept rematch</button>
            <button disabled={disabled} onClick={() => dismiss(rematch, other)}>Decline</button>
          </>
        ) : b.rematch ? (
          <button disabled={disabled} onClick={() => dismiss(rematch, b.side)}>Withdraw rematch</button>
        ) : (
          <button className="primary" disabled={disabled} aria-haspopup="dialog" onClick={() => open('rematch')}>Rematch</button>
        )}
        <button className="bare" onClick={() => nav.go('lobby')}>Lobby</button>
      </div>
      {dialog === 'rematch' && (
        <Modal label="Offer rematch" close={() => open(undefined)}>
          <h2>Offer a rematch</h2>
          <p>If your opponent accepts, you both return to your room.{rewindOpen && ' Rewind will close for this match.'}</p>
          <div className="offerChoices">
            <button className={b.side} onClick={() => vote('rematch', false)}>
              <Glyph name={b.side} /> Play {sideName(b.side)} again
            </button>
            <button className={other} onClick={() => vote('swapRematch', false)}>
              <Glyph name={other} /> Switch to {sideName(other)}
            </button>
          </div>
        </Modal>
      )}
      {dialog === 'share' && (
        <Modal label="Share my view" close={() => open(undefined)}>
          <h2>Share your view with your opponent?</h2>
          <p>Your opponent can see and download your private cards and decisions for this match.
            When you both share, you can also see both deck orders. Sharing is permanent{rewindOpen && ' and closes rewind'}.</p>
          <div className="offerChoices">
            {legacyOffer && <button onClick={() => dismiss('share', other)}>Decline</button>}
            <button className="primary" onClick={() => vote('share', shareOffered)}>Share my view</button>
          </div>
        </Modal>
      )}
    </section>
  )
}
