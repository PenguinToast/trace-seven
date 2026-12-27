import { pending as pendingRequest, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Select } from '../Select.tsx'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { canOfferResult, canViewReplay, rival, type Brief, type Tape } from '../../protocol.ts'
import type { MatchTotals } from '../../engine/matchStats.ts'
import { rpc } from '../client.ts'
import { useReplayRefresh } from '../ReleaseNotes.tsx'
import { boardEvents } from '../../logEvents.ts'
import { duration, usePlaybackRate } from '../animationSpeed.ts'
import { playingBoardMotion } from './motionLifecycle.ts'
import { Glyph } from '../icons.tsx'
import type { ReplayStart, Route } from '../routeUrl.ts'
import type { References } from './boardReferences.ts'
import { LessonContent } from './LessonText.tsx'
import { ShareReplay } from './ShareReplay.tsx'
import { sideName } from '../playerName.ts'
import { replayParts, replayMoves, ReplayBreak, ReplayMoves } from './ReplayMoves.tsx'
import type { ReplayFile } from './replayFile.ts'
import { fetchReplay } from './replayExport.tsx'
import { Perspectives } from './Perspectives.tsx'
import type { TimelinePosition } from './useCreditZoom.ts'
import { matchStats } from './matchStats.ts'
import './review.css'

// Only consecutive steps share a motion timeline. Scrubs, even one notch
// forward, restore a position and cancel flights from the abandoned one.
export type Playback = ReplayFile & { index: number; segment: number; forward: boolean; solution?: boolean; retryView?: Tape['perspective'] }
type Selection = 'live' | 'final' | Playback
type ReturnSpot = { scroll: number; action: 'move' | 'board' | 'replay' }

// Totals and Economy can arrive in either order. Clearing either read on
// rewind or puzzle dismissal also invalidates its outstanding reply.
function useResultRead<T>(fetch: () => Promise<T>) {
  const [result, set] = useState<{ value?: T; error?: Error; pending?: Promise<T> }>()
  function load() {
    const pending = fetch()
    set({ pending })
    pending.then(
      value => set(current => current?.pending === pending ? { value } : current),
      error => set(current => current?.pending === pending ? { error } : current),
    )
  }
  return { value: result?.value, pending: result?.pending, set, status: { idle: !result, error: result?.error, load } }
}

function usePlayback(b: Brief, initial: Selection) {
  const [selection, select] = useState(initial)
  const [near, flip] = useState(b.side)
  const [speed, setSpeed] = useState(1)
  function seek(index: number, advance = false) {
    select(current => {
      if (typeof current !== 'object' || !current.tape.views[index]) return current
      const forward = advance && index === current.index + 1
      return { ...current, retryView: undefined, index, forward, segment: forward ? current.segment : current.segment + 1 }
    })
  }
  const playback = typeof selection === 'object' && selection.tape.branch === b.branch ? selection : undefined
  const tape = playback?.tape
  const view = playback?.tape.views[playback.index]
  const shown = useMemo(() => tape?.perspective === 'omni' && view && view.side !== near
    ? { ...view, side: near } : view, [tape, view, near])
  const moves = useMemo(() => tape ? replayMoves(tape, b.puzzle ? b.side : undefined) : [], [tape, b.puzzle, b.side])
  usePlaybackRate(playback ? speed : 1)
  return { selection, select, player: { playback, shown, moves, seek, near, flip, speed, setSpeed } }
}

export function useFileReview(b: Brief, file: ReplayFile, closeReview: () => void, route: Route) {
  const move = route.page === 'shared' ? route.move :
    route.page === 'admin' ? route.adminTable?.move ?? file.reportedMove : undefined
  const index = Math.min(file.bookmark ?? move ?? 0, file.tape.views.length - 1)
  const { player } = usePlayback(b, { ...file, index, segment: 0, forward: false })
  return { ...player, loading: false, active: true, closeReview, replay: undefined, source: route.page }
}

