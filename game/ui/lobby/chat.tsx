import { useEffect, useState } from 'react'
import { playerName, rival, type ChatLine, type LobbyChatLine, type RoomInfo } from '../../protocol.ts'
import { ChatLog } from '../ChatLog.tsx'
import { roomReadKey } from '../chatRead.ts'
import { rpc, type Connection } from '../client.ts'
import { Glyph, Icon } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { tab } from '../storage.ts'
import './chat.css'

const clock = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' })
type Line = ChatLine | LobbyChatLine

export function LobbyChat({ conn, room }: { conn: Connection; room?: RoomInfo }) {
  const [open, show] = useState(false)
  const [draft, edit] = useState('')
  const [sending, send] = useState(false)
  const [error, report] = useState('')
  const [read, mark] = useState(() => room ? Number(tab.get(roomReadKey(room))) : undefined)
  const opponent = room?.side && room.seats[rival(room.side)]
  const waiting = room && !opponent
  const title = room ? 'Room chat' : 'Lobby chat'
  const lines = room ? room.chat : conn.lobby.chat
  const last = lines?.at(-1)
  const latest = last?.n ?? 0
  const mine = (line: Line) => 'side' in line ? line.side === room?.side : line.mine
  const sender = (line: Line) => mine(line) ? 'You'
    : 'name' in line ? '@' + line.name : opponent ? playerName(opponent) : 'Opponent'
  const unread = read === undefined ? 0 : lines?.filter(line => line.n > read && !mine(line)).length ?? 0
  const ready = conn.online && !!lines && (!room || !!room.chatId)
  const empty = waiting ? 'Chat opens when the other player joins.'
    : !conn.online ? 'Reconnecting…' : !ready ? 'Connecting…'
    : room ? 'Say hello before you play.' : 'Looking for a game? Ask who’s free to play.'
  const hint = room ? 'Private to both players. Continues at the table.'
    : 'Visible to signed-in players for up to 24 hours.'

  // A directory subscription starts with recent history. Only later
  // arrivals count as new. Private conversations retain their read position.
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
      if (room) await rpc('roomChat', { room: room.id, chatId: room.chatId, text })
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
      <h2><Icon name={room ? 'lock' : 'chat'} />{title}</h2>
      <span>{hint}</span>
    </div>
    <ChatLog label={title + ' messages'} latest={last?.n} own={last && mine(last)} unread={unread} read={mark}>
      {!lines?.length && <p className="mpChatEmpty">{empty}</p>}
      {lines?.map(line => <div className="mpMessage" key={line.n} data-mine={mine(line) || undefined}>
        <div>
          <bdi>{sender(line)}</bdi>
          {'at' in line && <time dateTime={new Date(line.at).toISOString()} title={new Date(line.at).toLocaleString()}>
            {clock.format(line.at)}
          </time>}
        </div>
        <p dir="auto">{line.text}</p>
      </div>)}
    </ChatLog>
    {!waiting && <form onSubmit={e => { e.preventDefault(); void submit() }}>
      <input maxLength={500} autoComplete="off" enterKeyHint="send" value={draft}
        aria-label={room ? 'Room message' : 'Lobby message'}
        placeholder={room ? 'Message your opponent' : 'Message the lobby'}
        onChange={e => { edit(e.currentTarget.value); report('') }} />
      <button aria-label="Send message" disabled={!ready || sending || !draft.trim()}
        onMouseDown={e => e.preventDefault()}>
        {sending ? <Icon name="resolving" /> : 'Send'}
      </button>
    </form>}
    {error && <p role="alert">{error}</p>}
  </section>
  return <>
    {!waiting && <button className="mpChatToggle" aria-haspopup="dialog"
      onClick={() => show(true)}>
      <Icon name={room ? 'lock' : 'chat'} /><strong>{title}</strong>
      <span>{last ? <><bdi>{sender(last)}</bdi> · <bdi>{last.text}</bdi></> : room ? 'Players only' : 'Public'}</span>
      {!!unread && <b>{unread} new</b>}
      <Glyph name="chevron" />
    </button>}
    {open ? <Modal label={title} close={() => show(false)}>{panel}</Modal> : panel}
  </>
}
