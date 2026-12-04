import { useEffect, useState } from 'react'
import { decks, fixedList, validate } from '../../catalog.ts'
import { defaultCardBack, rival, type RoomInfo, type SeatInfo } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { BackGallery, type BackChoice } from '../cards/CardBackSettings.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { rpc, type Connection } from '../client.ts'
import type { Library } from '../deckPicker.tsx'
import { FormatLabel, points } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import type { Navigation } from '../navigation.ts'
import { playerName, sideName } from '../playerName.ts'
import { Modal } from '../shared.tsx'
import { LobbySound } from '../audio/LobbySound.tsx'
import { LobbyChat } from './chat.tsx'
import { RoomIdentity } from './identity.tsx'
import { RoomSpectators } from './spectators.tsx'
import { RoomDeck } from './decks.tsx'
import { RoomSettings, fullInfoWarning } from './RoomSettings.tsx'
import { formatNote, usePlayer } from './setup.tsx'

function Invite({ id }: { id: string }) {
  const [copied, setCopied] = useState(false)
  const [manual, show] = useState(false)
  const url = location.origin + '/#invite=' + id
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), 2400)
    return () => clearTimeout(timer)
  }, [copied])
  async function copy() {
    try {
      await navigator.clipboard.writeText(url)
      setCopied(true)
    } catch {
      show(true)
    }
  }
  return <>
    <button onClick={copy} aria-live="polite">
      <Glyph name={copied ? 'check' : 'copy'} />{copied ? 'Link copied' : 'Copy invite'}
    </button>
    <button className="bare" onClick={() => show(true)}>Show code</button>
    {manual && <Modal label="Invite a player" close={() => show(false)}>
      <h2>Invite a player</h2>
      <p>Copy the link, or send the code to someone on this server.</p>
      <label>Invite link<input readOnly value={url} onFocus={e => e.target.select()} /></label>
      <label>Room code<input readOnly value={id} onFocus={e => e.target.select()} /></label>
    </Modal>}
  </>
}

function Seat({ side, seat, identity, mine }: { side: Side; seat?: SeatInfo; identity?: string; mine?: BackChoice }) {
  const [choosing, choose] = useState(false)
  const back = seat?.ready ? seat.cardBack ?? defaultCardBack : mine?.current
  return <div className={'mpSeat ' + side} data-ready={seat?.ready || undefined} data-open={!seat || undefined}>
    {!back ? <Icon name={side} /> : mine && !seat?.ready ? (
      <button className="bare seatBack" aria-haspopup="dialog" aria-label={'Change card back · ' + back}
        title="Change your card back" onClick={() => choose(true)}>
        <Sleeve side={side} back={back} />
        <Glyph name="edit" />
      </button>
    ) : (
      <div className="seatBack" role="img" aria-label={back + ' card back'} title={back + ' card back'}>
        <Sleeve side={side} back={back} />
      </div>
    )}
    {choosing && mine && !seat?.ready && <Modal label="Your card back" close={() => choose(false)}>
      <h2>Your card back</h2>
      <BackGallery {...mine} side={side} />
    </Modal>}
    <small>{sideName(side)}{mine && ' · You'}</small>
    <strong key={seat?.name} title={seat && playerName(seat)}>{seat ? playerName(seat) : 'Open seat'}</strong>
    {identity && <RoomIdentity key={identity} id={identity} />}
    {seat && <span key={String(seat.ready)} data-online={seat.online}>
      {seat.ready && <Glyph name="check" />}
      {seat.ready ? 'Ready' : seat.online ? 'Preparing' : 'Offline'}
      {seat.ready && !seat.online && ' · Offline'}
    </span>}
  </div>
}

type Props = { conn: Connection; nav: Navigation; room: RoomInfo; all: Library; backs: BackChoice; autoShareReplay: boolean; refresh: () => void }

