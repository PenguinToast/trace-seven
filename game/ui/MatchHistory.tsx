import { catalogKey } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'
import { pending, type NativeDisabled } from './disabled.ts'
import { errorMessage } from '../engine/messageError.ts'
import { useLanguage } from './i18n/language.tsx'
import { Pagination } from './Pagination.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { SettingsHelp } from './SettingsHelp.tsx'
import { useMatchArtwork } from './cards/artwork.ts'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../catalog.ts'
import { guestExpired, matchPageSize, matchQueryLimit, openExpired, replayExpired, rival, sides, type Brief, type MatchHistoryPage } from '../protocol.ts'
import { matchSummary } from '../matchSearch.ts'
import type { Side } from '../types.ts'
import { identityName } from './cards/names.ts'
import { Glyph } from './icons.tsx'
import type { ArchivePosition, Navigation } from './navigation.ts'
import { sideName } from './playerName.ts'
import { ProfileName } from './account/ProfileName.tsx'
import { Modal } from './shared.tsx'
import { Totals } from './table/Scorecard.tsx'
import { ShareReplay } from './table/ShareReplay.tsx'
import { ExportReplay } from './table/replayExport.tsx'
import { useReplayRefresh } from './ReleaseNotes.tsx'
import { rpc } from './client.ts'
import './matchHistory.css'

function Seat({ g, side, name }: { g: Brief; side: Side; name: string }) {
  const { t, locale, card: localize } = useLanguage(g.deckFormats?.[side])
  const cardArt = useMatchArtwork(g.deckFormats?.corp, g.deckFormats?.runner, g.identityPrintings)
  const card = cards[g.identities?.[side] ?? '']
  const title = card && localize(card).title
  return <div className={'recordSeat ' + side}>
    <span className="recordArt">
      {card ? <img loading="lazy" src={cardArt(card.art)} alt="" /> : <Glyph name={side} />}
    </span>
    <div>
      <span><ProfileName name={name} profileKey={side === g.side ? undefined : g.opponent?.profileKey} /> · {t(sideName(side))}</span>
      {title && <strong title={title}>{identityName(title)}</strong>}
    </div>
    {g.score && <b title={t('Agenda points')} aria-label={g.score[side] + ' ' + t('Agenda points').toLocaleLowerCase(locale)}>
      <Glyph name="points" /> {g.score[side]}
    </b>}
  </div>
}

function ImportButton({ open }: { open: (file: File) => Promise<void> }) {
  const offerRefresh = useReplayRefresh()
  const { t, diagnostic } = useLanguage()
  const picker = useRef<HTMLInputElement>(null)
  const [busy, load] = useState(false)
  const [error, report] = useState<ReturnType<typeof errorMessage>>('')
  return <>
    <button onClick={() => picker.current?.click()} disabled={pending(busy)} title={t('Open a .json or .json.gz replay on this device')}>
      <Glyph name="folder" /> {t(busy ? 'Opening replay…' : 'Open replay file')}
    </button>
    <input ref={picker} hidden type="file" accept=".json,.gz,application/json,application/gzip"
      onChange={async e => {
        const file = e.target.files?.[0]
        if (!file) return
        e.target.value = ''
        report('')
        load(true)
        try { await open(file) }
        catch (error) {
          if (picker.current) report(offerRefresh(error) ?? errorMessage(error))
        }
        finally { load(false) }
      }} />
    {error && <p role="alert">{diagnostic(error)}</p>}
  </>
}

export function SavedResult({ game, close }: { game: Brief; close: () => void }) {
  const { t } = useLanguage()
  const { mode, opponent, status } = matchSummary(game, t)
  return <Modal label={t('Match result')} close={close}>
    <small>{mode}</small>
    <h2>{t(catalogKey(status))}{game.reason && ' · ' + t(catalogKey(game.reason))}</h2>
    <section className="matchStats savedResult">
      <div className="savedSeats">{sides.map(side =>
        <Seat key={side} g={game} side={side} name={side === game.side ? t('You') : opponent} />
      )}</div>
      {game.totals && <section className="recap" aria-label={t('Totals')}><Totals stats={game.totals} /></section>}
      <small>{t('Replay expired')}</small>
    </section>
  </Modal>
}

