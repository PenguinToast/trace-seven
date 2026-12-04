import { useEffect, useRef, useState, type ReactNode } from 'react'
import { replayExpired, rival, type RoomInfo } from '../protocol.ts'
import { formats } from '../catalog.ts'
import type { Side } from '../types.ts'
import { rpc, type Connection } from './client.ts'
import type { Navigation } from './navigation.ts'
import type { Library } from './deckPicker.tsx'
import type { BackChoice } from './cards/CardBackSettings.tsx'
import { Glyph, Icon } from './icons.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { playerName, sideName } from './playerName.ts'
import { parseLobbyLink, validRoom } from './lobby/invite.ts'
import { CreateRoom } from './lobby/setup.tsx'
import { WaitingRoom } from './lobby/room.tsx'
import { RoomListing } from './lobby/RoomSettings.tsx'
import { RoomIdentity } from './lobby/identity.tsx'
import { RoomSpectators } from './lobby/spectators.tsx'
import { LobbySound } from './audio/LobbySound.tsx'
import { useLobbyAlerts } from './audio/lobby.ts'
import { LobbyChat } from './lobby/chat.tsx'
import { roomUnread } from './chatRead.ts'
import './lobby/style.css'

type Props = { conn: Connection; all: Library; nav: Navigation; backs: BackChoice; target?: string; autoShareReplay: boolean }

function RoomRow({ table, side, detail, action, open }: {
  table: RoomInfo | Pick<RoomInfo, 'title' | 'identities'>
  side: Side | 'watch' | 'lock' | 'lobby'; detail: ReactNode; action: string; open?: () => void
}) {
  const { title, identities } = table
  const room = 'seats' in table ? table : undefined
  const count = room?.spectatorCount ?? 0
  const content = <>
    <Icon name={side} />
    <strong dir="auto">{title}</strong>
    <span className="mpDetail">
      <span>{detail}</span>
      {room?.publicFullInfo && <span className="mpFullBadge">Full info</span>}
      {room?.viewing && room.viewing !== 'off' && <span className="mpCount" data-count={count} key={count}>
        {count} watching
      </span>}
    </span>
    {identities && <span className="mpMatchup">
      {identities.corp && <RoomIdentity key={identities.corp} id={identities.corp} />}
      {identities.runner && <RoomIdentity key={identities.runner} id={identities.runner} />}
    </span>}
    <b>{action}{open && <Glyph name="chevron" />}</b>
  </>
  const row = open ? <button className={'mpRow ' + side} onClick={open}>{content}</button>
    : <div className="mpRow mpLocked">{content}</div>
  return room ? <RoomListing room={room}>{row}</RoomListing> : row
}

function isLive(r: RoomInfo) {
  return r.status === 'playing' || !!r.match
}

function hasSeat(r: RoomInfo) {
  return !r.private && (!r.seats.corp || !r.seats.runner)
}

function Listing({ room: r, nav, watch }: { room: RoomInfo; nav: Navigation; watch: (r: RoomInfo) => void }) {
  const format = formats[r.format]
  const { corp, runner } = r.seats
  const match = r.match
  if (r.spectators && (match || !hasSeat(r))) {
    const detail = r.private
      ? <><Glyph name="lock" /> Private seats · {format}</>
      : <>{format} · {playerName(corp!)} vs {playerName(runner!)}</>
    return <RoomRow table={r} side="watch" action={match ? r.publicFullInfo ? 'Watch full' : 'Watch' : 'Watch room'}
      detail={<>{detail}{!match && (r.status === 'open' ? ' · Waiting for a player' : ' · Preparing')}</>}
      open={match ? () => nav.spectate({ match, perspective: r.publicFullInfo ? 'omni' : 'public' }) : () => watch(r)} />
  }
  if (r.private) {
    const status = isLive(r) ? 'Invite only' : r.status === 'preparing' ? 'Preparing' : 'Waiting for a player'
    return <RoomRow table={r} side="lock" detail={format + ' · ' + status} action="Private" />
  }
  if (!corp || !runner) {
    const side = corp ? 'runner' : 'corp'
    const opponent = (corp ?? runner)!
    return <RoomRow side={side} table={r} action={'Join as ' + sideName(side)}
      detail={format + ' · ' + playerName(opponent) + (opponent.online ? '' : ' · Offline')}
      open={() => nav.room(r.id)} />
  }
  const detail = format + ' · ' + playerName(corp) + ' vs ' + playerName(runner)
  return <RoomRow table={r} side="lobby" detail={detail}
    action={isLive(r) ? 'Viewing off' : 'Preparing'} />
}

