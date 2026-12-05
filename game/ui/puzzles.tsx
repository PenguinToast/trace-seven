import { useEffect, useLayoutEffect, useMemo, useRef, useState, type Ref } from 'react'
import { cards } from '../catalog.ts'
import { winCondition } from '../outcomes.ts'
import type { Brief, ReplayResponse, Snapshot } from '../protocol.ts'
import { puzzles } from '../puzzles/index.ts'
import { puzzleDecks } from '../puzzles/setup.ts'
import type { Puzzle } from '../puzzles/types.ts'
import { PuzzleHand } from './art/PuzzleHand.tsx'
import { SceneFrame } from './art/SceneFrame.tsx'
import { homeArt } from './art/sources.ts'
import { useCardArt } from './cards/artwork.ts'
import { cardMentions } from './cards/cardMentions.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { rpc } from './client.ts'
import { Glyph, Icon } from './icons.tsx'
import { clampPage, Pagination } from './Pagination.tsx'
import { sideName } from './playerName.ts'
import {
  allPuzzles, dailyThree, dayMs, goals, levels, matchingPuzzles, puzzlePageSize, puzzleProgress, statuses, utcDay,
  type Filters, type PuzzleVisit,
} from './puzzleLibrary.ts'
import { Select } from './Select.tsx'
import { Details, Modal, two } from './shared.tsx'
import { openReplay, type ReplayFile } from './table/replayFile.ts'
import './puzzles.css'

const date = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC' })
export function usePuzzleDay(active = true) {
  const [day, change] = useState(() => utcDay())
  useEffect(() => {
    if (!active) return
    const refresh = () => change(utcDay())
    const timer = setTimeout(refresh, (day + 1) * dayMs - Date.now() + 50)
    document.addEventListener('visibilitychange', refresh)
    return () => {
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', refresh)
    }
  }, [day, active])
  return day
}

function Level({ p }: { p: Puzzle }) {
  return <span className="puzzleLevel">
    <span aria-hidden="true">{[1, 2, 3, 4].map(n => <i key={n} data-lit={n <= p.difficulty} />)}</span>
    {levels[p.difficulty - 1]}
  </span>
}

