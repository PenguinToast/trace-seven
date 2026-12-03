import { useEffect, useRef, useState } from 'react'
import { replayExpired, rival, sides, type RoomInfo } from '../protocol.ts'
import { formats } from '../catalog.ts'
import type { Side } from '../types.ts'
import { rpc, type Connection } from './client.ts'
import type { Navigation } from './navigation.ts'
import type { Library } from './deckPicker.tsx'
import type { BackChoice } from './cards/CardBackSettings.tsx'
import { Glyph, Icon } from './icons.tsx'
import { playerName, sideName } from './playerName.ts'
import { parseLobbyLink, validRoom } from './lobby/invite.ts'
import { CreateRoom } from './lobby/setup.tsx'
import { WaitingRoom } from './lobby/room.tsx'
import { LobbySound } from './audio/LobbySound.tsx'
import { useLobbyAlerts } from './audio/lobby.ts'
import { LobbyChat } from './lobby/chat.tsx'
import { roomUnread } from './chatRead.ts'
import './lobby/style.css'

type Props = { conn: Connection; all: Library; nav: Navigation; backs: BackChoice; target?: string }

function RoomRow({ title, side, detail, action, open }: {
  title: string; side: Side | 'watch'; detail: string; action: string; open: () => void
}) {
  return (
    <button className={'mpRow ' + side} onClick={open}>
      <Icon name={side} />
      <span><strong>{title}</strong><span>{detail}</span></span>
      <b>{action} <Glyph name="chevron" /></b>
    </button>
  )
}

function Directory({ conn, nav, error, report }: Props & { error: string; report: (text: string) => void }) {
  const [code, setCode] = useState('')
  const [creating, create] = useState(false)
  useEffect(conn.followLobby, [conn.lobbySession])
  const { rooms } = conn.lobby
  const waiting = rooms.filter(r => r.side && !r.match)
  const playing = nav.games.filter(b => b.room && !b.winner)
  const offers = nav.games.filter(b => b.room && b.winner && !replayExpired(b) && !b.rematched && (b.rematch || b.opponent?.rematch))
  const open = rooms.filter(r => !r.side && !r.private && !r.match && sides.some(s => !r.seats[s]))
  const live = rooms.filter(r => !r.side && !r.private && r.spectators && r.match)
  return (
    <main className="mp sheet">
      <div className="mpLead">
        <header className="mpHead">
          <h1>Multiplayer</h1>
          <button className="primary" disabled={!conn.online} onClick={() => create(true)}>
            <Glyph name="plus" />Create room
          </button>
        </header>
        <form className="mpJoin" onSubmit={e => {
          e.preventDefault()
          try {
            const target = parseLobbyLink(code, location.origin, conn.lobby.publicOrigins)
            if ('match' in target) nav.spectate(target.match, target.fullKey, target.perspective)
            else nav.room(target.room)
          }
          catch (e) { report((e as Error).message) }
        }}>
          <input aria-label="Invite code or link" placeholder="Room code, invite or watch link"
            autoComplete="off" autoCapitalize="off" spellCheck={false} value={code}
            onChange={e => { setCode(e.target.value); report('') }} />
          <LobbySound />
          <button disabled={!code.trim() || !conn.online}>Open</button>
        </form>
      </div>
      <LobbyChat key={conn.lobbySession} conn={conn} />
      <div className="mpContent">
        {error && <p role="alert">{error}</p>}
        {!conn.online && <p role="status">Connecting to the lobby…</p>}
        {!!(playing.length || waiting.length || offers.length) && <section>
          <h2>Your tables</h2>
          {playing.map(b => {
            return <RoomRow key={b.id} title={b.title} side={b.side}
              detail={sideName(b.side) + (b.opponent ? ' vs ' + playerName(b.opponent) : ' · In play')}
              action="Resume" open={() => nav.watch(b.id)} />
          })}
          {offers.map(b => {
            const side = b.swapSides ? rival(b.side) : b.side
            return <RoomRow key={b.id} title={b.title} side={side}
              detail={(b.rematch ? 'Rematch requested' : 'Rematch offered') + ' · Play ' + sideName(side)}
              action="Review" open={() => nav.watch(b.id)} />
          })}
          {waiting.map(r => {
            const side = r.side!
            const opponent = r.seats[rival(side)]
            const status = !opponent ? 'Open seat' : opponent.ready ? 'Opponent ready' : 'Preparing'
            const unread = roomUnread(r)
            return <RoomRow key={r.id} side={side} title={r.title}
              detail={sideName(side) + ' · ' + formats[r.format] + ' · ' + status}
              action={unread ? unread + ' new' : 'Return'} open={() => nav.room(r.id)} />
          })}
        </section>}
        <section>
          <h2>Open seats</h2>
          {!open.length && conn.online && <div className="mpEmpty">
            <Icon name="lobby" />
            <span>No public seats available. Create a room or use an invite.</span>
          </div>}
          {open.map(r => {
            const side = r.seats.corp ? 'runner' : 'corp'
            const opponent = r.seats[rival(side)]!
            return <RoomRow key={r.id} side={side} title={r.title} action={sideName(side)}
              detail={formats[r.format] + ' · ' + playerName(opponent) + (opponent.online ? '' : ' · Offline')}
              open={() => nav.room(r.id)} />
          })}
        </section>
        {!!live.length && <section>
          <h2>Watch live</h2>
          {live.map(r => <RoomRow key={r.id} title={r.title} side="watch" action="Watch"
            detail={formats[r.format] + ' · ' + playerName(r.seats.corp!) + ' vs ' + playerName(r.seats.runner!)}
            open={() => nav.spectate(r.match!)} />)}
        </section>}
      </div>
      {creating && <CreateRoom user={conn.user} online={conn.online}
        enter={nav.room} close={() => create(false)} />}
    </main>
  )
}

