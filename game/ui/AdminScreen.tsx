import { pending as pendingRequest, visibleLimit } from './disabled.ts'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { adminPageSize, type AdminGame, type AdminPage, type AdminReport, type AdminRequest, type AdminUser } from '../admin.ts'
import type { ReplayResponse, Snapshot } from '../protocol.ts'
import { SettingsHelp } from './SettingsHelp.tsx'
import { AdminFilters } from './AdminFilters.tsx'
import { DirectoryClock, TableActivity } from './TableActivity.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Frame, SignInPrompt, type SessionFrame } from './Frame.tsx'
import { WatchScreen } from './MatchScreen.tsx'
import { ReplayFileScreen } from './ReplayFileScreen.tsx'
import { rpc } from './client.ts'
import { Glyph, Icon } from './icons.tsx'
import { sideName } from './playerName.ts'
import { Pagination } from './Pagination.tsx'
import { inbox, routeUrl, type AdminTable } from './routeUrl.ts'
import { Modal } from './shared.tsx'
import { openReplay, replayOptions, type ReplayFile } from './table/replayFile.ts'
import { useReplayRefresh } from './ReleaseNotes.tsx'
import './admin.css'

const date = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })
const tabs = [
  ['reports', 'bug', 'Reports'], ['replays', 'replay', 'Replays'], ['live', 'watch', 'Live games'], ['users', 'account', 'Users'],
] as const
const time = new Intl.DateTimeFormat(undefined, { timeStyle: 'short' })

export function AdminScreen({ frame, filter = inbox, table }: {
  frame: SessionFrame; filter?: AdminRequest; table?: AdminTable
}) {
  const { conn, account } = frame
  // A downloaded tape can keep playing through a connection interruption.
  // The next handshake rechecks the role before any further reads.
  if (!conn.user || !conn.admin || (!conn.online && table?.mode !== 'replay')) return <Frame {...frame} title="Admin">
    <main className="onlineGate">
      {!conn.user ? <SignInPrompt account={account} reason="admin" />
        : !conn.online ? <p role="status">Connecting…</p>
        : <section className="sheet"><h2>Admin access required</h2>
          <p>This account doesn’t have access to the dashboard.</p>
          <button onClick={() => frame.nav.go('home')}>Home</button>
        </section>}
    </main>
  </Frame>
  if (table) return <AdminViewer key={JSON.stringify(table)} frame={frame} table={table} />
  return <Frame {...frame} title="Admin"><Directory frame={frame} filter={filter} /></Frame>
}

// Keep privileged boards separate from the player's seats, progress and
// ordinary spectator feed. Leaving this screen drops the subscription.
function AdminViewer({ frame, table }: { frame: SessionFrame; table: AdminTable }) {
  const offerRefresh = useReplayRefresh()
  const { match, mode, report } = table
  const [file, setFile] = useState<ReplayFile>()
  const [board, setBoard] = useState<Snapshot>()
  const [error, fail] = useState('')
  const [retry, again] = useState(0)
  useEffect(() => {
    fail('')
    if (mode === 'live') return frame.conn.followAdmin(match, snapshot => {
      if (snapshot) setBoard(snapshot)
      else fail('The full-information board is unavailable.')
    }, e => fail(e.message))
    let active = true
    rpc<ReplayResponse>('adminReplay', { match, report, legacyMove: table.legacy ? table.move : undefined, ...replayOptions }).then(openReplay).then(
      f => { if (active) setFile(f) },
      e => { if (active) fail(offerRefresh(e) ?? e.message) },
    )
    return () => { active = false }
  }, [table, retry])
  if (file) return <ReplayFileScreen frame={frame} file={file} />
  if (board && !error) return <WatchScreen frame={frame} snap={board} />
  return <Frame {...frame} title="Admin" back={frame.nav.returnToAdmin}>
    <main className="onlineGate">
      {error ? <section className="sheet">
        <h2>Can’t open this {mode === 'live' ? 'game' : 'replay'}</h2>
        <p role="alert">{error}</p>
        <div className="adminActions">
          <button onClick={frame.nav.returnToAdmin}>Back to admin</button>
          <button onClick={() => again(n => n + 1)}>Try again</button>
        </div>
      </section> : <p role="status">{mode === 'live' ? 'Opening silent view…' : 'Loading replay…'}</p>}
    </main>
  </Frame>
}

type Browse = {
  history: (user: string, row: string) => void
  open: (table: AdminTable, row: string) => void
}

