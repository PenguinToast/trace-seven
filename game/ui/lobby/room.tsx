import { ArtworkContext, useMatchArtwork, usePoolArtwork } from '../cards/artwork.ts'
import { display } from '../i18n/slots.ts'
import { pending } from '../disabled.ts'
import { useEffect, useState } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { decks, fixedList, deckIssues } from '../../catalog.ts'
import { defaultCardBack, rival, roomVisitInterval, type RoomInfo, type SeatInfo } from '../../protocol.ts'
import { hasSeat } from './activity.ts'
import type { Side } from '../../types.ts'
import { syncIssue, type PlayerProfile } from '../account/player.tsx'
import { AnimationSettings } from '../cards/AnimationPicker.tsx'
import { SettingsHelp } from '../SettingsHelp.tsx'
import { BackGallery, cardBackHelp, type BackChoice } from '../cards/CardBackSettings.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { errorMessage } from '../../engine/messageError.ts'
import type { Message } from '../../engine/messages.ts'
import { rpc, type Connection } from '../client.ts'
import { RoomPushTip } from './JoinPushSettings.tsx'
import type { Library } from '../deckPicker.tsx'
import { FormatLabel, points } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { seatAppearance, type Navigation } from '../navigation.ts'
import { playerName, sideName } from '../playerName.ts'
import { Portrait } from '../account/Personalize.tsx'
import { ProfileName } from '../account/ProfileName.tsx'
import { Modal } from '../shared.tsx'
import { statText } from '../table/keywordText.tsx'
import { LobbySound } from '../audio/LobbySound.tsx'
import { LobbyChat } from './chat.tsx'
import { RoomIdentity } from './identity.tsx'
import { RoomSpectators } from './spectators.tsx'
import { RoomDeck } from './decks.tsx'
import { DecklistBadge, DecklistNote, PointerIcon, RoomSettings, fullInfoWarning, pointerNotice } from './RoomSettings.tsx'
import { formatNote, usePlayer } from './setup.tsx'

function Invite({ id, watch }: { id: string; watch?: boolean }) {
  const { t } = useLanguage()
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
  const title = t(watch ? 'Watch by link' : 'Invite a player')
  return <>
    <button onClick={e => { e.currentTarget.focus({ preventScroll: true }); void copy() }} aria-live="polite">
      <Glyph name={copied ? 'check' : watch ? 'watch' : 'copy'} />{t(copied ? 'Link copied' : watch ? 'Copy spectator link' : 'Copy invite')}
    </button>
    {!watch && <button className="bare" onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>{t('Show code')}</button>}
    {manual && <Modal menu label={title} close={() => show(false)}>
      <h2>{title}</h2>
      <label>{t(watch ? 'Public cards only' : 'Invite link')}<input readOnly value={url} onFocus={e => e.target.select()} /></label>
      {!watch && <label>{t('Room code')}<input readOnly value={id} onFocus={e => e.target.select()} /></label>}
    </Modal>}
  </>
}

function Seat({ side, seat, identity, mine }: { side: Side; seat?: SeatInfo; identity?: string; mine?: BackChoice }) {
  const { t } = useLanguage()
  const [choosing, choose] = useState(false)
  const back = seat?.ready ? seat.cardBack ?? defaultCardBack : mine?.current
  const disconnected = seat?.mobile ? 'Mobile' : 'Offline'
  const presence = seat?.online ? t('Preparing') : t(disconnected)
  return <div className={'mpSeat ' + side} data-ready={seat?.ready || undefined} data-open={!seat || undefined}>
    {!back && <Icon name={side} />}
    <div className="seatPlayer">
      <div className="seatName">
        <small>{t(sideName(side)) + (mine ? ' · ' + t('You') : '')}</small>
        <strong key={seat?.name} title={seat && playerName(seat, t)}>
          {seat ? <ProfileName name={playerName(seat, t)} profileKey={seat.profileKey}>
            {seat.portrait && <span className="pcPortrait" aria-hidden="true"><Portrait name={seat.portrait} /></span>}
          </ProfileName> : t('Open seat')}
        </strong>
        {seat && <span key={String(seat.ready)} data-online={seat.online}>
          {seat.ready && <Glyph name="check" />}
          <span>{seat.ready ? t('Ready') + (seat.online ? '' : ' · ' + presence) : presence}</span>
        </span>}
      </div>
      {!back ? null : mine && !seat?.ready ? (
        <button className="bare seatBack" aria-haspopup="dialog" aria-label={t('Change card back') + ' · ' + t(back)}
          title={t('Change your card back')} onClick={() => choose(true)}>
          <Sleeve side={side} back={back} />
          <Glyph name="edit" />
        </button>
      ) : (
        <div className="seatBack" role="img" aria-label={t('{name} card back', { name: t(back) })} title={t('{name} card back', { name: t(back) })}>
          <Sleeve side={side} back={back} />
        </div>
      )}
    </div>
    {identity && <RoomIdentity key={identity} id={identity} />}
    {choosing && mine && !seat?.ready && <Modal menu label={t('Your card back')} close={() => choose(false)}>
      <h2 className="appearanceHeading" aria-label={t('Your card back')}>{t('Your card back')}
        <SettingsHelp id="room-back" label={t('Your card back')} help={t(cardBackHelp)} />
      </h2>
      <BackGallery {...mine} side={side} />
    </Modal>}
  </div>
}