function Directory({ conn, nav, error, report }: Props & { error: string; report: (text: string) => void }) {
  const [code, setCode] = useState('')
  const [creating, create] = useState(false)
  const [watching, watch] = useState<RoomInfo>()
  const [filter, select] = useState<'all' | 'join' | 'watch'>('all')
  useEffect(conn.followLobby, [conn.lobbySession])
  const { rooms } = conn.lobby
  const waiting = rooms.filter(r => r.side && !r.match)
  const playing = nav.games.filter(b => b.room && !b.winner)
  const offers = nav.games.filter(b => b.room && b.winner && !replayExpired(b) && !b.rematched && (b.rematch || b.opponent?.rematch))
  const others = rooms.filter(r => !r.side)
  const live = others.filter(isLive).sort((a, b) => Number(!!b.match) - Number(!!a.match))
  const forming = others.filter(r => !isLive(r)).sort((a, b) => Number(hasSeat(b)) - Number(hasSeat(a)))
  const joinable = forming.filter(hasSeat)
  const watchable = live.filter(r => r.match && r.spectators)
  const groups = filter === 'all' ? [forming, live] : [filter === 'join' ? joinable : watchable]
  return (
    <main className="mp sheet">
      <div className="mpLead">
        <header className="mpBanner mpHead">
          <h1>Multiplayer</h1>
          <button className="primary" disabled={!conn.online} onClick={() => create(true)}>
            <Glyph name="plus" />Create room
          </button>
          <LobbySound />
        </header>
        <form className="mpJoin" onSubmit={e => {
          e.preventDefault()
          try {
            const target = parseLobbyLink(code, location.origin, conn.lobby.publicOrigins)
            if ('match' in target) nav.spectate(target)
            else nav.room(target.room)
          }
          catch (e) { report((e as Error).message) }
        }}>
          <input aria-label="Invite code or link" placeholder="Room code or link"
            autoComplete="off" autoCapitalize="off" spellCheck={false} value={code}
            onChange={e => { setCode(e.target.value); report('') }} />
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
            return <RoomRow key={b.id} table={rooms.find(r => r.match === b.id) ?? b} side={b.side}
              detail={sideName(b.side) + (b.opponent ? ' vs ' + playerName(b.opponent) : ' · In play')}
              action="Resume" open={() => nav.watch(b.id)} />
          })}
          {offers.map(b => {
            const side = b.swapSides ? rival(b.side) : b.side
            return <RoomRow key={b.id} table={b} side={side}
              detail={(b.rematch ? 'Rematch requested' : 'Rematch offered') + ' · Play ' + sideName(side)}
              action="Review" open={() => nav.watch(b.id)} />
          })}
          {waiting.map(r => {
            const side = r.side!
            const opponent = r.seats[rival(side)]
            const status = !opponent ? 'Open seat' : opponent.ready ? 'Opponent ready' : 'Preparing'
            const unread = roomUnread(r)
            return <RoomRow key={r.id} side={side} table={r}
              detail={sideName(side) + ' · ' + formats[r.format] + ' · ' + status}
              action={unread ? unread + ' new' : 'Return'} open={() => nav.room(r.id)} />
          })}
        </section>}
        {(!!others.length || filter !== 'all') && <ChoiceGroup className="mpFilters" role="group" aria-label="Browse rooms" value={filter}>
          <button aria-pressed={filter === 'all'} onClick={() => select('all')}>All <b>{others.length}</b></button>
          <button aria-pressed={filter === 'join'} onClick={() => select('join')}>Open seats <b>{joinable.length}</b></button>
          <button aria-pressed={filter === 'watch'} onClick={() => select('watch')}>Watch live <b>{watchable.length}</b></button>
        </ChoiceGroup>}
        {groups.map((list, i) => !!list.length && <section className="mpListings" key={filter + i}>
          {filter === 'all' && <h2>{i ? 'In progress' : 'Waiting rooms'}</h2>}
          {list.map(r => <Listing key={r.id} room={r} nav={nav} watch={watch} />)}
        </section>)}
        {conn.online && conn.lobbyReady && !groups.some(group => group.length) && <div className="mpEmpty">
          <Icon name={filter === 'watch' ? 'watch' : 'lobby'} />
          {filter === 'all' ? <span><strong>No other rooms yet</strong>Create a room or open an invite to play.</span>
            : <span>{filter === 'join' ? 'No open seats right now.' : 'No live games to watch right now.'}</span>}
        </div>}
      </div>
      {creating && <CreateRoom user={conn.user} online={conn.online}
        enter={nav.room} close={() => create(false)} />}
      {watching && <RoomSpectators room={watching} conn={conn} nav={nav} close={() => watch(undefined)} />}
    </main>
  )
}

export function Lobby(props: Props) {
  const { target, conn, nav } = props
  useLobbyAlerts(conn, target)
  const [error, report] = useState('')
  const [preview, setPreview] = useState<RoomInfo>()
  const [retry, refresh] = useState(0)
  const live = conn.lobby.rooms.find(r => r.id === target && (!r.private || r.side))
  const room = live ?? (preview?.id === target ? preview : undefined)
  useEffect(() => {
    if (target !== undefined) report('')
  }, [target])
  useEffect(() => {
    setPreview(undefined)
    if (target === undefined || live || !conn.online) return
    if (!validRoom(target)) {
      report('Check the invite link or code.')
      nav.go('lobby', true)
      return
    }
    // Only seated players receive live updates to private rooms.
    let current = true
    rpc<RoomInfo>('inspect', { room: target }).then(r => {
      if (current) setPreview(r)
    }).catch(e => {
      if (!current) return
      report(e.message)
      nav.go('lobby', true)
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
    } else if (room?.match && room.spectators)
      nav.spectate({ match: room.match, perspective: room.publicFullInfo ? 'omni' : 'public', watchKey: room.watchKey })
  }, [room?.id, room?.match, room?.side])
  if (target === undefined) return <Directory {...props} error={error} report={report} />
  if (!room || room.match || room.status === 'playing') return (
    <main className="mp sheet">
      <h2 role="status">{room && !room.match ? 'This game is in progress with viewing off.'
        : conn.online ? 'Opening table…' : 'Reconnecting…'}</h2>
      <button onClick={() => nav.go('lobby')}>All rooms</button>
    </main>
  )
  return <WaitingRoom key={room.id} {...props} room={room} refresh={() => refresh(n => n + 1)} />
}
