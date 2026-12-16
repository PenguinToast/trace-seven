import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useLanguage } from './i18n/language.tsx'
import { replayExpired, rival, type Brief, type RoomInfo } from '../protocol.ts'
import { formats } from '../catalog.ts'
import type { Side } from '../types.ts'
import type { Connection } from './client.ts'
import type { Navigation } from './navigation.ts'
import type { Library } from './deckPicker.tsx'
import type { BackChoice } from './cards/CardBackSettings.tsx'
import { Glyph, Icon } from './icons.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { clampPage, Pagination } from './Pagination.tsx'
import { playerName, sideName } from './playerName.ts'
import { parseLobbyLink, validRoom } from './lobby/invite.ts'
import { activeListing, onlineSeats } from './lobby/activity.ts'
import { CreateRoom } from './lobby/setup.tsx'
import { WaitingRoom } from './lobby/room.tsx'
import { DecklistBadge, RoomListing } from './lobby/RoomSettings.tsx'
import { RoomCover, RoomIdentity } from './lobby/identity.tsx'
import { RoomSpectators } from './lobby/spectators.tsx'
import { LobbySound } from './audio/LobbySound.tsx'
import { LobbyChat } from './lobby/chat.tsx'
import { roomUnread } from './chatRead.ts'
import './lobby/style.css'

type Props = { conn: Connection; all: Library; nav: Navigation; backs: BackChoice; target?: string; autoShareReplay: boolean }

const ActivityClock = createContext<{ now: number; relative: Intl.RelativeTimeFormat } | undefined>(undefined)

// One minute timer for the visible directory. Hide stale presence while reconnecting.
function DirectoryClock({ online, children }: { online: boolean; children: ReactNode }) {
  const { locale } = useLanguage()
  const relative = useMemo(() => new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'narrow' }), [locale])
  const [now, tick] = useState(Date.now)
  useEffect(() => {
    if (!online) return
    tick(Date.now())
    const timer = setInterval(() => tick(Date.now()), 60_000)
    return () => clearInterval(timer)
  }, [online])
  return <ActivityClock.Provider value={online ? { now, relative } : undefined}>{children}</ActivityClock.Provider>
}

function RoomActivity({ room }: { room: RoomInfo }) {
  const { t } = useLanguage()
  const clock = useContext(ActivityClock)
  if (!clock) return null
  const count = onlineSeats(room)
  const at = room.lastActiveAt
  const { now, relative } = clock
  const minutes = at === undefined ? 0 : Math.floor((now - at) / 60_000)
  const time = minutes < 1 ? relative.format(0, 'second')
    : minutes < 60 ? relative.format(-minutes, 'minute')
    : minutes < 1440 ? relative.format(-Math.floor(minutes / 60), 'hour')
    : relative.format(-Math.floor(minutes / 1440), 'day')
  return <>
    {count !== undefined && <span className="mpOnline" data-count={count}>
      {count ? t('{count} online', { count }) : t('Offline')}
    </span>}
    {at !== undefined && <time dateTime={new Date(at).toISOString()} aria-label={t('Active {time}', { time })}>
      <Glyph name="clock" />{time}
    </time>}
  </>
}

function RoomRow({ table, side, detail, action, open }: {
  table: RoomInfo | Pick<RoomInfo, 'title' | 'identities'>
  side: Side | 'watch' | 'lock' | 'lobby'; detail: ReactNode; action: string; open?: () => void
}) {
  const { t } = useLanguage()
  const { title, identities } = table
  const room = 'seats' in table ? table : undefined
  const count = room?.spectatorCount ?? 0
  const content = <>
    <RoomCover identities={identities} icon={side} />
    <span className="mpSummary">
      <strong dir="auto">{title}</strong>
      <span className="mpDetail">{detail}</span>
      {identities && <span className="mpMatchup">
        {identities.corp && <RoomIdentity listing id={identities.corp} />}
        {identities.runner && <RoomIdentity listing id={identities.runner} />}
      </span>}
      {(room?.openDecklists || room?.publicFullInfo) && <span className="mpPolicies">
        {room.openDecklists && <DecklistBadge open />}
        {room.publicFullInfo && <span className="mpFullBadge">{t('Full info')}</span>}
      </span>}
    </span>
    <span className="mpBar">
      <span className="mpSignals">
        {room && <RoomActivity room={room} />}
        {count > 0 && room?.viewing && room.viewing !== 'off' &&
          <span className="mpCount" key={count} role="img" aria-label={t('{count} watching', { count })}>
            <Glyph name="watch" />{count}
          </span>}
      </span>
      <b>{side === 'lock' && <Glyph name="lock" />}{action}{open && <Glyph name="arrow" />}</b>
    </span>
  </>
  const row = open ? <button className={'mpRow ' + side} onClick={open}>{content}</button>
    : <div className="mpRow mpLocked">{content}</div>
  return room ? <RoomListing room={room}>{row}</RoomListing> : row
}