function AdminPages({ results: { page, total, more }, busy, select }: {
  results: AdminPage; busy: boolean; select: (page: number) => void
}) {
  // An older replica can answer a newly loaded client during a rollout.
  // It knows only whether a next page exists.
  if (total === undefined) return page || more ? <div className="pagination" role="group" aria-label="Admin pages">
    <button disabled={visibleLimit(!page, 'position') || pendingRequest(busy)} aria-label="Previous page" onClick={() => select(page - 1)}><Glyph name="previous" /></button>
    Page {page + 1}
    <button disabled={visibleLimit(!more, 'position') || pendingRequest(busy)} aria-label="Next page" onClick={() => select(page + 1)}><Glyph name="chevron" /></button>
  </div> : null
  return <Pagination label="Admin pages" page={page} size={adminPageSize} total={total} disabled={pendingRequest(busy)} select={select} />
}

function Directory({ frame: { nav }, filter }: { frame: SessionFrame; filter: AdminRequest }) {
  const { section, closed, user } = filter
  const [loaded, setLoaded] = useState<{ filter: AdminRequest; data: AdminPage; checked: number }>()
  const [error, fail] = useState('')
  const [version, refresh] = useState(0)
  const [busy, loading] = useState(false)
  const [notice, announce] = useState('')
  const results = loaded?.filter === filter ? loaded.data : undefined
  const main = useRef<HTMLElement>(null)
  const restore = useRef<string | undefined>(undefined)
  const focusPages = useRef(false)
  useLayoutEffect(() => {
    announce('')
    fail('')
    restore.current = history.state?.adminRow
    window.scrollTo(0, 0)
    if (main.current) main.current.scrollTop = 0
  }, [filter])
  useEffect(() => {
    let current = true
    let pending = false
    async function load(asOf?: number, background = false) {
      pending = true
      if (!background) loading(true)
      try {
        const data = await rpc<AdminPage>('adminDirectory', { ...filter, asOf })
        if (!current || (background && reading())) return
        fail('')
        setLoaded({ filter, data, checked: Date.now() })
      } catch (e) {
        if (current) fail((e as Error).message)
      } finally {
        pending = false
        if (current) loading(false)
      }
    }
    // Closing a report keeps the current cutoff. Refresh starts a new walk.
    void load(results?.asOf ?? filter.asOf)
    // Keep the first live page current while it's visible. Avoid shifting a
    // row under the pointer, keyboard focus or a reader further down the list.
    function reading() {
      return document.hidden || !!main.current?.querySelector('.adminRows:focus-within, .adminRows button:hover') ||
        Math.max(window.scrollY, main.current?.scrollTop ?? 0) > 0
    }
    const timer = section === 'live' && !filter.page
      ? setInterval(() => { if (!pending && !reading()) void load(undefined, true) }, 60_000)
      : undefined
    return () => { current = false; clearInterval(timer) }
  }, [filter, version])
  useLayoutEffect(() => {
    if (!results) return
    // Back and reload keep this walk's cutoff. A copied URL starts fresh.
    const path = routeUrl({ page: 'admin', admin: { ...filter, page: results.page } })
    history.replaceState({ ...history.state, adminAsOf: results.asOf }, '', path)
    const row = restore.current && document.getElementById('admin-' + restore.current)
    restore.current = undefined
    if (row) {
      row.focus({ preventScroll: true })
      row.scrollIntoView({ block: 'center' })
    } else if (focusPages.current || results.page !== filter.page) {
      const first = main.current?.querySelector<HTMLElement>('.pageSummary, .adminRows article, .adminEmpty')
      first?.focus({ preventScroll: true })
      first?.scrollIntoView({ block: 'nearest' })
    }
    focusPages.current = false
  }, [results, filter])
  const position = results ? { ...filter, page: results.page, asOf: results.asOf } : filter
  const browse: Browse = {
    history: (id, row) => nav.browseAdmin({ section: 'replays', user: id, page: 0, query: '' }, undefined, row),
    open: (table, row) => nav.browseAdmin(position, table, row),
  }
  const tab = user ? 'users' : section
  const heading = user ? 'Match history' : tabs.find(([id]) => id === section)![2]
  const narrowed = !!(filter.kind || filter.outcome || filter.recent)
  const changed = narrowed || filter.query || filter.closed || filter.sort
  const pages = results && <AdminPages results={results} busy={busy} select={page => {
    focusPages.current = true
    nav.browseAdmin({ ...position, page })
  }} />
  return <main className="adminDesk" ref={main}>
    <ChoiceGroup className="adminTabs" value={tab} role="group" aria-label="Admin sections">
      {tabs.map(([id, icon, label]) =>
        <button key={id} aria-pressed={tab === id} onClick={() => nav.browseAdmin({ section: id, query: '', page: 0 })}>
          <Icon name={icon} />{label}
        </button>)}
    </ChoiceGroup>
    {user && <button className="bare adminBack" onClick={nav.returnToUsers}><Glyph name="back" />All users</button>}
    <header>
      <h1>{heading}{results?.account && <> · <bdi>@{results.account.name}</bdi></>}</h1>
      {results?.total !== undefined && <span className="adminCount" role="status" aria-label="Matching results">
        {results.total.toLocaleString()}
      </span>}
      {(section === 'live' || section === 'replays') && <SettingsHelp id="admin-view" label={heading}
        help={section === 'live'
          ? 'Watch both sides silently. Players won’t see you in chat or the spectator count. Online counts seated players connected to Trace Seven. The clock shows when the game was last active.'
          : 'Replays show both sides, including hands, facedown cards and deck order.'} />}
      <div className="adminTools">
        {changed && <button className="bare" aria-label="Reset filters" onClick={() => nav.browseAdmin({ section, user, query: '', page: 0 })}>
          Reset<span> filters</span>
        </button>}
        <button className="bare" aria-label="Refresh results" title="Refresh results" disabled={pendingRequest(busy)}
          onClick={() => nav.browseAdmin({ ...position, asOf: undefined })}><Glyph name="retry" />
          {section === 'live' && results && loaded
            ? <time dateTime={new Date(loaded.checked).toISOString()}><span>Updated </span>{time.format(loaded.checked)}</time>
            : <span>Refresh</span>}
        </button>
      </div>
    </header>
    <AdminFilters filter={filter} select={nav.browseAdmin} />
    {error && <p role="alert">{error} <button onClick={() => refresh(n => n + 1)}>Try again</button></p>}
    {notice && <p className="adminNotice" role="status">{notice}</p>}
    {!results && !error && <p role="status">Loading…</p>}
    {results && <section className="adminRows" aria-label="Results" aria-busy={busy}>
      {pages}
      {results.reports.map(report => <Report key={report.id} report={report} browse={browse} done={() => {
        announce(report.id + ' moved to Closed.')
        refresh(n => n + 1)
      }} />)}
      {results.users.map(player => <User key={player.id} user={player} browse={browse} />)}
      {results.games.length > 0 && <DirectoryClock online>
        {results.games.map(game => <Game key={game.id} game={game} browse={browse} selected={user} />)}
      </DirectoryClock>}
      {!results.reports.length && !results.games.length && !results.users.length &&
        <p className="adminEmpty" role="status" tabIndex={-1}>{filter.query ? 'No results for “' + filter.query + '”.' :
          narrowed ? 'No results match these filters.' : section === 'reports' ? closed ? 'No closed reports.' : 'No open reports.' :
          user ? 'No games saved for this player.' : section === 'live' ? 'No live games.' :
          section === 'replays' ? 'No recordings available.' : 'No users.'}</p>}
      {pages}
    </section>}
  </main>
}

