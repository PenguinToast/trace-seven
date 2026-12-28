import { useCardArt } from './cards/artwork.ts'
import { catalogKey } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { useContext, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { CloseGames } from './CloseGames.tsx'
import { ReportButton, ReportForm } from './BugReport.tsx'
import { DiscordLink } from './DiscordLink.tsx'
import { RoomDetails, RoomTitle } from './table/ViewingLinks.tsx'
import { matchErrors, type BugReport, type Snapshot } from '../protocol.ts'
import type { View } from '../types.ts'
import type { Chapter } from '../story/index.ts'
import type { GameTipId } from '../gameTips.ts'
import { BuildBadge, UpdateNotice } from './ReleaseNotes.tsx'
import { AccountButton } from './account.tsx'
import type { SessionControl, useProfile } from './profile.ts'
import type { useAudioSettings } from './audio.ts'
import type { Connection } from './client.ts'
import type { Navigation } from './navigation.ts'
import { Learn } from './campaign/learning.tsx'
import { TableHeader, TableOptions, TablePreferences, TablePreferencesProvider } from './table/TablePreferences.tsx'
import { ShortcutDialog } from './table/Shortcuts.tsx'
import { BoardJumps } from './table/BoardJumps.tsx'
import { Guide } from './table/Guide.tsx'
import { Glyph, Icon } from './icons.tsx'
import { Mark, Wordmark } from './Brand.tsx'
import { playmatStyle } from './account/Personalize.tsx'
import { isLocationMat } from '../appearance.ts'
import { Modal, Settings } from './shared.tsx'
import { JoinPushSettings } from './lobby/JoinPushSettings.tsx'
import { useMotionPreferences } from './motionPreferences.tsx'

export type SessionFrame = {
  account: SessionControl
  conn: Connection
  profile: ReturnType<typeof useProfile>
  nav: Navigation
  audio: ReturnType<typeof useAudioSettings>
}

export function connectionWarning(online: boolean, opponentOffline?: boolean) {
  return !online ? 'Reconnecting' : opponentOffline ? 'Opponent offline' : undefined
}

function Signal({ warning }: { warning?: string }) {
  const { t } = useLanguage()
  return <small className={'signal' + (warning ? ' off' : '')}>{t(catalogKey(warning || 'Connected'))}</small>
}

const signInReasons = {
  profile: ['account', 'Player profile', 'Sign in to see your record and choose what to share.'],
  puzzles: ['puzzles', 'Puzzle builder', 'Sign in to save drafts and share puzzles.'],
  multiplayer: ['lobby', 'Play online', 'Sign in to host a table, join a friend or watch a live match.'],
  invite: ['lobby', 'Join this table', 'Sign in to open your invitation. We’ll keep the link in this tab.'],
  match: ['lock', 'Open a private match', 'This game isn’t available to this guest. If you played it on your account, sign in to open it.'],
  replay: ['replay', 'Watch this replay', 'Sign in to watch this shared replay. We’ll keep your place in this tab.'],
  spectator: ['watch', 'Watch this match', 'Sign in to watch. We’ll keep the link in this tab.'],
  report: ['bug', 'Report a bug', 'Sign in to send a private report to the game’s operator.'],
  admin: ['lock', 'Admin dashboard', 'Sign in with an administrator account to open this page.'],
} as const

export function SignInPrompt({ account, reason }: { account: SessionControl; reason: keyof typeof signInReasons }) {
  const { t } = useLanguage()
  const [icon, title, description] = signInReasons[reason]
  return <section className="onlinePrompt">
    <Icon name={icon} />
    <h2>{t(title)}</h2>
    <p>{reason === 'match' && t('This match may have expired or belong to another account.') + ' '}{t(description)}</p>
    <AccountButton account={account} online />
    {(reason === 'multiplayer' || reason === 'report') && <DiscordLink />}
  </section>
}

function MatchNotice({ message, nav, close }: { message: string; nav: Navigation; close: () => void }) {
  const { t } = useLanguage()
  const [picking, pick] = useState(false)
  if (picking) return <CloseGames close={close} />
  const unavailable = message === 'Table unavailable'
  const limit = !unavailable && message !== matchErrors.expired
  const title = t(unavailable ? 'Table unavailable' : message === matchErrors.expired ? 'Match expired' : 'Open match limit')
  return <Modal label={title} close={close}>
    <h2>{title}</h2>
    <p role="alert">{t(catalogKey(unavailable ? 'This match may have expired or belong to another account.' : message))}</p>
    {message !== matchErrors.opponentFull && <div className="row wrap">
      {limit && <button className="primary" aria-haspopup="dialog" onClick={() => pick(true)}>{t('Close games')}</button>}
      <button className={limit ? undefined : 'primary'} onClick={() => nav.browseArchive({ query: '', status: 1, page: 0, top: 0 })}>
        <Glyph name="archive" />{t('Match history')}
      </button>
      <button onClick={() => nav.browsePuzzles()}><Glyph name="puzzles" />{t('Puzzles')}</button>
    </div>}
  </Modal>
}

function AppTools({ account, profile, conn, audio, nav, close }: SessionFrame & { close?: () => void }) {
  const { t } = useLanguage()
  const { muted, mute } = audio
  const sound = t(muted ? 'Unmute' : 'Mute')
  function open(popup: 'help' | 'settings' | 'report') {
    close?.()
    nav.open(popup)
  }
  return (
    <>
      {/* The persistent account control already opens a dialog on a save conflict. */}
      {(!close || !profile.conflicts.length) && <AccountButton account={account} profile={profile} online={conn.online}
        settings={nav.route.page === 'file' || (nav.route.page === 'profile' && nav.route.playerKey === undefined)}
        openProfile={() => { close?.(); nav.go('profile') }} />}
      <button className="bare" aria-label={t('Field guide')} title={t('Field guide')} aria-haspopup="dialog" onClick={() => open('help')}>
        <Icon name="guide" />{close && t('Field guide')}
      </button>
      <button className="bare" aria-label={sound} title={sound} onClick={() => mute(!muted)}>
        <Icon name={muted ? 'mute' : 'sound'} />{close && sound}
      </button>
      <button className="bare appSettings" aria-label={t('Settings')} title={t('Settings and bug reports')} aria-haspopup="dialog" onClick={() => open('settings')}>
        <Icon name="settings" />{close && t('Settings')}
      </button>
      {close && <ReportButton open={() => open('report')} />}
    </>
  )
}

export function PlayNavigation({ frame, title, side, back, destination, warning, close, log, room }: {
  room?: Snapshot
  frame: SessionFrame
  title: string
  side: View['side']
  back: () => void
  destination: string
  warning?: string
  close: () => void
  log: () => void
}) {
  const { t } = useLanguage()
  return (
    <section className="playNavigation">
      <h2>{t('Game menu')}</h2>
      <div className="playContext"><small>{title}</small><Signal warning={warning} /></div>
      {room && <RoomDetails snap={room} offline={!frame.conn.online} compact />}
      <div className="playLinks">
        <button className="bare" onClick={back}><Icon name="back" />{t(catalogKey(destination))}</button>
        <button className="bare" aria-haspopup="dialog" onClick={log}><Icon name="log" />{t('Match log')}</button>
        <AppTools {...frame} close={close} />
      </div>
      <BoardJumps side={side} close={close} />
    </section>
  )
}

// The back button takes space on every screen except Home. Move only the
// wordmark into its new slot, keeping both buttons live at their final bounds.
function HomeButton({ home, go }: { home: boolean; go: Navigation['go'] }) {
  const { t } = useLanguage()
  const button = useRef<HTMLButtonElement>(null)
  const previous = useRef<{ x: number; y: number; width: number; viewport: number }>(undefined)
  const { reduce } = useMotionPreferences()
  useLayoutEffect(() => {
    const logo = button.current!.querySelector('.wordmark')!
    const from = previous.current
    const { x, y, width } = logo.getBoundingClientRect()
    const top = y + scrollY
    previous.current = { x, y: top, width, viewport: innerWidth }
    if (reduce || !from?.width || !width || from.viewport !== innerWidth || from.x === x) return
    const move = logo.animate([
      { transform: `translate(${from.x - x}px, ${from.y - top}px) scale(${from.width / width})` },
      { transform: 'none' },
    ], { duration: 230, easing: 'cubic-bezier(.18,.8,.3,1)' })
    return () => move.cancel()
  }, [home, reduce])
  return <button className="brand bare" ref={button} aria-label={t('Trace Seven home')} onClick={() => go('home')}>
    <Wordmark caption={home} />
    <Mark />
  </button>
}

function SettingsPanel({ conn, audio, nav, table, viewing, setSlot }: Pick<SessionFrame, 'conn' | 'audio' | 'nav'> & {
  table: boolean
  viewing: boolean
  setSlot: (slot: HTMLElement | null) => void
}) {
  const { t } = useLanguage()
  const [onTable, select] = useState(table)
  const [editing, edit] = useState(false)
  const preferences = useContext(TablePreferences)!
  return <>
    <header className="settingsHeading"><h2>{t('Settings')}</h2><ReportButton open={() => nav.open('report')} /></header>
    <div className="settingsSections" role="group" aria-label={t('Settings')}>
      <button aria-pressed={!onTable} onClick={() => select(false)}>{t('General')}</button>
      <button aria-pressed={onTable} onClick={() => select(true)}>{t('Table')}</button>
    </div>
    {onTable ? <>
      <TableOptions viewing={viewing} shortcuts={() => edit(true)} />
      {table && !viewing && <div ref={setSlot} />}
    </> : (
      <Settings animation={conn.animation} audio={audio}>
        {conn.accountId && <JoinPushSettings key={conn.accountId} accountId={conn.accountId} online={conn.online} />}
      </Settings>
    )}
    {editing && <ShortcutDialog keyboard={preferences} close={() => edit(false)} />}
  </>
}

export function Frame({
  account, conn, profile, nav, audio, title, children, shown, position, guideChapter, guideTip, opponentOffline, room,
  back = () => nav.go('home'),
}: SessionFrame & {
  title: string
  children?: ReactNode
  shown?: View
  room?: Snapshot
  position?: BugReport['position']
  guideChapter?: Chapter
  guideTip?: GameTipId
  opponentOffline?: boolean
  back?: () => void
}) {
  const language = useLanguage()
  const { t } = language
  const { route, popup, open, go, games, startLesson } = nav
  const page = route.page === 'file' || route.page === 'shared' || (route.page === 'admin' && route.adminTable && shown)
    ? 'table' : route.page
  const { animateArt } = useMotionPreferences()
  const mat = page === 'table' ? profile.playmat : undefined
  const destination = page === 'profile' ? title : page
  const art = useCardArt()
  const locationMat = mat && isLocationMat(mat)
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const [settingsSlot, setSettingsSlot] = useState<HTMLElement | null>(null)
  const header = useMemo(() => ({
    slot, settingsSlot, settings: (show: boolean) => open(show ? 'settings' : undefined),
  }), [slot, settingsSlot, open])
  const rain = mat !== 'Plain' && (!locationMat || mat === 'Mumbad')
  return <TablePreferencesProvider>
    <div ref={art.bindPreview} className={'screen ' + page + 'Page'} data-location-mat={locationMat || undefined} style={mat && playmatStyle(mat)}>
      {animateArt && rain && page !== 'home' && page !== 'camp' && <div className="rain" />}
      <UpdateNotice localReplay={route.page === 'file'} />
      <nav>
        {page !== 'home' && (
          <button className="navBack bare" aria-label={t('Back')} onClick={back}>
            <Icon name="back" />
          </button>
        )}
        <HomeButton home={page === 'home'} go={go} />
        {page === 'home' && conn.release
          ? <BuildBadge info={conn.release} online={conn.online} />
          : room ? <RoomTitle title={title} snap={room} offline={!conn.online} />
          : <small key={destination} className="context" title={page === 'table' ? title : undefined}>{page === 'table' ? title : t(catalogKey(title))}</small>}
        {shown && <BoardJumps side={shown.side} />}
        <span className="grow" />
        <Signal warning={connectionWarning(conn.online, opponentOffline)} />
        {shown && <span className="tableHeader" ref={setSlot} />}
        <AppTools {...{ account, conn, profile, nav, audio }} />
        {page !== 'table' && <span className="navLight" aria-hidden="true"
          key={'light-' + destination + ('room' in route && route.room ? '-room' : '')} />}
      </nav>
      <TableHeader value={shown ? header : null}>{children}</TableHeader>
      {popup === 'learn' && <Learn games={games} close={() => open(undefined)} play={startLesson} />}
      {popup === 'report' && <Modal label={t('Report a bug')} close={() => open(undefined)}>
        {conn.user
          ? <ReportForm online={conn.online} shown={shown} position={position} close={() => open(undefined)}
              page={position?.move !== undefined || route.page === 'shared' ? 'replay' : route.page === 'safehouse' ? 'heist' : route.page === 'table' && route.viewing ? 'spectator' : route.page} />
          : <SignInPrompt account={account} reason="report" />}
      </Modal>}
      {(popup === 'settings' || popup === 'help' || popup === 'tips') && (
        <Modal label={t(popup === 'settings' ? 'Settings' : 'Field guide')} close={() => open(undefined)}>
          {popup !== 'settings' ? (
            <Guide mission={shown?.mission?.id} chapter={guideChapter} goal={shown?.[shown.side].goal}
              firstTip={popup === 'tips' ? guideTip : undefined} />
          ) : (
            <SettingsPanel conn={conn} audio={audio} nav={nav} table={!!shown} setSlot={setSettingsSlot}
              viewing={!!shown && (route.page !== 'table' || !!route.viewing || position?.move !== undefined)} />
          )}
        </Modal>
      )}
      {conn.matchIssue && <MatchNotice key={conn.matchIssue} message={conn.matchIssue} nav={nav} close={() => conn.showMatchIssue(undefined)} />}
      {conn.error && (
        <button className="error" role="alert" title={t('Dismiss error')} onClick={() => conn.report('')}>
          {language.diagnostic(conn.error)} <Glyph name="close" />
        </button>
      )}
    </div>
  </TablePreferencesProvider>
}