export function useReview(b: Brief, markReviewed: () => void, start: ReplayStart | undefined,
  navigate: (replay?: ReplayStart, replace?: boolean) => void, report: (message: string) => void) {
  const { player, selection, select } = usePlayback(b, 'live')
  const [loading, load] = useState(!!start && !!b.winner)
  const request = useRef(0)
  const offerRefresh = useReplayRefresh()
  const recording = useResultRead(() => fetchReplay(b, b.side, { stats: true }))
  const counts = useResultRead(() => rpc<MatchTotals>('matchTotals', { match: b.id, branch: b.branch }))
  const [puzzleStats, showPuzzleStats] = useState(false)
  const file = recording.value
  const recorded = useMemo(() => file && matchStats(file.tape, file.opponentClicks), [file])
  const totals = b.totals ?? counts.value ?? recorded
  const expandable = !!(b.chapter || b.lesson || b.runId === 'lessons' || (b.heist && b.heist.job !== 'hq'))
  const [tab, selectTab] = useState<'Totals' | 'Economy' | undefined>(expandable ? undefined : 'Totals')
  const [position, choose] = useState<TimelinePosition>()
  const returnSpot = useRef<ReturnSpot>(undefined)
  function closeStats() {
    recording.set(undefined)
    counts.set(undefined)
    showPuzzleStats(false)
    selectTab(expandable ? undefined : 'Totals')
    choose(undefined)
    returnSpot.current = undefined
  }
  useLayoutEffect(closeStats, [b.id, b.branch, b.side, b.winner])

  // An in-flight recording also supplies totals. Older servers always
  // need the seat's recording when there are no saved counts.
  const missingCounts = tab === 'Totals' && !totals && b.totalsPending && !recording.pending ? counts.status : undefined
  const needed = tab && (tab === 'Economy' || !totals) ? missingCounts ?? recording.status : undefined
  const loadStats = !loading && needed?.idle ? needed.load : undefined
  // A rewind or browser navigation invalidates the result and any download
  // in flight. A replay URL never grants access to the requested perspective.
  useLayoutEffect(() => {
    select('live')
    load(!!start && !!b.winner)
    if (start && !b.winner) navigate(undefined, true)
    return () => { request.current++ }
  }, [start, b.branch])
  // Invalidate the previous view before paint, but let navigation enqueue
  // watch before a replay link starts reading the recording.
  useEffect(() => {
    if (start && b.winner) void fetchView(start.perspective ?? b.side, start)
  }, [start, b.branch])
  function closeReview() {
    if (start) navigate()
    else select('live')
  }
  function demonstrate(file: ReplayFile) {
    // A solution has its own timeline. Changing the live branch while it
    // plays invalidates this view just as it would a personal recording.
    select({ ...file, tape: { ...file.tape, branch: b.branch }, solution: true, index: 0, segment: 0, forward: false })
  }
  function finalBoard() {
    markReviewed()
    select('final')
  }
  function replay(perspective: Tape['perspective'], previous = false) {
    if (!start) navigate({ move: 0, perspective, fromEnd: previous ? 1 : undefined })
    else void fetchView(perspective)
  }
  async function fetchView(perspective: Tape['perspective'], entry?: ReplayStart) {
    const serial = ++request.current
    load(true)
    try {
      // The player can enter replay while the result is still downloading.
      const own = perspective === b.side
      const cached = own && !entry?.legacy ? file ?? (recording.pending && await recording.pending) : undefined
      if (serial !== request.current) return
      // If the player opens playback first, get both seats' click counts
      // along with the timeline so returning to Totals needs no second scan.
      const needsClicks = own && b.totalsPending && !totals
      const { tape, gzip, bookmark, opponentClicks } = cached && cached.tape.branch === b.branch && cached.tape.perspective === perspective
        ? cached : await fetchReplay(b, perspective, { legacyMove: entry?.legacy ? entry.move : undefined, stats: needsClicks || undefined })
      if (serial !== request.current) return
      if (!cached && own && (b.totals || b.totalsPending)) recording.set({ value: { tape, gzip, opponentClicks } })
      markReviewed()
      if (perspective !== 'omni') player.flip(perspective)
      select(current => {
        const last = tape.views.length - 1
        const index = entry?.fromEnd !== undefined ? Math.max(0, last - entry.fromEnd)
          : Math.min(last, bookmark ?? entry?.move ?? (typeof current === 'object' ? current.index : 0))
        return { tape, gzip, index, segment: serial, forward: false }
      })
    } catch (error) {
      if (serial !== request.current) return
      // Keep the requested bookmark so Refresh opens it with the new reader.
      if (offerRefresh(error)) {
        if (!entry) select(current => typeof current === 'object' ? { ...current, retryView: perspective } : current)
        return
      }
      report((error as Error).message)
      if (entry) navigate(undefined, true)
    } finally {
      if (serial === request.current) load(false)
    }
  }
  return { ...player, active: !!player.playback?.solution || (!!b.winner && selection !== 'live'),
    loading, closeReview, finalBoard, demonstrate, replay, source: 'table' as const,
    file, totals, agendas: recorded?.agendas, recording: recording.status, missingCounts, loadStats,
    puzzleStats, openStats: () => showPuzzleStats(true), closeStats, expandable, tab, selectTab, position, choose, returnSpot,
    replayStat: (move?: number) => navigate({ move: move ?? 0, fromEnd: move === undefined ? 0 : undefined, perspective: b.side }) }
}

