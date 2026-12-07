import { useLanguage } from '../i18n/language.tsx'
import { ChatEventLine, ChatLog, useChatTimeline } from '../ChatLog.tsx'
import { rival, type ChatLine, type Snapshot } from '../../protocol.ts'
import { Glyph, Icon } from '../icons.tsx'
import { playerName, sideName } from '../playerName.ts'

type ConversationProps = {
  snap: Snapshot
  offline?: boolean
  opponentOnline?: boolean
  docked?: boolean
  unread: number
  read: (last: number) => void
}

export function ChatByline({ line, audience }: { line: ChatLine; audience?: string }) {
  const { t } = useLanguage()
  return <div className={'chatByline ' + (line.side ?? 'audience')}>
    <bdi>{line.mine ? t('You') : '@' + line.name}</bdi>
    <span>{t(line.side ? sideName(line.side) : 'Spectator')}</span>
    {audience && <span className="chatAudience">{t(audience)}</span>}
  </div>
}

export function Conversation({ snap, offline, opponentOnline, docked, unread, read }: ConversationProps) {
  const { t } = useLanguage()
  const { brief, chat = [], rewind } = snap
  const { entries, activity } = useChatTimeline(brief.id, chat)
  const seat = rival(brief.side)
  const name = brief.opponent ? playerName(brief.opponent) : t(sideName(seat))
  const status = offline ? 'Reconnecting' : snap.allowSpectatorChat || opponentOnline === undefined ? '' : opponentOnline ? 'Online' : 'Offline'
  const last = chat.at(-1)
  return (
    <>
      {!docked && <div className={'chatSeat ' + (snap.allowSpectatorChat ? 'audience' : seat)}>
        {snap.allowSpectatorChat ? <><Glyph name="watch" /> {t('Players and spectators')}</> : <><Icon name={seat} /><bdi>{name}</bdi></>}
        {status && <span role="status"><i className="seatPresence" data-status={status} />{t(status)}</span>}
      </div>}
      {entries.length ? (
        <ChatLog label={t('Table messages')} latest={last?.n} activity={activity} own={last?.mine} unread={unread} read={read}>
          {entries.map(m => 'joined' in m ? <ChatEventLine key={m.key} event={m} /> : (
            <div className={'chatLine ' + (m.side ?? 'audience')} key={m.n} data-own={m.mine || undefined}>
              <ChatByline line={m} />
              <p dir="auto">{m.text}</p>
            </div>
          ))}
        </ChatLog>
      ) : !rewind && <p className="chatEmpty">{t('Say hello or discuss a move.')}</p>}
    </>
  )
}