function isLive(r: RoomInfo) {
  return r.status === 'playing' || !!r.match
}

function hasSeat(r: RoomInfo) {
  return !isLive(r) && !r.private && (!r.seats.corp || !r.seats.runner)
}

const canWatch = (r: RoomInfo) => !!r.match && !!r.spectators
const newest = (a: Brief, b: Brief) => b.at - a.at || a.id.localeCompare(b.id)
const pageSize = 20

function RoomPages<T>({ items, label, children }: {
  items: T[]; label: string; children: (visible: T[]) => ReactNode
}) {
  const list = useRef<HTMLDivElement>(null)
  const [requested, request] = useState(0)
  const page = clampPage(requested, items.length, pageSize)
  // Retiring a page also retires the selection. A new listing mustn't
  // bounce the reader back to a page that had disappeared.
  useEffect(() => {
    if (requested !== page) request(page)
  }, [requested, page])
  function select(next: number) {
    request(next)
    // Only explicit navigation moves focus. Live updates can arrive
    // while the player is typing in the lobby chat or invite field.
    requestAnimationFrame(() => {
      const summary = list.current?.querySelector<HTMLButtonElement>('.pageSummary')
      summary?.focus({ preventScroll: true })
      summary?.scrollIntoView({ block: 'start' })
    })
  }
  const controls = <Pagination label={label} total={items.length} page={page} size={pageSize} select={select} />
  return <div className="mpPages" ref={list}>
    {controls}
    {children(items.slice(page * pageSize, (page + 1) * pageSize))}
    {controls}
  </div>
}

function MyTable({ table, rooms, nav }: { table: Brief | RoomInfo; rooms: RoomInfo[]; nav: Navigation }) {
  const { t } = useLanguage()
  if ('seats' in table) {
    const side = table.side!
    const opponent = table.seats[rival(side)]
    const status = !opponent ? 'Open seat' : opponent.ready ? 'Opponent ready' : 'Preparing'
    const unread = roomUnread(table)
    return <RoomRow side={side} table={table}
      detail={t(sideName(side)) + ' · ' + t(formats[table.format]) + ' · ' + t(status)}
      action={unread ? t('{count} new', { count: unread }) : t('Return')} open={() => nav.room(table.id)} />
  }
  if (table.winner) {
    const side = table.swapSides ? rival(table.side) : table.side
    return <RoomRow table={table} side={side}
      detail={t(table.rematch ? 'Rematch requested' : 'Rematch offered') + ' · ' + t('Play {side}', { side: t(sideName(side)) })}
      action={t('Review')} open={() => nav.watch(table.id)} />
  }
  return <RoomRow table={rooms.find(r => r.match === table.id) ?? table} side={table.side}
    detail={t(sideName(table.side)) + (table.opponent ? ' ' + t('vs') + ' ' + playerName(table.opponent) : ' · ' + t('In play'))}
    action={t('Resume')} open={() => nav.watch(table.id)} />
}

function Listing({ room: r, nav, watch }: { room: RoomInfo; nav: Navigation; watch: (r: RoomInfo) => void }) {
  const { t } = useLanguage()
  const format = t(formats[r.format])
  const { corp, runner } = r.seats
  const match = r.match
  if (r.spectators && (match || !hasSeat(r))) {
    const detail = r.private
      ? <><Glyph name="lock" /> {t('Private seats')} · {format}</>
      : <>{format} · {playerName(corp!)} {t('vs')} {playerName(runner!)}</>
    return <RoomRow table={r} side="watch" action={t(match ? r.publicFullInfo ? 'Watch full' : 'Watch' : 'Watch room')}
      detail={<>{detail}{!match && r.private && (' · ' + t(r.status === 'open' ? 'Open seat' : 'Preparing'))}</>}
      open={match ? () => nav.spectate({ match, perspective: r.publicFullInfo ? 'omni' : 'public' }) : () => watch(r)} />
  }
  if (r.private) {
    const status = isLive(r) ? 'In play' : r.status === 'preparing' ? 'Preparing' : 'Open seat'
    return <RoomRow table={r} side="lock" detail={format + ' · ' + t(status)} action={t('Private')} />
  }
  if (!corp || !runner) {
    const side = corp ? 'runner' : 'corp'
    const opponent = (corp ?? runner)!
    return <RoomRow side={side} table={r} action={t('Join as {side}', { side: t(sideName(side)) })}
      detail={format + ' · ' + playerName(opponent)}
      open={() => nav.room(r.id)} />
  }
  const detail = format + ' · ' + playerName(corp) + ' ' + t('vs') + ' ' + playerName(runner)
  return <RoomRow table={r} side="lobby" detail={detail}
    action={t(!isLive(r) ? 'Preparing' : r.viewing === 'invite' ? 'Watch by link' : 'Viewing off')} />
}