export function PuzzleLibrary({ games, play, offline, visit }: {
  games: Brief[]
  visit?: PuzzleVisit
  play: (id: string, visit: PuzzleVisit) => void
  offline: boolean
}) {
  const cardArt = useCardArt()
  const day = usePuzzleDay()
  const daily = dailyThree(day)
  const [filters, filter] = useState(visit?.filters ?? allPuzzles)
  const [requested, request] = useState(visit?.page ?? 0)
  const progress = puzzleProgress(games, day)
  const entries = matchingPuzzles(filters, progress)
  const page = clampPage(requested, entries.length, puzzlePageSize)
  const start = page * puzzlePageSize
  const filtered = Object.values(filters).some(Boolean)
  const total = puzzles.filter(p => progress.done.has(p.id)).length
  const count = daily.filter(p => progress.today.has(p.id)).length
  const browse = useRef<HTMLElement>(null)
  const opener = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (!offline && requested !== page) request(page)
  }, [offline, requested, page])
  function set(next: Filters) {
    filter(next)
    request(0)
  }
  function select(next: number) {
    request(next)
    requestAnimationFrame(() => {
      const summary = browse.current?.querySelector<HTMLButtonElement>('.pageSummary')
      summary?.focus({ preventScroll: true })
      summary?.scrollIntoView({ block: 'start' })
    })
  }
  const controls = <Pagination label="Puzzle pages" total={entries.length} page={page}
    size={puzzlePageSize} select={select} />
  // If solving the puzzle removes it from the filtered list, the next
  // entry takes its place. At the end, use the last remaining entry.
  const slot = visit?.daily === undefined ? visit?.slot : undefined
  const index = typeof slot === 'number' ? Math.min(slot, entries.length - 1) : undefined
  function open(p: Puzzle, slot: number | 'shuffle', daily?: number) {
    play(p.id, { filters, page, top: browse.current?.scrollTop || window.scrollY, daily, slot })
  }
  function shuffle() {
    const unsolved = entries.filter(p => !progress.done.has(p.id))
    const pool = unsolved.length ? unsolved : entries
    open(pool[Math.floor(Math.random() * pool.length)], 'shuffle')
  }
  // The parent resets page scroll on navigation. Restore the library once
  // the player's progress has arrived and the filtered list has its height.
  const restored = useRef(false)
  useEffect(() => {
    if (!visit || offline || restored.current) return
    const frame = requestAnimationFrame(() => {
      const list = browse.current
      if (list && list.scrollHeight > list.clientHeight) list.scrollTop = visit.top
      else window.scrollTo(0, visit.top)
      // Rotation can change the number of columns while the board is open.
      opener.current?.focus({ preventScroll: true })
      opener.current?.scrollIntoView({ block: 'nearest' })
      restored.current = true
    })
    return () => cancelAnimationFrame(frame)
  }, [visit, offline])
  return <main className="puzzleLibrary">
    <header>
      <div className="puzzleLead">
        <div className="puzzleScene">
          <SceneFrame src={homeArt.puzzles.painting} preview={homeArt.puzzles.tile}><PuzzleHand /></SceneFrame>
        </div>
        <h1>Puzzles</h1>
        <p>One turn. Unlimited retries.</p>
        <div className="puzzleTotal">
          <span><b>{total}</b> / {puzzles.length} solved</span>
          <span aria-hidden="true"><i style={{ transform: 'scaleX(' + total / puzzles.length + ')' }} /></span>
        </div>
      </div>
      <section className="puzzleDaily" aria-label="Daily three">
        <header>
          <h2>Daily three</h2>
          <small>{date.format(day * dayMs)} UTC</small>
          <strong>{count === 3 ? <><Glyph name="check" /> Complete</> : count + ' / 3'}</strong>
        </header>
        {daily.map((p, i) => {
          const done = progress.today.has(p.id)
          return <button key={p.id} className={p.side} disabled={offline} onClick={() => open(p, i, day)}
            ref={visit?.daily !== undefined && visit.slot === i ? opener : undefined}>
            <span className="dailyNode" data-done={done} aria-label={done ? 'Solved today' : undefined}>
              {done ? <Glyph name="check" /> : two(i + 1)}
            </span>
            <Icon name={p.side} /><span className="puzzleSideName">{sideName(p.side)}</span>
            <strong>{p.title}</strong>
            <Level p={p} />
            <Glyph name="chevron" />
          </button>
        })}
      </section>
    </header>
    <section ref={browse} className="puzzleBrowse" aria-label="Puzzle library">
      <div className="puzzleTools">
        <ChoiceGroup value={filters.side} role="group" aria-label="Puzzle side">
          {(['', 'runner', 'corp'] as const).map(side => {
            const group = side ? puzzles.filter(p => p.side === side) : puzzles
            return <button key={side} className={side} aria-pressed={filters.side === side}
              onClick={() => set({ ...filters, side })}>
              {side && <Glyph name={side} />}{side ? sideName(side) : 'All'}
              <span>{side ? group.filter(p => progress.done.has(p.id)).length + '/' : ''}{group.length}</span>
            </button>
          })}
        </ChoiceGroup>
        <div className="puzzleFind">
          <Glyph name="search" />
          <input type="search" aria-label="Find a puzzle or card" placeholder="Puzzle or card name"
            value={filters.query} onChange={e => set({ ...filters, query: e.target.value })} />
        </div>
        <div className="puzzleFilters">
          <Select aria-label="Difficulty" value={filters.level} onChange={e => set({ ...filters, level: +e.target.value })}>
            <option value={0}>All levels</option>
            {levels.map((level, i) => <option key={level} value={i + 1}>{level}</option>)}
          </Select>
          <Select aria-label="Goal" value={filters.goal} onChange={e => set({ ...filters, goal: e.target.value as Filters['goal'] })}>
            <option value="">All goals</option>
            {Object.entries(goals).map(([kind, label]) => <option key={kind} value={kind}>{label}</option>)}
          </Select>
          <Select aria-label="Progress" value={filters.status} onChange={e => set({ ...filters, status: e.target.value as Filters['status'] })}>
            <option value="">Progress</option>
            {Object.entries(statuses).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </Select>
        </div>
        <button className="puzzleShuffle" onClick={shuffle} disabled={offline || !entries.length}
          ref={slot === 'shuffle' && entries.length ? opener : undefined}
          title="Play a random puzzle from this list, preferring unsolved ones" aria-label="Surprise me"><Glyph name="shuffle" /><span>Surprise me</span></button>
      </div>
      {filtered && <div className="puzzleCount">
        <span role="status">{entries.length === 1 ? '1 puzzle' : entries.length + ' puzzles'}</span>
        <button className="bare" onClick={() => set(allPuzzles)} ref={slot !== undefined && !entries.length ? opener : undefined}>
          Clear filters <Glyph name="close" />
        </button>
      </div>}
      {!entries.length && <p className="puzzleEmpty">No puzzles match. Try a different card or clear the filters.</p>}
      {controls}
      <div className="puzzleGrid" key={[filters.side, filters.level, filters.goal, filters.status].join('/')}>
        {entries.slice(start, start + puzzlePageSize).map((p, offset) => {
          // A visit stores the position in the entire filtered library.
          const i = start + offset
          const status = progress.status(p)
          return <button className={'puzzleEntry ' + p.side} key={p.id} onClick={() => open(p, i)} disabled={offline}
            ref={index === i ? opener : undefined}>
            <span className="puzzleArt"><img alt="" loading="lazy" src={cardArt(cards[p.art].art)} /></span>
            <span className="puzzleCopy">
              <span className="puzzleMeta">
                <span><Glyph name={p.side} /> {sideName(p.side)}</span>
                <Level p={p} />
              </span>
              <strong>{p.title}</strong>
              <span>{p.goal}</span>
              <span className="puzzleCost"><span><Glyph name="click" /> {p.clicks} {p.clicks === 1 ? 'click' : 'clicks'}</span>
                {status !== 'new' && <b>{status === 'solved' ? <Glyph name="check" /> : null}
                  {status === 'live' ? 'Resume' : statuses[status]}</b>}
                <Glyph name="arrow" />
              </span>
            </span>
          </button>
        })}
      </div>
      {controls}
      {games.some(g => g.puzzle && g.guestExpiresAt) && <p className="puzzleExpiry">Guest attempts and solves expire 30 days after the last move.</p>}
    </section>
  </main>
}