function MatchRow({ game: g, date, time, disabled, restored, open, showResult, exportGame }: {
  game: Brief
  date: Intl.DateTimeFormat
  time: Intl.DateTimeFormat
  disabled: NativeDisabled
  restored: boolean
  open: (to: 'board' | 'replay') => void
  showResult: (game: Brief) => void
  exportGame: (game: Brief) => void
}) {
  const { t, phrase } = useLanguage()
  const { mode, opponent, status, detail } = matchSummary(g, t)
  const expired = replayExpired(g)
  const until = g.openExpiresAt === undefined ? g.guestExpiresAt ?? g.replayExpiresAt
    : Math.min(g.openExpiresAt, g.guestExpiresAt ?? Infinity)
  const deadline = until ? t('Expires {date}', { date: display(date.format(until) + ' · ' + time.format(until)) }) : undefined
  const reason = expired ? g.reason : detail
  return <article className="matchRecord">
    <header>
      <bdi>{mode}</bdi>
      <time dateTime={new Date(g.at).toISOString()} title={t('Match started')}>
        <span>{date.format(g.at)}</span> <span>{time.format(g.at)}</span>
      </time>
    </header>
    <Seat g={g} side={g.side} name={t('You')} />
    <Seat g={g} side={rival(g.side)} name={opponent} />
    <div className="recordStatus" data-status={status}>
      <strong>{status === 'Expired' ? phrase('Expired', 'Expired match') : t(catalogKey(status))}</strong>
      {reason && (g.winner ? t(catalogKey(reason)) : reason)}
    </div>
    {status === 'Expired' && g.openExpiresAt !== undefined ? <footer className="expired">
      <time dateTime={new Date(g.openExpiresAt).toISOString()}
        aria-label={t('Expired {date}', { date: display(date.format(g.openExpiresAt) + ' · ' + time.format(g.openExpiresAt)) })}>
        <span>{date.format(g.openExpiresAt)}</span> · <span>{time.format(g.openExpiresAt)}</span>
      </time>
    </footer> : expired ? <footer className="expired">
      {g.totals && <button className="recordOpen" disabled={disabled} aria-haspopup="dialog"
        onClick={() => showResult(g)}>{t('Result')}</button>}
      {t('Replay expired')}
    </footer> : <footer>
      <button className="recordOpen" disabled={disabled} onClick={() => open('board')}>
        {g.winner ? t('Result') : <><Glyph name="play" /> {t('Resume')}</>}
      </button>
      {g.winner && <>
        <button disabled={disabled} title={deadline} onClick={() => open('replay')}>
          <Glyph name="replay" /> {t('Replay')}
        </button>
        <ShareReplay game={g} disabled={disabled || pending(restored)} />
        <button disabled={disabled || pending(restored)} aria-haspopup="dialog" aria-label={t('Export replay')}
          title={t('Export replay')} onClick={() => exportGame(g)}>
          <Glyph name="download" />
        </button>
      </>}
      {until !== undefined && (g.openExpiresAt || g.guestExpiresAt || until - Date.now() < 14 * 86_400_000) && (
        <span className="recordDeadline" title={deadline}>
          {t(g.openExpiresAt || g.guestExpiresAt ? 'Game expires {date}' : 'Replay expires {date}', { date: display(date.format(until)) })}
        </span>
      )}
    </footer>}
  </article>
}

type Filter = Omit<ArchivePosition, 'top'>
type LoadedPage = { filter: Filter; results: MatchHistoryPage; restored?: boolean }
const allMatches: Filter = { query: '', status: 0, page: 0 }

