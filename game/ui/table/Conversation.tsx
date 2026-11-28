import { useEffect, useRef } from 'react'
import { rival, type Snapshot } from '../../protocol.ts'
import { Icon } from '../icons.tsx'
import { playerName } from '../playerName.ts'
import { capitalize } from './presentation.ts'

type ConversationProps = {
  snap: Snapshot
  offline?: boolean
  opponentOnline?: boolean
  unread: number
  read: (last: number) => void
}

export function Conversation({ snap, offline, opponentOnline, unread, read }: ConversationProps) {
  const { brief, chat = [], rewind } = snap
  const seat = rival(brief.side)
  const name = brief.opponent ? playerName(brief.opponent) : capitalize(seat)
  const status = offline ? 'Reconnecting' : opponentOnline === undefined ? '' : opponentOnline ? 'Online' : 'Offline'
  const log = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  const last = chat.at(-1)
  function latest() {
    const el = log.current
    if (!el) return
    el.scrollTop = el.scrollHeight
    following.current = true
    if (last && !document.hidden) read(last.n)
  }
  useEffect(() => {
    if (last?.side === brief.side) following.current = true
    function follow() {
      if (following.current) latest()
    }
    // Wait for showModal() so the scroll range exists. Incoming messages
    // must not pull the reader away from an earlier part of the exchange.
    const frame = requestAnimationFrame(follow)
    document.addEventListener('visibilitychange', follow)
    return () => {
      cancelAnimationFrame(frame)
      document.removeEventListener('visibilitychange', follow)
    }
  }, [last?.n, !!rewind])
  return (
    <>
      <div className={'chatSeat ' + seat}>
        <Icon name={seat} /><bdi>{name}</bdi>
        {status && <span role="status"><i className="seatPresence" data-status={status} />{status}</span>}
      </div>
      {chat.length ? (
        <div className="chatScroll">
          <div className="chatLines" role="log" aria-label="Table messages" ref={log}
            onScroll={e => {
              const el = e.currentTarget
              following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 16
              if (following.current && last && !document.hidden) read(last.n)
            }}>
            {chat.map((m, i) => {
              const me = m.side === brief.side
              const speaker = me ? 'You' : capitalize(seat)
              return (
                <div className={'chatLine ' + m.side} key={m.n} data-own={me || undefined}>
                  {m.side !== chat[i - 1]?.side && <small>{speaker}</small>}
                  <p dir="auto">{m.text}</p>
                </div>
              )
            })}
          </div>
          {!!unread && !following.current && (
            <button className="chatJump" onClick={latest}>{unread} new <Icon name="down" /></button>
          )}
        </div>
      ) : !rewind && <p className="chatEmpty">Say hello or discuss a move.</p>}
    </>
  )
}