export function Lobby(props: Props) {
  const { target, conn, nav } = props
  useLobbyAlerts(conn, target)
  const [error, report] = useState('')
  const [preview, setPreview] = useState<RoomInfo>()
  const [retry, refresh] = useState(0)
  const live = conn.lobby.rooms.find(r => r.id === target)
  const room = live ?? (preview?.id === target ? preview : undefined)
  useEffect(() => {
    if (target !== undefined) report('')
    window.scrollTo(0, 0)
  }, [target])
  useEffect(() => {
    setPreview(undefined)
    if (target === undefined || live || !conn.online) return
    if (!validRoom(target)) {
      report('Check the invite link or code.')
      nav.go('lobby')
      return
    }
    // Only seated players receive live updates to private rooms.
    let current = true
    rpc<RoomInfo>('inspect', { room: target }).then(r => {
      if (current) setPreview(r)
    }).catch(e => {
      if (!current) return
      report(e.message === 'Table unavailable' ? 'Room unavailable. It may have closed or started already.' : e.message)
      nav.go('lobby')
    })
    return () => { current = false }
  }, [target, !!live, conn.online, retry])
  // Seeing an already-started room (e.g. via invite) is a resume. Only the
  // seats that were here for the deal should see the opening sequence.
  const waitingForDeal = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (room?.side && !room.match) waitingForDeal.current = room.id
    if (room?.side && room.match) {
      if (waitingForDeal.current === room.id) nav.enterMatch(room.match)
      else nav.watch(room.match)
    } else if (room?.match && room.spectators) nav.spectate(room.match)
  }, [room?.id, room?.match, room?.side])
  if (target === undefined) return <Directory {...props} error={error} report={report} />
  if (!room || room.match) return (
    <main className="mp sheet">
      <h2 role="status">{conn.online ? 'Opening table…' : 'Reconnecting…'}</h2>
      <button onClick={() => nav.go('lobby')}>All rooms</button>
    </main>
  )
  return <WaitingRoom key={room.id} {...props} room={room} refresh={() => refresh(n => n + 1)} />
}