function useHistoryPage(filter: Filter, online: boolean, { historyGames: games, historyPage }: Navigation) {
  // Only an explicit return to the same cutoff can use these rows. Opening
  // a table still requests its seat. Sharing and export wait for fresh data.
  const [loaded, setLoaded] = useState<LoadedPage | undefined>(() => {
    const saved = historyPage.current
    if (saved && filter.asOf !== undefined && saved.results.asOf === filter.asOf && saved.results.page === filter.page &&
        saved.filter.status === filter.status && saved.filter.query === filter.query)
      return { filter, results: saved.results, restored: true }
  })
  const [waiting, showWait] = useState<Filter>()
  const [error, report] = useState('')
  const [visits, refresh] = useState(0)
  useEffect(() => {
    const resume = () => { if (!document.hidden) refresh(n => n + 1) }
    document.addEventListener('visibilitychange', resume)
    return () => document.removeEventListener('visibilitychange', resume)
  }, [])
  // Refresh when a match enters or leaves a filter. Other live board
  // changes can update the visible rows without fetching another page.
  const membership = useMemo(() => games.map(g =>
    [g.id, g.winner, openExpired(g), g.branch, g.shared, g.grantedView, filter.query && g.score?.turn].join(':')
  ).join(','), [games, filter.query])
  const live = useMemo(() => new Map(games.map(g => [g.id, g])), [games])
  useEffect(() => {
    if (!online) return
    let active = true
    report('')
    // Coalesce search edits and live updates from other tables. Status
    // changes and page turns can use the submitted query immediately.
    const editing = loaded && filter.query && filter.query !== loaded.filter.query
    const delay = loaded?.filter === filter && !loaded.restored ? 600 : editing ? 300 : 0
    // Time the request itself, excluding the debounce between keystrokes.
    let notice: ReturnType<typeof setTimeout> | undefined
    const timer = setTimeout(async () => {
      if (loaded?.filter !== filter) notice = setTimeout(() => showWait(filter), 180)
      try {
        const results = await rpc<MatchHistoryPage>('matchHistory', filter)
        if (active) {
          historyPage.current = { filter, results }
          setLoaded(historyPage.current)
        }
      } catch (e) {
        if (active) report((e as Error).message)
      } finally {
        clearTimeout(notice)
      }
    }, delay)
    return () => { active = false; clearTimeout(timer); clearTimeout(notice) }
  }, [filter, online, membership, visits])
  const rows = loaded?.results.games.map(g => {
    const newer = live.get(g.id)
    const row = newer && newer.revision > g.revision ? newer : g
    // Board updates omit profile links. Use the current history response
    // for this match, never a restored page's permission.
    const profileKey = online && !loaded.restored && !error ? g.opponent?.profileKey : undefined
    return row.opponent && profileKey !== row.opponent.profileKey
      ? { ...row, opponent: { ...row.opponent, profileKey } } : row
  }).filter(g => !guestExpired(g) && (filter.status !== 1 || !openExpired(g)))
  return { loaded, rows, error, waiting: waiting === filter }
}