export function WaitingRoom({ conn, nav, room: r, all, backs, autoShareReplay, refresh }: Props) {
  const { name, field } = usePlayer(conn.user)
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  const [closing, confirmClose] = useState(false)
  const [watching, watch] = useState(false)
  const disabled = !conn.online || busy
  const first = r.side || (r.seats.corp ? 'runner' : 'corp')
  const other = rival(first)
  const ready = !!r.seats[first]?.ready
  const opponent = r.seats[other]
  useEffect(() => {
    if (opponent) confirmClose(false)
  }, [opponent])
  const fixed = fixedList(r.format)
  const deck = r.deck ?? (r.side && fixed ? decks[r.format + '-' + r.side] : undefined)
  const issues = deck ? validate({ ...deck, format: r.format }) : []
  const valid = deck && !issues.length
  const back = () => nav.go('lobby')
  async function send(op: 'join' | 'switch' | 'deck' | 'ready' | 'leave', fields: object = {}) {
    if (disabled) return
    wait(true)
    report('')
    try {
      await rpc(op, { room: r.id, ...fields })
      if (op === 'leave') back()
    } catch (e) {
      report((e as Error).message)
      if (op === 'join') refresh()
    } finally {
      wait(false)
    }
  }

  const consent = r.publicFullInfo ? 'Ready · Public full info' : r.fullInfo ? 'Allow full info & ready'
    : r.spectators ? 'Allow viewers & ready' : 'Ready'
  const status = !conn.online ? 'Reconnecting…'
    : ready ? !opponent ? 'Waiting for a player to join.' : 'Waiting for ' + sideName(other) + ' to ready up.'
    : opponent?.ready ? opponent.online ? 'Your opponent is ready. Ready up to start.'
      : 'Your opponent is offline. Ready will start the match.'
    : 'Play starts when both players are ready.'

  return <main className="mp mpRoom sheet">
    <section className="mpLead">
      <header className="mpBanner">
        <div className="mpAccess">
          <small><Glyph name={r.private ? 'lock' : 'lobby'} /> {r.private ? 'Invite only' : 'Public room'}
            {!r.spectators && ' · No spectators'}</small>
          <LobbySound />
        </div>
        <h1>{r.title}</h1>
        <div className="mpMeta"><FormatLabel format={r.format} /> · {points(r.format)}</div>
      </header>
      <section className="mpPair mpSeats" aria-label="Players" aria-live="polite">
        <Seat side={first} seat={r.seats[first]} identity={r.identities?.[first]} mine={r.side ? backs : undefined} />
        <Seat side={other} seat={opponent} identity={r.identities?.[other]} />
      </section>
      <footer>
        <button className="bare" onClick={back}><Glyph name="back" />All rooms</button>
        {r.side && !opponent && <button className="bare" disabled={disabled}
          title="Change sides and choose a deck for the new side"
          onClick={() => send('switch')}><Glyph name="swap" />Switch to {sideName(other)}</button>}
        {r.side && <button className="bare mpLeave" disabled={disabled}
          onClick={() => opponent ? send('leave') : confirmClose(true)}>
          {opponent ? 'Leave seat' : 'Close room'}
        </button>}
        {!r.side && r.seats[first] && r.private && <button className="bare" disabled={disabled} onClick={refresh}>Refresh</button>}
      </footer>
    </section>
    {r.side && <LobbyChat key={r.chatId} conn={conn} room={r} />}
    <div className="mpContent">
      <aside className="mpViewing">
        <RoomSettings room={r} />
        {r.fullInfo && <span className="mpFullInfo">{fullInfoWarning(!!r.publicFullInfo)}</span>}
        {r.spectators && r.side && <div className="mpAudience">
          <span key={r.spectatorCount} role="status"><Glyph name="watch" /> {conn.online ? (r.spectatorCount ?? 0) + ' watching' : 'Reconnecting…'}</span>
          {conn.online && r.spectatorNames?.map(name => <bdi key={name}>@{name}</bdi>)}
        </div>}
        {r.spectators && !r.side && <button aria-haspopup="dialog" disabled={disabled} onClick={() => watch(true)}>
          <Glyph name="watch" />Watch room
        </button>}
      </aside>
      {error && <p role="alert">{error}</p>}
      {r.side ? <>
        {!opponent && <div className="mpInvite"><Invite id={r.id} /></div>}
        {issues.length > 0 && <p role="alert">Choose a new deck. {issues.join(' ')}</p>}
        {(valid || ready) && <div className={'mpReady ' + first}>
          <span role="status">{status}</span>
          <button className={ready ? '' : 'primary'} disabled={disabled}
            onClick={() => send('ready', { ready: !ready, cardBack: backs.current,
              spectators: r.spectators, publicSpectators: r.publicSpectators, fullInfo: r.fullInfo, publicFullInfo: r.publicFullInfo })}>
            {ready ? 'Cancel ready' : <><Glyph name="check" />{consent}</>}
          </button>
        </div>}
        <RoomDeck key={first} side={first} all={all} deck={valid ? deck : undefined} format={r.format}
          disabled={disabled} choose={deck => send('deck', { deck })} workshop={() => nav.room(r.id, 'deck')} />
      </> : r.seats[first] ? (
        <p role="status">Both seats are taken. {conn.user ? 'Check that you’re using the same account.' : 'If you already joined, return with the same account or browser profile.'}</p>
      ) : (
        <form className={'mpEnter ' + first} onSubmit={e => { e.preventDefault(); void send('join', { side: first, name }) }}>
          {field}
          <button className="primary" disabled={disabled}>Join as {sideName(first)} <Glyph name="arrow" /></button>
          <span>{formatNote(r.format)}</span>
        </form>
      )}
      {r.side && <div className="mpFootnote">
        {conn.user ? 'Your account holds your seat.' : 'Return in this browser profile to keep your seat.'}
        {autoShareReplay
          ? ' Your opponent can see your private cards in the replay after the game. Turn this off in Player profile.'
          : ' Automatic replay sharing is off in your Player profile.'}
      </div>}
    </div>
    {watching && <RoomSpectators room={r} conn={conn} nav={nav} close={() => watch(false)} />}
    {closing && !opponent && <Modal label="Close room" close={() => confirmClose(false)}>
      <h2>Close this room?</h2>
      <p>You’re the only player here. Leaving will close the room and invalidate its invite.</p>
      <div className="mpPair">
        <button onClick={() => confirmClose(false)}>Stay</button>
        <button disabled={disabled} onClick={() => { confirmClose(false); void send('leave') }}>Close room</button>
      </div>
    </Modal>}
  </main>
}
