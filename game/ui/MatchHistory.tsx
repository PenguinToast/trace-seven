import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../catalog.ts'
import { difficulty, playerName, replayExpired, retiredChapter, rival, type Brief } from '../protocol.ts'
import { getChapter } from '../story/index.ts'
import type { Side } from '../types.ts'
import { identityName } from './cards/names.ts'
import { Glyph } from './icons.tsx'
import { matchTitle, type ArchivePosition, type Navigation } from './navigation.ts'
import { sideName } from './playerName.ts'
import { ExportReplay } from './table/replayExport.tsx'
import { normalize } from './workshop/search.ts'
import './matchHistory.css'

const batch = 30
const date = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' })
const time = new Intl.DateTimeFormat(undefined, { timeStyle: 'short' })

function summary(game: Brief) {
  const lesson = game.runId === 'lessons'
  const chapter = !lesson && game.chapter && !retiredChapter(game) ? getChapter(game.chapter, game.storyFlags) : undefined
  const mode = game.room ? 'Multiplayer · ' + game.title
    : lesson ? 'Lesson · ' + matchTitle(game)
    : game.chapter ? 'Chapter ' + game.chapter + ' · ' + matchTitle(game)
    : 'Skirmish'
  const opponent = game.opponent ? playerName(game.opponent)
    : lesson ? 'Opponent' : chapter?.opponent ?? difficulty[game.level ?? 0]
  const status = !game.winner ? 'In progress' : game.winner === game.side ? 'Victory' : 'Defeat'
  const detail = game.winner ? game.reason?.split(' · ')[0]
    : !game.score ? undefined : game.score.turn ? 'Turn ' + game.score.turn : 'Opening hands'
  const identities = Object.values(game.identities ?? {}).map(id => cards[id]?.title)
  const search = normalize([mode, chapter && 'campaign', opponent, game.side, status, detail, ...identities].join(' '))
  return { game, mode, opponent, status, detail, search }
}

function Seat({ g, side, name }: { g: Brief; side: Side; name: string }) {
  const card = cards[g.identities?.[side] ?? '']
  return <div className={'recordSeat ' + side}>
    <span className="recordArt">
      {card ? <img loading="lazy" src={card.art} alt="" /> : <Glyph name={side} />}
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

export function MatchHistory({ nav, online, onImport }: {
  nav: Navigation
  online: boolean
  onImport: (file: File, archive: ArchivePosition) => Promise<void>
}) {
  const { route: { archive }, games } = nav
  const [query, find] = useState(archive?.query ?? '')
  const [status, filter] = useState(archive?.status ?? 0)
  const [count, expand] = useState(archive?.count ?? batch)
  const [exporting, exportGame] = useState<Brief>()
  const records = useMemo(() => games.map(summary), [games])
  const terms = normalize(query).split(' ')
  const hits = records.filter(r => terms.every(t => r.search.includes(t)))
  const views = [hits, hits.filter(r => !r.game.winner), hits.filter(r => r.game.winner)]
  const rows = views[status]
  useLayoutEffect(() => {
    if (archive) window.scrollTo(0, archive.top)
  }, [archive])
  function position() {
    return { status, query, count, top: window.scrollY }
  }
  function search(value: string) {
    find(value)
    expand(batch)
  }
  return <main className="matchArchive">
    <header className="archiveHeading">
      <h1>Match history</h1>
      <p>Replays expire 90 days after a match ends. Results stay in your history. Imported files open locally.</p>
      <ImportButton open={file => onImport(file, position())} />
    </header>
    {exporting && <ExportReplay game={exporting} close={() => exportGame(undefined)} />}
    {!games.length ? <div className="archiveEmpty">
      {online ? <>
        <p>No matches saved yet.</p>
        <button onClick={() => nav.open('learn')}>Learn to play</button>
        <button onClick={() => nav.go('practice')}>Play a skirmish</button>
      </> : <p>Connecting to your saved games…</p>}
    </div> : <>
      <div className="archiveTools">
        <div role="group" aria-label="Match status">
          {['All', 'In progress', 'Finished'].map((s, i) =>
            <button key={s} aria-pressed={status === i} onClick={() => { filter(i); expand(batch) }}>
              {s} <span>{views[i].length}</span>
            </button>
          )}
        </div>
        <div className="ws-search">
          <Glyph name="search" />
          <input type="search" aria-label="Find matches" placeholder="Identity, opponent or mode"
            value={query} onChange={e => search(e.target.value)} />
          {query && <button aria-label="Clear search" onClick={() => search('')}><Glyph name="close" /></button>}
        </div>
      </div>
      {!rows.length && <div className="archiveEmpty" role="status">
        <p>No matching games.</p>
        <button onClick={() => { filter(0); search('') }}>Show all matches</button>
      </div>}
      {rows.slice(0, count).map(({ game: g, mode, opponent, status, detail }) => {
        const expired = replayExpired(g)
        const until = g.replayExpiresAt
        const deadline = until ? 'Expires ' + date.format(until) + ' · ' + time.format(until) : undefined
        return <article className="matchRecord" key={g.id}>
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
            <button className="recordOpen" disabled={!online} onClick={() => nav.historyMatch(g.id, 'board', position())}>
              {g.winner ? 'Result' : <><Glyph name="play" /> Resume</>}
            </button>
            {g.winner && <>
              <button disabled={!online} title={deadline} onClick={() => nav.historyMatch(g.id, 'replay', position())}>
                <Glyph name="replay" /> Replay
              </button>
              <button disabled={!online} aria-haspopup="dialog" aria-label="Export replay"
                title="Export replay" onClick={() => exportGame(g)}>
                <Glyph name="download" />
              </button>
              {until !== undefined && until - Date.now() < 14 * 86_400_000 && (
                <span className="recordDeadline">Replay expires {date.format(until)}</span>
              )}
            </>}
          </footer>}
        </article>
      })}
      {count < rows.length && (
        <button className="archiveMore" onClick={() => expand(count + batch)}>Show more matches</button>
      )}
    </>}
  </main>
}