export function MatchHistory({ nav, online, guest, onImport }: {
  guest: boolean
  nav: Navigation
  online: boolean
  onImport: (file: File, archive: ArchivePosition) => Promise<void>
}) {
  const { t, locale, phrase } = useLanguage()
  const { date, time } = useMemo(() => ({
    date: new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }),
    time: new Intl.DateTimeFormat(locale, { timeStyle: 'short' }),
  }), [locale])
  const { archive } = nav.route
  const filter = useMemo<Filter>(() => archive
    ? { query: archive.query, status: archive.status, page: archive.page, asOf: archive.asOf }
    : allMatches, [archive])
  const [exporting, exportGame] = useState<Brief>()
  const [result, showResult] = useState<Brief>()
  const { query, status } = filter
  const { loaded, rows, error, waiting } = useHistoryPage(filter, online, nav)
  const results = loaded?.results
  const current = loaded?.filter === filter ? loaded.results : undefined
  const disabled = pending(!current || !online)
  const main = useRef<HTMLElement>(null)
  const scroll = useRef(archive?.top)
  const turn = useRef(false)
  useLayoutEffect(() => { scroll.current = archive?.top }, [archive])
  useLayoutEffect(() => {
    if (!current || !main.current) return
    if (scroll.current !== undefined) {
      const top = scroll.current
      if (main.current.scrollHeight > main.current.clientHeight) main.current.scrollTop = top
      else window.scrollTo(0, top)
      scroll.current = undefined
    }
    if (turn.current) {
      const first = main.current.querySelector<HTMLElement>('.pageSummary, .recordOpen')
      first?.focus({ preventScroll: true })
      first?.scrollIntoView({ block: 'nearest' })
      turn.current = false
    }
  }, [current])
  function position(): ArchivePosition {
    return { ...filter, page: current?.page ?? filter.page, asOf: current?.asOf ?? filter.asOf,
      top: main.current?.scrollTop || window.scrollY }
  }
  function search(query: string, next = status) {
    turn.current = false
    nav.browseArchive({ query, status: next, page: 0, top: position().top })
  }
  const pages = loaded && <Pagination label={t('Match history pages')} size={matchPageSize}
    total={loaded.results.counts[loaded.filter.status]} page={loaded.results.page}
    disabled={disabled} select={page => {
      turn.current = true
      const previous = position()
      nav.browseArchive({ ...previous, page, top: 0 }, previous)
    }} />
  const empty = current && !query && !current.counts[0]
  const guestLimit = t('Guest results expire 30 days after the last move.')
  const policy = [
    t('Lessons, puzzles and campaign matches expire after 7 days without a move. Skirmish, multiplayer and Heist matches expire after 30 days.'),
    guest ? guestLimit : t('Replays expire 90 days after a match ends. Results stay in your history.'),
    t('Imported files open locally.'),
  ].join(' ')
  return <main className="matchArchive" ref={main}>
    <header className="archiveHeading">
      <h1>{t('Match history')}</h1>
      <ImportButton open={file => onImport(file, position())} />
      <p className="archivePolicy">
        {guest ? guestLimit : t('Unfinished games and replays expire. Completed results stay in your history.')}
        <SettingsHelp id="archive-expiry" label={t('Game and replay expiry')} help={policy} />
      </p>
    </header>
    {exporting && <ExportReplay game={exporting} close={() => exportGame(undefined)} />}
    {result && <SavedResult game={result} close={() => showResult(undefined)} />}
    {results && !empty && <div className="archiveTools">
      <ChoiceGroup value={status} role="group" aria-label={t('Match status')}>
        {[t('All'), t('In progress'), t('Finished'), phrase('Expired', 'Expired matches')].slice(0, results.counts.length).map((label, i) =>
          <button key={i} aria-pressed={status === i} onClick={() => search(query, i)}>
            {label} <span>{results.counts[i].toLocaleString(locale)}</span>
          </button>
        )}
      </ChoiceGroup>
      <div className="ws-search">
        <Glyph name="search" />
        <input type="search" aria-label={t('Find matches')} placeholder={t('Identity, opponent or mode')}
          value={query} maxLength={matchQueryLimit} onChange={e => search(e.target.value)} />
        {query && <button aria-label={t('Clear search')} onClick={() => search('')}><Glyph name="close" /></button>}
      </div>
    </div>}
    {!online ? <p role="status">{t('Connecting to your saved games…')}</p>
      : error ? <p role="alert">{t(catalogKey(error))} <button onClick={() => nav.browseArchive(position())}>{t('Try again')}</button></p>
      : !current && waiting && <p className="archiveLoading" role="status">{t('Loading matches…')}</p>}
    {empty && online && <div className="archiveEmpty">
      <p>{t('No matches saved yet.')}</p>
      <button onClick={() => nav.open('learn')}>{t('Learn to play')}</button>
      <button onClick={() => nav.go('practice')}>{t('Play a skirmish')}</button>
    </div>}
    {current && !empty && !current.games.length && <div className="archiveEmpty" role="status">
      <p>{t('No matching games.')}</p>
      <button onClick={() => search('', 0)}>{t('Show all matches')}</button>
    </div>}
    {rows && <div className="archiveResults" aria-busy={online && !error && (!current || !!loaded?.restored)}>
      {pages}
      {rows.map(g => <MatchRow key={g.id} game={g} date={date} time={time} disabled={disabled} restored={!!loaded?.restored} showResult={showResult} exportGame={exportGame}
        open={to => nav.historyMatch(g.id, to, position())} />)}
      {pages}
    </div>}
  </main>
}