type Props = { profile: PlayerProfile; conn: Connection; nav: Navigation; room: RoomInfo; all: Library; autoShareReplay: boolean; refresh: () => void }

export function WaitingRoom({ conn, nav, room: r, all, profile, autoShareReplay, refresh }: Props) {
  const { t, diagnostic } = useLanguage()
  const issue = syncIssue(profile, conn.online)
  const backs = { current: profile.cardBack, select: profile.setCardBack, status: issue && t(issue) }
  const { name, field } = usePlayer(conn.user)
  const [busy, wait] = useState(false)
  const [error, report] = useState<string | Message>('')
  const [closing, confirmClose] = useState(false)
  const [watching, watch] = useState(false)
  const disabled = pending(!conn.online || busy)
  const first = r.side || (r.seats.corp ? 'runner' : 'corp')
  const other = rival(first)
  const ready = !!r.seats[first]?.ready
  const personalArt = usePoolArtwork(r.format, r.format)
  const publicArt = useMatchArtwork(r.format, r.format, r.identityPrintings)
  const readyArt = useMatchArtwork(r.format, r.format, r.readyPrintings)
  const art = !r.side ? publicArt : ready ? readyArt : personalArt
  const opponent = r.seats[other]
  const openSeat = hasSeat(r)
  useEffect(() => {
    // Public vacancies use site activity, even if this screen stays open.
    if (openSeat || !conn.online || !r.side) return
    let timer: number | undefined
    function visit() {
      window.clearTimeout(timer)
      if (document.hidden) return
      // A concurrent deal, closure or disconnect ends this visit.
      void rpc('roomActive', { room: r.id }).catch(() => {})
      timer = window.setTimeout(visit, roomVisitInterval)
    }
    visit()
    document.addEventListener('visibilitychange', visit)
    return () => {
      window.clearTimeout(timer)
      document.removeEventListener('visibilitychange', visit)
    }
  }, [conn.online, conn.lobbySession, r.id, r.side, openSeat])
  useEffect(() => {
    if (opponent) confirmClose(false)
  }, [opponent])
  const fixed = fixedList(r.format)
  const deck = r.deck ?? (r.side && fixed ? decks[r.format + '-' + r.side] : undefined)
  const issues = deck ? deckIssues({ ...deck, format: r.format }) : []
  const valid = deck && !issues.length
  const back = () => nav.go('lobby')
  async function send(op: 'join' | 'switch' | 'deck' | 'ready' | 'leave', fields: object = {}) {
    if (disabled) return false
    wait(true)
    report('')
    try {
      await rpc(op, { room: r.id, ...fields })
      if (op === 'leave') back()
      return true
    } catch (e) {
      report(errorMessage(e))
      if (op === 'join') refresh()
      return false
    } finally {
      wait(false)
    }
  }

  const pointers = r.livePointers && <span className="mpPointerNote">
    <PointerIcon />{pointerNotice(!!r.spectators || r.viewing === 'invite', t)}
  </span>
  const consent = r.publicFullInfo ? 'Ready · Public full info' : r.fullInfo ? 'Allow full info & ready'
    : r.spectators ? 'Allow viewers & ready' : opponent?.ready ? 'Ready & start match' : 'Ready'
  const status = !conn.online ? t('Reconnecting…')
    : ready ? !opponent ? t('Waiting for a player to join.') : t('Waiting for {side} to ready up.', { side: t(sideName(other)) })
    : opponent?.ready ? opponent.online || opponent.mobile
      ? t(consent === 'Ready & start match' ? 'Your opponent is ready.' : 'Your opponent is ready. Ready up to start.')
      : t('Your opponent is offline. Ready will start the match.')
    : ''

  return <ArtworkContext.Provider value={art}><main ref={art.bindPreview} data-art-deck={r.format} className="mp mpRoom sheet">
    <section className="mpLead">
      <header className="mpBanner">
        <div className="mpAccess">
          <small><Glyph name={r.private ? 'lock' : 'lobby'} /> {t(r.private ? 'Invite only' : 'Public seats')}
          </small>
          <LobbySound />
        </div>
        <h1>{r.title}</h1>
        <div className="mpMeta">
          <FormatLabel format={r.format} /> · {statText(t(points(r.format)), 'Agenda points')}
          <DecklistBadge open={!!r.openDecklists} />
        </div>
      </header>
      <section className="mpPair mpSeats" aria-label={t('Players')} aria-live="polite">
        <Seat side={first} seat={r.seats[first]} identity={r.identities?.[first]} mine={r.side ? backs : undefined} />
        <ArtworkContext.Provider value={publicArt}>
          <Seat side={other} seat={opponent} identity={r.identities?.[other]} />
        </ArtworkContext.Provider>
      </section>
      <footer>
        <button className="bare" onClick={back}><Glyph name="back" />{t('All rooms')}</button>
        {r.side && !opponent && <button className="bare" disabled={disabled}
          title={t('Change sides and choose a deck for the new side')}
          onClick={() => send('switch')}><Glyph name="swap" />{t('Switch to {side}', { side: t(sideName(other)) })}</button>}
        {r.side && !ready && <AnimationSettings profile={profile} side={first} status={backs.status} />}
        {r.side && <button className="bare mpLeave" disabled={disabled}
          onClick={() => opponent ? send('leave') : confirmClose(true)}>
          {t(opponent ? 'Leave seat' : 'Close room')}
        </button>}
        {!r.side && r.seats[first] && r.private && <button className="bare" disabled={disabled} onClick={refresh}>{t('Refresh')}</button>}
      </footer>
    </section>
    {r.side && <LobbyChat key={r.chatId} conn={conn} room={r} />}
    <div className="mpContent">
      {r.side && conn.accountId && <RoomPushTip accountId={conn.accountId} online={conn.online} room={r.id} />}
      <aside className="mpViewing">
        <RoomSettings room={r} />
        <span className="mpExpiry">{t(openSeat
          ? 'If the host is online or has mobile alerts on, this seat stays listed for 12 hours after their last activity anywhere in Trace Seven. The room closes after 24 hours of inactivity.'
          : 'Idle rooms are hidden by default after 15 minutes and close after 24 hours. A seated player viewing the room keeps it active.')}</span>
        {r.fullInfo && <span className="mpFullInfo">{fullInfoWarning(!!r.publicFullInfo, t)}</span>}
        {r.spectators && r.side && <div className="mpAudience">
          <span key={r.spectatorCount} role="status"><Glyph name="watch" /> {conn.online ? t('{count} watching', { count: r.spectatorCount ?? 0 }) : t('Reconnecting…')}</span>
          {conn.online && r.spectatorNames?.map(name => <bdi key={name}>@{name}</bdi>)}
        </div>}
        {r.spectators && !r.side && <button aria-haspopup="dialog" disabled={disabled} onClick={() => watch(true)}>
          <Glyph name="watch" />{t('Watch room')}
        </button>}
      </aside>
      {error && <p role="alert">{diagnostic(error)}</p>}
      {r.side ? <>
        {(!opponent || r.watchInvite) && <div className="mpInvite">
          {!opponent && <Invite id={r.id} />}
          {r.watchInvite && <Invite key={r.watchInvite} id={r.watchInvite} watch />}
        </div>}
        {(valid || ready) && <div className={'mpReady ' + first}>
          <div>
            <div role="status">{status}</div>
            {r.openDecklists && <DecklistNote open />}
            {pointers}
            <details className="mpReplay">
              <summary>{t(autoShareReplay ? 'Automatic replay sharing on' : 'Automatic replay sharing off')}</summary>
              {t(autoShareReplay
                ? 'When a multiplayer game ends, your opponent can see and download your private cards and decisions. If you both share, you can also see deck order. Sharing closes rewind and can’t be undone.'
                : 'You can share your view after the match.')}{' '}
              {t('Change the default in {path}.', { path: display(t('Player profile') + ' → ' + t('Account')) })}
            </details>
          </div>
          <button className={ready ? '' : 'primary'} disabled={disabled}
            onClick={() => send('ready', { ready: !ready, ...(!ready && seatAppearance(profile)),
              openDecklists: r.openDecklists, livePointers: r.livePointers,
              spectators: r.spectators, publicSpectators: r.publicSpectators, fullInfo: r.fullInfo, publicFullInfo: r.publicFullInfo })}>
            {!ready && <Glyph name="check" />}
            <span>{ready ? t('Cancel ready') : t(consent)}</span>
          </button>
        </div>}
        <RoomDeck key={first} side={first} all={all} deck={deck} issues={issues} format={r.format}
          disabled={disabled} choose={deck => send('deck', { deck })} workshop={() => nav.room(r.id, 'deck')} />
      </> : r.seats[first] ? (
        <p role="status">{t('Both seats are taken.')}</p>
      ) : (
        <form className={'mpEnter ' + first} onSubmit={e => { e.preventDefault(); void send('join', { side: first, name }) }}>
          {field}
          <button className="primary" disabled={disabled}>{t('Join as {side}', { side: t(sideName(first)) })} <Glyph name="arrow" /></button>
          <span>{t(formatNote(r.format))}{r.openDecklists && <DecklistNote open />}{pointers}</span>
        </form>
      )}
    </div>
    {watching && <RoomSpectators room={r} conn={conn} nav={nav} close={() => watch(false)} />}
    {closing && !opponent && <Modal label={t('Close room')} close={() => confirmClose(false)}>
      <h2>{t('Close this room?')}</h2>
      <p>{t('You’re the only player here. Leaving will close the room and invalidate its invite.')}</p>
      <div className="mpPair">
        <button onClick={() => confirmClose(false)}>{t('Stay')}</button>
        <button disabled={disabled} onClick={() => { confirmClose(false); void send('leave') }}>{t('Close room')}</button>
      </div>
    </Modal>}
  </main></ArtworkContext.Provider>
}