export type MatchReview = ReturnType<typeof useReview>
export type Review = MatchReview | ReturnType<typeof useFileReview>

export function ReviewControls({ b, online, review, log, references }: {
  b: Brief; online: boolean; review: Review; log: () => void; references: References
}) {
  const language = useLanguage()
  const { t: tr, text } = language
  const { playback, moves, closeReview, loading, seek, near, flip, speed, setSpeed } = review
  const solution = playback?.solution
  const replay = solution ? undefined : review.replay
  const [playing, play] = useState(!!solution)
  const [browse, showMoves] = useState(false)
  const last = moves.length - 1
  const markers = useMemo(() => moves.filter(m => m.score), [moves])
  const index = playback?.index ?? 0
  useEffect(() => {
    if (!playing) return
    if (index === last) return play(false)
    // Let longer effects (including an event landing after its reveal)
    // finish. Ignore decorative loops and bound the wait for interrupted
    // effects. Pause and manual navigation never wait for an animation.
    const start = performance.now()
    const deadline = start + duration(1700) + 260
    // The public group has a CSS reading interval before any flight.
    // Allow up to one full six-card read and exit per confirmed page.
    const pool = () => document.querySelector<HTMLElement>('.publicPool[data-exit-pages]')
    const pages = Number(pool()?.dataset.exitPages ?? 0)
    const poolDeadline = start + pages * (duration(2600) + 260)
    // Leave time to read the damage source and losses after the cards land.
    const views = playback?.tape.views
    const hit = playback?.forward && views && boardEvents(views[index - 1], views[index]).some(e => e.kind === 'damage')
    const hold = hit ? duration(1100) + 550 / speed : 1150 / speed
    let timer = setTimeout(next, hold)
    function next() {
      if (document.hidden || document.querySelector('dialog[open]')) return play(false)
      const now = performance.now()
      if ((now < poolDeadline && pool()) || (now < deadline && playingBoardMotion())) {
        timer = setTimeout(next, 65)
      } else seek(index + 1, true)
    }
    return () => clearTimeout(timer)
  }, [playing, moves, index, speed])
  function step(i: number, advance = false) { play(false); seek(i, advance) }
  function toggle() {
    if (!playing && index === last) seek(0)
    play(!playing)
  }
  useEffect(() => {
    if (!playback) return
    function key(e: KeyboardEvent) {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || document.querySelector('dialog[open]')) return
      const el = e.target as HTMLElement
      if (el.closest('select, textarea, input:not([type=range]), [contenteditable]')) return
      if (e.key === ' ' && !el.closest('button, a') && !e.repeat) toggle()
      else if (e.key === 'ArrowLeft') step(index - 1)
      else if (e.key === 'ArrowRight') step(index + 1, true)
      else if (e.key === 'Home') step(0)
      else if (e.key === 'End') step(last)
      else return
      e.preventDefault()
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [playback, playing])
  const offer = !canOfferResult(b) ? undefined : b.opponent?.rematch && !b.rematched ? 'Rematch offered' :
    b.opponent?.share && !b.shared && !b.grantedView ? 'Full replay offered' : undefined
  const result = <button onClick={closeReview} title={offer && tr(offer)} aria-description={offer && tr(offer)} data-offer={offer}>
    {solution ? tr('Back to puzzle') : 'returnSpot' in review && review.returnSpot.current?.action === 'move' ? tr('Back to result') :
      replay ? tr('Result') : review.source === 'admin' ? tr('Admin') : review.source === 'shared' ? tr('Home') : tr('Close file')}
  </button>
  const events = <button aria-label={tr("Match log")} title={tr("Match log")} aria-haspopup="dialog" onClick={() => {
    play(false)
    log()
  }}><Glyph name="log" /></button>
  if (!playback) return <div className="scrub" role="group" aria-label={tr("Final board")}>
    <div className="reviewTools">
      {result}
      <button autoFocus disabled={pendingRequest(!online || loading)} onClick={() => replay?.(b.side, true)}>
        {loading ? tr('Loading…') : tr('Previous move')}
      </button>
      {events}
    </div>
  </div>
  const { tape } = playback
  const reported = review.source === 'admin' ? playback.reportedMove : undefined
  const viewTitle = review.source === 'admin' ? 'Admin view' : review.source === 'shared' ? 'Shared perspective' : 'Perspective saved in this file'
  const move = moves[index]
  const caption = replayParts(move, language)
  const group = language.translate(move.groupMessage)
  const actor = move.actor && tr(sideName(move.actor))
  const header = actor ? group + ' · ' + actor : group
  const both = tape.perspective === 'omni'
  const perspective = tape.perspective === 'omni' ? tr('Both sides') : tr('{0} view', { 0: tr(sideName(tape.perspective)) })
  const playbackLabel = playing ? tr('Pause') : language.phrase('Play', 'Play recording')
  return <div className="scrub" role="group" aria-label={tr("Match review")}>
    <div className="replayCaption">
      <small className={move.actor}>{solution ? tr('Solution') : group}{actor && <span>{actor}</span>}</small>
      {replay && <ShareReplay game={b} move={index} view={tape.perspective} legacy={!tape.moves}
        disabled={pendingRequest(!online || loading)} pause={() => play(false)} />}
      {reported !== undefined && <button className="reportJump" aria-label={tr("Jump to reported move")}
        title={tr('Jump to reported move') + ' · ' + reported} onClick={() => step(reported)}><Glyph name="bug" /></button>}
      <button className="bare" aria-haspopup="dialog" aria-label={tr("Browse moves")} onClick={() => {
        play(false)
        showMoves(true)
      }}>{tr('Moves')} <Glyph name="chevron" /></button>
    </div>
    <div className="replayMove" key={index} aria-live="polite">
      {move.receipt ? <ReplayBreak receipt={move.receipt} references={references} /> :
        <LessonContent references={references}>{caption}</LessonContent>}
    </div>
    <div className="replayTrack">
      <div aria-hidden="true">
        <span style={{ width: 100 * index / (last || 1) + '%' }} />
        {markers.map(m => <i key={m.index} className={m.score} style={{ left: 100 * m.index / last + '%' }} />)}
        {reported !== undefined && <i className="reportMarker" style={{ left: 100 * reported / (last || 1) + '%' }} />}
      </div>
      <input autoFocus aria-label={tr("Replay move")} aria-valuetext={tr('{range} of {total}', { range: index, total: last }) + ', ' + header + ', ' + text(caption.map(part => part.text).join(''))}
        title={tr("Seek · Marks show agenda point changes")} type="range" value={index} max={last} onChange={e => step(+e.target.value)} />
    </div>
    <div className="replayTransport">
      <Select aria-label={tr("Playback speed")} title={tr("Playback speed")} value={speed} onChange={e => setSpeed(+e.target.value)}>
        {[0.5, 1, 2, 4].map(s => <option key={s} value={s}>{s}×</option>)}
      </Select>
      <button className="bare" title={tr("Previous move (←)")} aria-label={tr("Previous move")} disabled={visibleLimit(!index, 'position')}
        onClick={() => step(index - 1)}><Glyph name="back" /></button>
      <button className="playMove" aria-label={playbackLabel}
        title={!playing && index === last ? tr('Play from start') : playbackLabel}
        disabled={pendingRequest(loading) || visibleLimit(!last, 'position')} onClick={toggle}>
        <Glyph name={playing ? 'pause' : index === last ? 'replay' : 'play'} />
      </button>
      <button className="bare" title={tr("Next move (→)")} aria-label={tr("Next move")} disabled={visibleLimit(index === last, 'position')}
        onClick={() => step(index + 1, true)}><Glyph name="arrow" /></button>
      <span>{index}/{last}</span>
    </div>
    <div className="reviewTools">
      {result}
      {solution ? <span /> : !replay ? <span title={tr(viewTitle)}>{perspective}</span>
        : canViewReplay(b, rival(b.side)) ? <Perspectives value={tape.perspective} bothSides={b.shared} disabled={pendingRequest(!online || loading)}
        choose={view => { play(false); replay(view) }} />
        : <span title={b.heist ? tr('Prep replays keep the Corp’s defenses hidden.') : tr('Your opponent hasn’t shared their view.')}><Glyph name="lock" /> {perspective}</span>}
      {both && <button title={tr("Flip board")} aria-label={tr("Flip board")} onClick={() => { seek(index); flip(rival(near)) }}><Glyph name="swap" /></button>}
      {events}
    </div>
    {browse && <ReplayMoves moves={moves} index={index} seek={step} file={playback} close={() => showMoves(false)} />}
  </div>
}