function User({ user, browse }: { user: AdminUser; browse: Browse }) {
  return <article id={'admin-' + user.id} tabIndex={-1} className="adminUser">
    <div><h3><bdi>@{user.name}</bdi></h3><small data-role={user.role}>{user.role}</small></div>
    <span>Joined {date.format(user.created)}</span>
    <span>{user.games} {user.games === 1 ? 'game' : 'games'}</span>
    <button onClick={() => browse.history(user.id, user.id)}><Glyph name="archive" />History</button>
  </article>
}

function Game({ game: g, browse, selected }: { game: AdminGame; browse: Browse; selected?: string }) {
  return <article id={'admin-' + g.id} tabIndex={-1} className="adminGame">
    <header>
      <small>{g.solo ? 'Solo' : g.private ? 'Private' : 'Public'}</small>
      <span className="mpSignals" title={g.lastActiveAt === undefined ? undefined : 'Last active ' + date.format(g.lastActiveAt)}>
        <TableActivity count={g.winner ? undefined : g.online} at={g.lastActiveAt} />
      </span>
      <time dateTime={new Date(g.at).toISOString()}>Started {date.format(g.at)}</time>
    </header>
    <div className="adminMatch">
      <h3><bdi>{g.title}</bdi></h3>
      <code>{g.id}</code>
    </div>
    <div className="adminSeats">
      {(['corp', 'runner'] as const).map(side => {
        const id = side === 'corp' ? g.corpId : g.runnerId
        const name = <bdi>{id && '@'}{g[side]}</bdi>
        return <div key={side} className={side}>
          <Icon name={side} /><span>{sideName(side)}</span>
          {id && id !== selected ? <button className="bare" title="View match history" onClick={() => browse.history(id, g.id)}>{name}</button> : name}
        </div>
      })}
    </div>
    <div className="adminResult">
      <strong className={g.winner}>{g.winner === 'draw' ? 'Game drawn' : g.winner ? sideName(g.winner) + ' won' : 'In progress'}</strong>
      <span>{g.reason || 'Revision ' + g.revision}</span>
    </div>
    {g.expired ? <span>Replay expired</span> : <div className="adminActions">
      <button onClick={() => browse.open({ mode: 'replay', match: g.id }, g.id)}><Glyph name="replay" />Replay</button>
      {!g.winner && <button className="adminWatch" onClick={() => browse.open({ mode: 'live', match: g.id }, g.id)}><Glyph name="watch" />Watch live</button>}
    </div>}
  </article>
}

