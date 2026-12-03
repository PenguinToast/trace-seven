import { ChatLog } from '../ChatLog.tsx'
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
  const last = chat.at(-1)
  return (
    <>
      <div className={'chatSeat ' + seat}>
        <Icon name={seat} /><bdi>{name}</bdi>
        {status && <span role="status"><i className="seatPresence" data-status={status} />{status}</span>}
      </div>
      {chat.length ? (
        <ChatLog label="Table messages" latest={last?.n} own={last?.side === brief.side} unread={unread} read={read}>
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
        </ChatLog>
      ) : !rewind && <p className="chatEmpty">Say hello or discuss a move.</p>}
    </>
  )
}