function Directory({ conn, nav, error, report, showInactive, includeInactive }: Props & {
  error: string; report: (text: string) => void
  showInactive: boolean; includeInactive: (show: boolean) => void
}) {
  const { t, locale } = useLanguage()
  const now = useContext(ActivityClock)?.now ?? Date.now()
  const byTitle = useMemo(() => new Intl.Collator(locale, { numeric: true }), [locale])
  const roomOrder = (a: RoomInfo, b: RoomInfo) => byTitle.compare(a.title, b.title) || a.id.localeCompare(b.id)
  const recent = (a: RoomInfo, b: RoomInfo) => (b.lastActiveAt ?? 0) - (a.lastActiveAt ?? 0) || roomOrder(a, b)
  const [code, setCode] = useState('')
  const [creating, create] = useState(false)
  const [watching, watch] = useState<RoomInfo>()
  const [filter, select] = useState<'all' | 'join' | 'watch'>('all')
  useEffect(conn.followLobby, [conn.lobbySession])
  const { rooms } = conn.lobby
  const waiting = rooms.filter(r => r.side && !r.match)
  const playing = nav.games.filter(b => b.room && !b.winner)
  const offers = nav.games.filter(b => b.room && b.winner && !replayExpired(b) && !b.rematched && (b.rematch || b.opponent?.rematch))
  const mine = [...playing.sort(newest), ...waiting.sort(recent), ...offers.sort(newest)]
  const directory = rooms.filter(r => !r.side)
  const inactive = new Set(directory.filter(r => !activeListing(r, now)))
  const others = showInactive ? directory : directory.filter(r => !inactive.has(r))
  const activeFirst = (a: RoomInfo, b: RoomInfo) => Number(inactive.has(a)) - Number(inactive.has(b))
  const live = others.filter(isLive).sort((a, b) => activeFirst(a, b) || Number(!!b.match) - Number(!!a.match) || roomOrder(a, b))
  const forming = others.filter(r => !isLive(r)).sort((a, b) =>
    activeFirst(a, b) || Number(hasSeat(b)) - Number(hasSeat(a)) ||
    Number(!!onlineSeats(b)) - Number(!!onlineSeats(a)) || recent(a, b))
  const joinable = forming.filter(hasSeat)
  const watchable = live.filter(canWatch)
  const hits = filter === 'all' ? [...forming, ...live] : filter === 'join' ? joinable : watchable
  const inactiveCount = filter === 'all' ? inactive.size : [...inactive].filter(filter === 'join' ? hasSeat : canWatch).length
  return (
    <main className="mp sheet">
      <div className="mpLead">
        <header className="mpBanner mpHead">
          <h1>{t('Multiplayer')}</h1>
          <button className="primary" disabled={!conn.online}
            onClick={e => { e.currentTarget.focus({ preventScroll: true }); create(true) }}>
            <Glyph name="plus" />{t('Create room')}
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
          <input aria-label={t('Invite code or link')} placeholder={t('Room code or link')}
            autoComplete="off" autoCapitalize="off" spellCheck={false} value={code}
            onChange={e => { setCode(e.target.value); report('') }} />
          <button disabled={!code.trim() || !conn.online}>{t('Open')}</button>
        </form>
      </div>
      <LobbyChat key={conn.lobbySession} conn={conn} />
      <div className="mpContent">
        {error && <p role="alert">{t(error)}</p>}
        {!conn.online && <p role="status">{t('Connecting to the lobby…')}</p>}
        {!!mine.length && <section>
          <h2>{t('Your tables')}</h2>
          <RoomPages items={mine} label={t('Your table pages')}>
            {rows => <div>{rows.map(table => <MyTable key={table.id} table={table} rooms={rooms} nav={nav} />)}</div>}
          </RoomPages>
        </section>}
        {(!!directory.length || filter !== 'all' || showInactive) && <div className="mpBrowse">
          <ChoiceGroup className="mpFilters" role="group" aria-label={t('Browse rooms')} value={filter}>
            <button aria-pressed={filter === 'all'} onClick={() => select('all')}>{t('All')} <b>{others.length}</b></button>
            <button aria-pressed={filter === 'join'} onClick={() => select('join')}>{t('Open seats')} <b>{joinable.length}</b></button>
            <button aria-pressed={filter === 'watch'} onClick={() => select('watch')}>{t('Watch live')} <b>{watchable.length}</b></button>
          </ChoiceGroup>
          {(!!inactive.size || showInactive) && <label className="mpInactive">
            <input type="checkbox" checked={showInactive} onChange={e => includeInactive(e.target.checked)} />
            {t('Show inactive')} <b>{inactiveCount}</b>
          </label>}
        </div>}
        {!!hits.length && <RoomPages key={filter + showInactive} items={hits} label={t('Room pages')}>
          {rows => {
            const groups = filter === 'all' ? [rows.filter(r => !isLive(r)), rows.filter(isLive)] : [rows]
            return groups.map((list, i) => !!list.length && <section className="mpListings" key={i}>
              {filter === 'all' && <h2>{t(i ? 'In progress' : 'Waiting rooms')}</h2>}
              {list.map(r => <Listing key={r.id} room={r} nav={nav} watch={watch} />)}
            </section>)
          }}
        </RoomPages>}
        {conn.online && conn.lobbyReady && !hits.length && <div className="mpEmpty">
          <Icon name={filter === 'watch' ? 'watch' : 'lobby'} />
          {inactiveCount ? <span>{t(filter === 'all' ? 'No active rooms or games' : filter === 'join' ? 'No active open seats' : 'No active games to watch')}</span>
            : filter === 'all' ? <span><strong>{t('No other rooms yet')}</strong>{t('Create a room or open an invite to play.')}</span>
            : <span>{t(filter === 'join' ? 'No open seats right now.' : 'No live games to watch right now.')}</span>}
        </div>}
      </div>
      {creating && <CreateRoom user={conn.user} online={conn.online}
        enter={nav.room} close={() => create(false)} />}
      {watching && <RoomSpectators room={watching} conn={conn} nav={nav} close={() => watch(undefined)} />}
    </main>
  )
}

