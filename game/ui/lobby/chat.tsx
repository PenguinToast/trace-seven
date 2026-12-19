import { catalogKey } from '../i18n/messages.ts'
import { pending, visibleLimit } from '../disabled.ts'
import { useEffect, useMemo, useState } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { rival, type ChatLine, type RoomInfo, type SpectatorRoom } from '../../protocol.ts'
import { ChatEventLine, ChatLog, useChatTimeline } from '../ChatLog.tsx'
import { roomReadKey } from '../chatRead.ts'
import { rpc, type Connection } from '../client.ts'
import { Glyph, Icon } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal } from '../shared.tsx'
import { tab } from '../storage.ts'
import { RoomSettings } from './RoomSettings.tsx'
import './chat.css'

export function LobbyChat({ conn, room, feed }: { conn: Connection; room?: RoomInfo; feed?: SpectatorRoom }) {
  const { t, locale } = useLanguage()
  const clock = useMemo(() => new Intl.DateTimeFormat(locale, { hour: 'numeric', minute: '2-digit' }), [locale])
  const sender = (line: ChatLine) => line.mine ? t('You') : '@' + line.name
  const [open, show] = useState(false)
  const [settings, showSettings] = useState(false)
  const [draft, edit] = useState('')
  const [sending, send] = useState(false)
  const [error, report] = useState('')
  const [read, mark] = useState(() => room?.side ? Number(tab.get(roomReadKey(room))) : undefined)
  const watching = room && !room.side
  const waiting = room?.side && !room.spectators && !room.seats[rival(room.side)]
  const title = t(room ? 'Room chat' : 'Lobby chat')
  const lines: ChatLine[] | undefined = watching ? feed?.lines : room ? room.chat : conn.lobby.chat
  const { entries, activity } = useChatTimeline(room?.id, lines ?? [])
  const last = lines?.at(-1)
  const latest = last?.n ?? 0
  const unread = read === undefined ? 0 : lines?.filter(line => line.n > read && !line.mine).length ?? 0
  const ready = conn.online && !!lines && !feed?.match && (!room || watching || !!room.chatId)
  const empty = waiting ? 'Chat opens when the other player joins.'
    : !conn.online ? 'Reconnecting…' : !ready ? 'Connecting…' : ''
  const icon = !room ? 'chat' : room.spectators ? 'watch' : 'lock'
  const hint = !room ? 'Visible to signed-in players for up to 24 hours.'
    : !room.spectators ? 'Only the two players can read this chat.'
    : room.allowSpectatorChat ? 'Players and spectators share this chat throughout the game.'
    : 'Players and spectators share this chat until the deal. Then only players can chat.'

  // A subscription starts with recent history. Seats keep their read
  // position through the deal.
  useEffect(() => {
    if (lines && read === undefined) mark(latest)
  }, [!!lines, latest, read])
  useEffect(() => {
    if (room?.chatId && read) tab.set(roomReadKey(room), String(read))
  }, [read, room?.chatId])

  async function submit() {
    const text = draft.trim()
    if (!text || !ready || sending) return
    send(true)
    report('')
    try {
      if (watching) await rpc('spectatorChat', { room: room.id, text })
      else if (room) await rpc('roomChat', { room: room.id, chatId: room.chatId, text })
      else await rpc('lobbyChat', { text })
      edit(current => current === draft ? '' : current)
    } catch (e) {
      report((e as Error).message)
    } finally {
      send(false)
    }
  }

  const panel = <section className="mpChat" aria-label={title}>
    <div className="mpChatHead">
      <h2><Icon name={icon} />{title}</h2>
      {watching && <button className="bare mpWatching" aria-label={t('Room settings')} aria-haspopup="dialog"
        onClick={e => { e.currentTarget.focus({ preventScroll: true }); showSettings(true) }}>
        <strong>{room.title}</strong><Glyph name="info" />
      </button>}
      {watching && settings && <Modal menu label={t('Room settings')} close={() => showSettings(false)}>
        <h2>{t('Room settings')}</h2>
        <RoomSettings room={room} />
      </Modal>}
      <span>{t(hint)}</span>
    </div>
    <ChatLog label={t(room ? 'Room chat messages' : 'Lobby chat messages')} latest={last?.n} activity={activity} own={last?.mine} unread={unread} read={mark}>
      {!entries.length && empty && <p className="mpChatEmpty">{t(empty)}</p>}
      {entries.map(line => 'joined' in line ? <ChatEventLine key={line.key} event={line} /> : <div className={'mpMessage ' + (line.side ?? '')} key={line.n} data-mine={line.mine}>
        <div>
          <bdi>{sender(line)}{room && <> · {t(line.side ? sideName(line.side) : 'Spectator')}</>}</bdi>
          <time dateTime={new Date(line.at).toISOString()} title={new Date(line.at).toLocaleString(locale)}>
            {clock.format(line.at)}
          </time>
        </div>
        <p dir="auto">{line.text}</p>
      </div>)}
    </ChatLog>
    {!waiting && <form onSubmit={e => { e.preventDefault(); void submit() }}>
      <input maxLength={500} autoComplete="off" enterKeyHint="send" value={draft}
        aria-label={t(room ? 'Room message' : 'Lobby message')}
        placeholder={t(room ? 'Message the room' : 'Message the lobby')}
        onChange={e => { edit(e.currentTarget.value); report('') }} />
      <button aria-label={t('Send message')} disabled={pending(!ready || sending) || visibleLimit(!draft.trim(), 'input')}
        onMouseDown={e => e.preventDefault()}>
        {sending ? <Icon name="resolving" /> : t('Send')}
      </button>
    </form>}
    {error && <p role="alert">{t(catalogKey(error))}</p>}
  </section>
  if (watching) return panel
  return <>
    {(!waiting || !!entries.length) && <button className="mpChatToggle" aria-haspopup="dialog"
      onClick={() => show(true)}>
      <Icon name={icon} /><strong>{title}</strong>
      <span>{last ? <><bdi>{sender(last)}</bdi> · <bdi>{last.text}</bdi></>
        : t(waiting ? 'Waiting for a player' : !room ? 'Public' : room.spectators ? 'Shared' : 'Players only')}</span>
      {!!unread && <b>{t('{count} new', { count: unread })}</b>}
      <Glyph name="chevron" />
    </button>}
    {open ? <Modal label={title} close={() => show(false)}>{panel}</Modal> : panel}
  </>
}