export type PuzzleControls = {
  position: Puzzle
  next?: () => void
  library: () => void
  review: () => void
  demonstrate: (file: ReplayFile) => void
  hintsButton: Ref<HTMLButtonElement>
  revealed: number
  reveal: (step: number) => void
  daily?: { index: number; count: number; previous: boolean }
  complete: boolean
}

export function PuzzleDesk({ puzzle, snap, disabled, press, log }: {
  puzzle: PuzzleControls
  snap: Snapshot
  disabled: boolean
  log: () => void
  press: (key: string) => void
}) {
  const { position: p, library, next, review, daily, revealed, reveal } = puzzle
  const { brief: b, view } = snap
  const [open, setOpen] = useState(false)
  const [loading, load] = useState(false)
  const [error, report] = useState('')
  const request = useRef(0)
  const notes = useRef<HTMLDivElement>(null)
  const alert = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => { alert.current?.scrollIntoView({ block: 'nearest' }) }, [error])
  useLayoutEffect(() => {
    if (!open || !revealed) return
    const latest = notes.current?.querySelector('li:last-child') ?? notes.current?.lastElementChild
    latest?.scrollIntoView({ block: 'nearest' })
  }, [open, revealed])
  useEffect(() => () => { request.current++ }, [])
  function close() {
    request.current++
    setOpen(false)
    load(false)
    report('')
  }
  async function demonstrate() {
    const serial = ++request.current
    load(true)
    report('')
    try {
      const compression = typeof DecompressionStream === 'function' ? 'gzip' : undefined
      const file = await openReplay(await rpc<ReplayResponse>('puzzleSolution', { match: b.id, compression }))
      if (serial === request.current) puzzle.demonstrate(file)
    } catch (e) {
      if (serial === request.current) {
        load(false)
        report((e as Error).message)
      }
    }
  }
  const [info, inspect] = useState('')
  const mention = useMemo(() => {
    const { corp, runner } = puzzleDecks(p)
    return cardMentions(Object.keys({ ...corp.cards, ...runner.cards }), inspect)
  }, [p])
  const won = b.winner === b.side
  const steps = p.solution
  const shown = won ? steps.length : Math.max(0, revealed - p.hints.length)
  const condition = winCondition(view)
  const fail = condition === 'turnEnded' ? 'Turn ended'
    : condition === 'flatline' ? 'Flatlined' : 'Goal missed'
  const restart = () => {
    reveal(0)
    press('reset-puzzle')
  }
  return (
    <section className={'puzzleDesk' + (b.winner ? ' finished' : '')} data-solved={won && !daily?.previous || undefined} aria-label="Puzzle goal">
      <div className="puzzleScope"><Icon name="puzzles" /> {daily ? 'Daily three · ' + daily.index + ' of 3' : b.winner ? p.title : 'This turn'}</div>
      {b.winner && (
        <div className="puzzleResult">
          <h2 role="status">{daily?.previous ? 'Solved before today' : won
            ? <><Glyph name="check" /> {daily?.count === 3 ? 'Daily three complete' : 'Puzzle solved'}</> : fail}</h2>
          <button className="bare compactLog" aria-label="Match log" title="Match log" aria-haspopup="dialog" onClick={log}>
            <Icon name="log" />
          </button>
        </div>
      )}
      <strong>{mention(p.goal)}</strong>
      {daily?.previous ? <p>Restart to solve it again for today’s three. Your library credit stays.</p>
        : won ? <p>{mention(p.insight)}</p> : !b.winner && (
        <p className="puzzleIntel"><small>Starting position</small>{mention(p.intel)}</p>
      )}
      <div className="puzzleActions">
        <button ref={puzzle.hintsButton} aria-haspopup="dialog" onClick={() => setOpen(true)}>
          {won ? 'Solution' : <><span className="compactIntel">Intel &amp; </span>Hints</>}
        </button>
        <button disabled={disabled || !snap.undo} onClick={() => press('undo')}>Step back</button>
        <button disabled={disabled || !snap.undo} onClick={restart} className={b.winner && (!won || daily?.previous) ? 'primary' : ''}>Restart</button>
      </div>
      {b.winner && (
        <div className="puzzleAfter">
          {won && !daily?.previous && next && <button className="primary" disabled={disabled} onClick={next}>{daily ? 'Next daily puzzle' : 'Next puzzle'} <Icon name="arrow" /></button>}
          <button disabled={disabled} onClick={review}>Review moves</button>
          <button onClick={library}>{won && puzzle.complete ? 'All puzzles solved' : 'All puzzles'}</button>
        </div>
      )}
      {info && (
        <Modal close={() => inspect('')} wide label={cards[info].title}>
          <Details card={cards[info]} />
        </Modal>
      )}
      {open && (
        <Modal label={p.title} close={close}>
          <div className={'puzzleNotes ' + p.side}>
            <small>{daily && 'Daily three · ' + daily.index + '/3 · '}{p.side} · {levels[p.difficulty - 1]}</small>
            <h2>{p.title}</h2>
            <strong>{mention(p.goal)}</strong>
            <p><small>Starting position</small>{mention(p.intel)}</p>
            <div ref={notes} aria-live="polite">
              {shown > 0 ? (
                <section key="solution">
                  <small>One solution</small>
                  {steps.length === 1 ? <p>{mention(steps[0])}</p> :
                    <ol>{steps.slice(0, shown).map((step, i) => <li key={i}>{mention(step)}</li>)}</ol>}
                </section>
              ) : p.hints.slice(0, revealed).map((h, i) => (
                <section key={i}><small>Hint {i + 1}</small><p>{mention(h)}</p></section>
              ))}
            </div>
            {shown < steps.length && (
              <div className="puzzleActions">
                {revealed < p.hints.length ? <button onClick={() => reveal(revealed + 1)}>Show hint {revealed + 1}</button>
                  : steps.length > 1 && <button onClick={() => reveal(revealed + 1)}>
                    Show step {shown + 1} of {steps.length}
                  </button>}
                {(!shown || shown + 1 < steps.length) &&
                  <button onClick={() => reveal(p.hints.length + steps.length)}>Reveal solution</button>}
              </div>
            )}
            <div className="puzzleActions puzzleWatch">
              <button onClick={demonstrate} disabled={loading}><Glyph name="play" /> {loading ? 'Loading…' : 'Watch solution'}</button>
              <button onClick={close}>Back to board</button>
            </div>
            {error && <p ref={alert} role="alert">{error}</p>}
          </div>
        </Modal>
      )}
    </section>
  )
}
