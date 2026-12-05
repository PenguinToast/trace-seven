import { Pagination } from './Pagination.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useCardArt } from './cards/artwork.ts'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../catalog.ts'
import { matchPageSize, matchQueryLimit, replayExpired, rival, type Brief, type MatchHistoryPage } from '../protocol.ts'
import { matchSummary } from '../matchSearch.ts'
import type { Side } from '../types.ts'
import { identityName } from './cards/names.ts'
import { Glyph } from './icons.tsx'
import type { ArchivePosition, Navigation } from './navigation.ts'
import { sideName } from './playerName.ts'
import { ShareReplay } from './table/ShareReplay.tsx'
import { ExportReplay } from './table/replayExport.tsx'
import { rpc } from './client.ts'
import './matchHistory.css'

const date = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' })
const time = new Intl.DateTimeFormat(undefined, { timeStyle: 'short' })

function Seat({ g, side, name }: { g: Brief; side: Side; name: string }) {
  const cardArt = useCardArt()
  const card = cards[g.identities?.[side] ?? '']
  return <div className={'recordSeat ' + side}>
    <span className="recordArt">
      {card ? <img loading="lazy" src={cardArt(card.art)} alt="" /> : <Glyph name={side} />}
    </span>
    <div>
      <span><bdi>{name}</bdi> · {sideName(side)}</span>
      {card && <strong title={card.title}>{identityName(card.title)}</strong>}
    </div>
    {g.score && <b title="Agenda points" aria-label={g.score[side] + ' agenda points'}>
      <Glyph name="points" /> {g.score[side]}
    </b>}
  </div>
}

function ImportButton({ open }: { open: (file: File) => Promise<void> }) {
  const picker = useRef<HTMLInputElement>(null)
  const [busy, load] = useState(false)
  const [error, report] = useState('')
  return <>
    <button onClick={() => picker.current?.click()} disabled={busy} title="Open a .json or .json.gz replay on this device">
      <Glyph name="folder" /> {busy ? 'Opening replay…' : 'Import replay'}
    </button>
    <input ref={picker} hidden type="file" accept=".json,.gz,application/json,application/gzip"
      onChange={async e => {
        const file = e.target.files?.[0]
        if (!file) return
        e.target.value = ''
        report('')
        load(true)
        try { await open(file) }
        catch (error) { report((error as Error).message) }
        finally { load(false) }
      }} />
    {error && <p role="alert">{error}</p>}
  </>
}

function MatchRow({ game: g, disabled, open, exportGame }: {
  game: Brief
  disabled: boolean
  open: (to: 'board' | 'replay') => void
  exportGame: (game: Brief) => void
}) {
  const { mode, opponent, status, detail } = matchSummary(g)
  const expired = replayExpired(g)
  const until = g.guestExpiresAt ?? g.replayExpiresAt
  const deadline = until ? 'Expires ' + date.format(until) + ' · ' + time.format(until) : undefined
  return <article className="matchRecord">
    <header>
      <bdi>{mode}</bdi>
      <time dateTime={new Date(g.at).toISOString()} title="Match started">
        <span>{date.format(g.at)}</span> <span>{time.format(g.at)}</span>
      </time>
    </header>
    <Seat g={g} side={g.side} name="You" />
    <Seat g={g} side={rival(g.side)} name={opponent} />
    <div className="recordStatus" data-status={status}><strong>{status}</strong>{expired ? g.reason : detail}</div>
    {expired ? <footer>Replay expired</footer> : <footer>
      <button className="recordOpen" disabled={disabled} onClick={() => open('board')}>
        {g.winner ? 'Result' : <><Glyph name="play" /> Resume</>}
      </button>
      {g.winner && <>
        <button disabled={disabled} title={deadline} onClick={() => open('replay')}>
          <Glyph name="replay" /> Replay
        </button>
        <ShareReplay game={g} disabled={disabled} />
        <button disabled={disabled} aria-haspopup="dialog" aria-label="Export replay"
          title="Export replay" onClick={() => exportGame(g)}>
          <Glyph name="download" />
        </button>
      </>}
      {until !== undefined && (g.guestExpiresAt || until - Date.now() < 14 * 86_400_000) && (
        <span className="recordDeadline" title={deadline}>{g.guestExpiresAt ? 'Game' : 'Replay'} expires {date.format(until)}</span>
      )}
    </footer>}
  </article>
}

type Filter = Omit<ArchivePosition, 'top'>
const allMatches: Filter = { query: '', status: 0, page: 0 }