function Report({ report: r, browse, done }: { report: AdminReport; browse: Browse; done: () => void }) {
  const [confirm, ask] = useState(false)
  const [closing, setClosing] = useState(false)
  const [error, fail] = useState('')
  const { position: pos, page, release, version, width, height, build } = r.context
  async function close() {
    setClosing(true)
    fail('')
    try {
      await rpc('adminCloseReport', { report: r.id })
      ask(false)
      done()
    } catch (e) {
      fail((e as Error).message)
    } finally {
      setClosing(false)
    }
  }
  return <article className="adminReport" id={'admin-' + r.id} tabIndex={-1}>
    <header>
      <small>{page}</small>
      <code>{r.id}</code>
      {r.user && <button className="bare" title="View match history" onClick={() => browse.history(r.user!, r.id)}>
        <bdi>@{r.reporter}</bdi>
      </button>}
      <time>{date.format(r.created)}</time>
    </header>
    <p dir="auto">{r.description}</p>
    {pos && <div className="adminPosition">
      <Glyph name="target" />
      <span>{pos.perspective === 'omni' ? 'Both sides' : sideName(pos.perspective) + ' view'} · Branch {pos.branch} · {pos.move === undefined ? 'Step ' + pos.step : 'Move ' + pos.move}</span>
      {!pos.recorded && <span>{pos.status === 'expired' ? 'Recording expired' : 'Reported position unavailable'}</span>}
    </div>}
    <footer>
      <details>
        <summary>Details</summary>
        <div>Window {width} × {height} · {release ? 'Release ' + release : 'Local build'}</div>
        {pos && <div>Match <code>{pos.match}</code> · Revision {pos.revision} · Reported by {sideName(pos.side)}</div>}
        <div>Engine <code>{version}</code></div>
        {build && <div>Browser <code>{build}</code></div>}
      </details>
      <div className="adminActions">
        {pos?.recorded && <button onClick={() => browse.open({ mode: 'replay', match: pos.match, report: r.id }, r.id)}>
          <Glyph name="replay" />Reported move
        </button>}
        {pos && !pos.recorded && pos.status !== 'expired' && <button onClick={() => browse.open({ mode: 'replay', match: pos.match }, r.id)}>
          <Glyph name="replay" />Current replay
        </button>}
        {pos?.status === 'live' && <button onClick={() => browse.open({ mode: 'live', match: pos.match }, r.id)}>
          <Glyph name="watch" />Watch live
        </button>}
        {r.closed ? <time>Closed {date.format(r.closed)}</time> :
          <button disabled={pendingRequest(closing)} onClick={() => ask(true)}><Glyph name="check" />Close report</button>}
      </div>
    </footer>
    {confirm && <Modal label="Close report" close={() => { if (!closing) ask(false) }}>
      <h2>Close report?</h2>
      <p>Move <code>{r.id}</code> to Closed. You can still read the report there.</p>
      {error && <p role="alert">{error}</p>}
      <div className="adminActions">
        <button disabled={pendingRequest(closing)} onClick={() => ask(false)}>Cancel</button>
        <button className="primary" disabled={pendingRequest(closing)} onClick={close}>{closing ? 'Closing…' : 'Close report'}</button>
      </div>
    </Modal>}
  </article>
}
