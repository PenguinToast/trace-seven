import { memo } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { ChatEventLine, ChatLog, useChatTimeline } from '../ChatLog.tsx'
import { rival, type ChatLine, type Snapshot } from '../../protocol.ts'
import { Glyph, Icon } from '../icons.tsx'
import { playerName, sideName } from '../playerName.ts'
import { LogTime, useLogClock, type LogClock } from './LogTime.tsx'

type ConversationProps = {
  snap: Snapshot
  offline?: boolean
  opponentOnline?: boolean
  docked?: boolean
  unread: number
  read: (last: number) => void
}

export function ChatByline({ line, audience, clock }: { line: ChatLine; audience?: string; clock?: LogClock }) {
  const { t } = useLanguage()
  const name = line.mine ? t('You') : '@' + line.name
  const role = t(line.side ? sideName(line.side) : 'Spectator')
  const sender = <><bdi>{name}</bdi><span>{role}</span></>
  const className = 'chatByline ' + (line.side ?? 'audience')
  if (clock) return <LogTime clock={clock} first={line.at} last={line.at} className={className} label={name + ' · ' + role}>
    {sender}<Icon name="clock" />
  </LogTime>
  return <div className={className}>
    {sender}
    {audience && <span className="chatAudience">{t(audience)}</span>}
  </div>
}

export const Conversation = memo(function Conversation({ snap, offline, opponentOnline, docked, unread, read }: ConversationProps) {
  const { t } = useLanguage()
  const { brief, chat = [], rewind } = snap
  const clock = useLogClock(false, !brief.winner)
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
              <ChatByline line={m} clock={clock} />
              <p dir="auto">{m.text}</p>
            </div>
          ))}
        </ChatLog>
      ) : !rewind && <p className="chatEmpty">{t('Say hello or discuss a move.')}</p>}
    </>
  )
})