export function Lobby(props: Props) {
  const { t } = useLanguage()
  const { target, conn, nav } = props
  const [error, report] = useState('')
  const [showInactive, includeInactive] = useState(false)
  const [preview, setPreview] = useState<RoomInfo>()
  const [retry, refresh] = useState(0)
  // Seats and public games already receive a complete live view. A visitor
  // opens a waiting room once to follow its seats beyond the directory.
  const live = target === undefined ? undefined : conn.lobby.rooms.find(r => r.side
    ? r.id === target || r.watchInvite === target
    : r.id === target && !r.private && isLive(r))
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
    return conn.inspectRoom(target, r => {
      setPreview(r)
      // The room closed or started. Recheck the invitation for viewing access.
      if (!r) refresh(n => n + 1)
    }, e => {
      report(e.message)
      nav.go('lobby', true)
    })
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
  if (target === undefined || (room?.watchOnly && !room.match)) return <DirectoryClock online={conn.online}>
    <Directory {...props} error={error} report={report} showInactive={showInactive} includeInactive={includeInactive} />
    {room?.watchOnly && <RoomSpectators room={room} conn={conn} nav={nav} close={() => nav.go('lobby')} />}
  </DirectoryClock>
  if (!room || room.match || room.status === 'playing') return (
    <main className="mp sheet">
      <h2 role="status">{t(room && !room.match ? room.viewing === 'invite'
        ? 'You need a spectator link to watch this game.' : 'This game is in progress with viewing off.'
        : conn.online ? 'Opening table…' : 'Reconnecting…')}</h2>
      <button onClick={() => nav.go('lobby')}>{t('All rooms')}</button>
    </main>
  )
  return <WaitingRoom key={room.id} {...props} room={room} refresh={() => refresh(n => n + 1)} />
}