function useHistoryPage(filter: Filter, online: boolean, games: Brief[]) {
  const [loaded, setLoaded] = useState<{ filter: Filter; results: MatchHistoryPage }>()
  const [waiting, showWait] = useState<Filter>()
  const [error, report] = useState('')
  // Refresh when a match enters or leaves a filter. Other live board
  // changes can update the visible rows without fetching another page.
  const membership = useMemo(() => games.map(g =>
    [g.id, g.winner, g.branch, g.shared, g.grantedView, filter.query && g.score?.turn].join(':')
  ).join(','), [games, filter.query])
  const live = useMemo(() => new Map(games.map(g => [g.id, g])), [games])
  useEffect(() => {
    if (!online) return
    let active = true
    report('')
    // Coalesce search edits and live updates from other tables. Status
    // changes and page turns can use the submitted query immediately.
    const editing = loaded && filter.query && filter.query !== loaded.filter.query
    const delay = loaded?.filter === filter ? 600 : editing ? 300 : 0
    // Time the request itself, excluding the debounce between keystrokes.
    let notice: ReturnType<typeof setTimeout> | undefined
    const timer = setTimeout(async () => {
      if (loaded?.filter !== filter) notice = setTimeout(() => showWait(filter), 180)
      try {
        const results = await rpc<MatchHistoryPage>('matchHistory', filter)
        if (active) setLoaded({ filter, results })
      } catch (e) {
        if (active) report((e as Error).message)
      } finally {
        clearTimeout(notice)
      }
    }, delay)
    return () => { active = false; clearTimeout(timer); clearTimeout(notice) }
  }, [filter, online, membership])
  const rows = loaded?.results.games.map(g => {
    const newer = live.get(g.id)
    return newer && newer.revision > g.revision ? newer : g
  })
  return { loaded, rows, error, waiting: waiting === filter }
}

export function MatchHistory({ nav, online, guest, onImport }: {
  guest: boolean
  nav: Navigation
  online: boolean
  onImport: (file: File, archive: ArchivePosition) => Promise<void>
}) {
  const { route: { archive }, games } = nav
  const filter = useMemo<Filter>(() => archive
    ? { query: archive.query, status: archive.status, page: archive.page, asOf: archive.asOf }
    : allMatches, [archive])
  const [exporting, exportGame] = useState<Brief>()
  const { query, status } = filter
  const { loaded, rows, error, waiting } = useHistoryPage(filter, online, games)
  const results = loaded?.results
  const current = loaded?.filter === filter ? loaded.results : undefined
  const disabled = !current || !online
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
  const pages = loaded && <Pagination label="Match history pages" size={matchPageSize}
    total={loaded.results.counts[loaded.filter.status]} page={loaded.results.page}
    disabled={disabled} select={page => {
      turn.current = true
      const previous = position()
      nav.browseArchive({ ...previous, page, top: 0 }, previous)
    }} />
  const empty = current && !query && !current.counts[0]
  return <main className="matchArchive" ref={main}>
    <header className="archiveHeading">
      <h1>Match history</h1>
      <p>{guest ? 'New guest games and results expire 30 days after the last move.'
        : 'Replays expire 90 days after a match ends. Results stay in your history.'} Imported files open locally.</p>
      <ImportButton open={file => onImport(file, position())} />
    </header>
    {exporting && <ExportReplay game={exporting} close={() => exportGame(undefined)} />}
    {results && !empty && <div className="archiveTools">
      <ChoiceGroup value={status} role="group" aria-label="Match status">
        {['All', 'In progress', 'Finished'].map((s, i) =>
          <button key={s} aria-pressed={status === i} onClick={() => search(query, i)}>
            {s} <span>{results.counts[i].toLocaleString()}</span>
          </button>
        )}
      </ChoiceGroup>
      <div className="ws-search">
        <Glyph name="search" />
        <input type="search" aria-label="Find matches" placeholder="Identity, opponent or mode"
          value={query} maxLength={matchQueryLimit} onChange={e => search(e.target.value)} />
        {query && <button aria-label="Clear search" onClick={() => search('')}><Glyph name="close" /></button>}
      </div>
    </div>}
    {!online ? <p role="status">Connecting to your saved games…</p>
      : error ? <p role="alert">{error} <button onClick={() => nav.browseArchive(position())}>Try again</button></p>
      : !current && waiting && <p className="archiveLoading" role="status">Loading matches…</p>}
    {empty && online && <div className="archiveEmpty">
      <p>No matches saved yet.</p>
      <button onClick={() => nav.open('learn')}>Learn to play</button>
      <button onClick={() => nav.go('practice')}>Play a skirmish</button>
    </div>}
    {current && !empty && !current.games.length && <div className="archiveEmpty" role="status">
      <p>No matching games.</p>
      <button onClick={() => search('', 0)}>Show all matches</button>
    </div>}
    {rows && <div className="archiveResults" aria-busy={!current}>
      {pages}
      {rows.map(g => <MatchRow key={g.id} game={g} disabled={disabled} exportGame={exportGame}
        open={to => nav.historyMatch(g.id, to, position())} />)}
      {pages}
    </div>}
  </main>
}
