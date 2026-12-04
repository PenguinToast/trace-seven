import { ChatLog } from '../ChatLog.tsx'
import { rival, type ChatLine, type Snapshot } from '../../protocol.ts'
import { Glyph, Icon } from '../icons.tsx'
import { playerName, sideName } from '../playerName.ts'

type ConversationProps = {
  snap: Snapshot
  offline?: boolean
  opponentOnline?: boolean
  unread: number
  read: (last: number) => void
}

export function ChatByline({ line, audience }: { line: ChatLine; audience?: string }) {
  return <div className={'chatByline ' + (line.side ?? 'audience')}>
    <bdi>{line.mine ? 'You' : '@' + line.name}</bdi>
    <span>{line.side ? sideName(line.side) : 'Spectator'}</span>
    {audience && <span className="chatAudience">{audience}</span>}
  </div>
}

export function Conversation({ snap, offline, opponentOnline, unread, read }: ConversationProps) {
  const { brief, chat = [], rewind } = snap
  const seat = rival(brief.side)
  const name = brief.opponent ? playerName(brief.opponent) : sideName(seat)
  const status = offline ? 'Reconnecting' : snap.allowSpectatorChat || opponentOnline === undefined ? '' : opponentOnline ? 'Online' : 'Offline'
  const last = chat.at(-1)
  return (
    <>
      <div className={'chatSeat ' + (snap.allowSpectatorChat ? 'audience' : seat)}>
        {snap.allowSpectatorChat ? <><Glyph name="watch" /> Players and spectators</> : <><Icon name={seat} /><bdi>{name}</bdi></>}
        {status && <span role="status"><i className="seatPresence" data-status={status} />{status}</span>}
      </div>
      {chat.length ? (
        <ChatLog label="Table messages" latest={last?.n} own={last?.mine} unread={unread} read={read}>
          {chat.map(m => (
            <div className={'chatLine ' + (m.side ?? 'audience')} key={m.n} data-own={m.mine || undefined}>
              <ChatByline line={m} />
              <p dir="auto">{m.text}</p>
            </div>
          ))}
        </ChatLog>
      ) : !rewind && <p className="chatEmpty">Say hello or discuss a move.</p>}
    </>
  )
}
