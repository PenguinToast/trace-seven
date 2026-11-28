import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { rival, type Brief, type ReplayResponse, type Tape } from '../../protocol.ts'
import { boardEvents } from '../../logEvents.ts'
import { rpc } from '../client.ts'
import { boardAnimations, duration, usePlaybackRate } from '../animationSpeed.ts'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { text } from '../shared.tsx'
import { replayMoves, ReplayMoves } from './ReplayMoves.tsx'
import { openReplay, type ReplayFile } from './replayFile.ts'
import './review.css'

// Only consecutive steps share a motion timeline. Scrubs, even one notch
// forward, restore a position and cancel flights from the abandoned one.
type Selection = 'live' | 'final' | (ReplayFile & { index: number; segment: number; forward: boolean })

export function useReview(b: Brief, markReviewed: () => void, direct: boolean, report: (message: string) => void) {
  const [selection, select] = useState<Selection>('live')
  const [loading, load] = useState(direct && !!b.winner)
  const [near, flip] = useState(b.side)
  const [speed, setSpeed] = useState(1)
  const request = useRef(0)
  // A rewind invalidates the result and any download in flight.
  useLayoutEffect(() => {
    closeReview()
    return () => { request.current++ }
  }, [b.branch])
  useLayoutEffect(() => {
    if (direct && b.winner) replay(b.side)
  }, [direct])
  function closeReview() {
    request.current++
    load(false)
    select('live')
  }
  function finalBoard() {
    closeReview()
    markReviewed()
    select('final')
  }
  async function replay(perspective: Tape['perspective'], previous = false) {
    const serial = ++request.current
    load(true)
    try {
      const compression = typeof DecompressionStream === 'function' ? 'gzip' : undefined
      const response = await rpc<ReplayResponse>('replay', { match: b.id, perspective, compression })
      if (serial !== request.current) return
      const { tape, gzip } = await openReplay(response)
      if (serial !== request.current || tape.branch !== b.branch) return
      markReviewed()
      if (perspective !== 'omni') flip(perspective)
      select(current => {
        const last = tape.views.length - 1
        const index = typeof current === 'object'
          ? Math.min(current.index, last)
          : previous ? Math.max(0, last - 1) : 0
        return { tape, gzip, index, segment: serial, forward: false }
      })
    } catch (error) {
      if (serial === request.current) report((error as Error).message)
    } finally {
      if (serial === request.current) load(false)
    }
  }
  function seek(index: number, advance = false) {
    select(current => {
      if (typeof current !== 'object' || !current.tape.views[index]) return current
      const forward = advance && index === current.index + 1
      return { ...current, index, forward, segment: forward ? current.segment : current.segment + 1 }
    })
  }
  const playback = typeof selection === 'object' && selection.tape.branch === b.branch ? selection : undefined
  const tape = playback?.tape
  const view = playback?.tape.views[playback.index]
  const shown = useMemo(() => tape?.perspective === 'omni' && view && view.side !== near
    ? { ...view, side: near } : view, [tape, view, near])
  const moves = useMemo(() => tape ? replayMoves(tape, !!b.puzzle) : [], [tape, b.puzzle])
  usePlaybackRate(playback ? speed : 1)
  return { active: !!b.winner && selection !== 'live', loading, playback, shown, moves, closeReview, finalBoard, replay, seek, near, flip, speed, setSpeed }
}

export type Review = ReturnType<typeof useReview>

export function ReviewControls({ b, online, review, log, prose }: {
  b: Brief; online: boolean; review: Review; log: () => void; prose: (label: string) => ReactNode
}) {
  const { playback, moves, closeReview, loading, replay, seek, near, flip, speed, setSpeed } = review
  const [playing, play] = useState(false)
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
    const deadline = performance.now() + duration(1700) + 260
    // Damage uses CSS for the cards lost from the grip. Leave time to
    // see where they land and read the source before clearing the cue.
    const views = playback?.tape.views
    const hit = playback?.forward && views && boardEvents(views[index - 1], views[index]).some(e => e.kind === 'damage')
    const hold = hit ? duration(1100) + 550 / speed : 1150 / speed
    let timer = setTimeout(next, hold)
    function next() {
      if (document.hidden || document.querySelector('dialog[open]')) return play(false)
      if (performance.now() < deadline && boardAnimations().some(a => a.playState === 'running')) {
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
  const offer = b.opponent?.rematch && !b.rematched ? 'Rematch offered' :
    b.opponent?.share && !b.shared ? 'Full replay offered' : undefined
  const result = <button onClick={closeReview} title={offer} aria-description={offer} data-offer={offer}>Result</button>
  const events = <button aria-label="Match log" title="Match log" aria-haspopup="dialog" onClick={() => {
    play(false)
    log()
  }}><Glyph name="log" /></button>
  if (!playback) return <div className="scrub" role="group" aria-label="Final board">
    <div className="reviewTools">
      {result}
      <button autoFocus disabled={!online || loading} onClick={() => replay(b.side, true)}>
        {loading ? 'Loading…' : 'Previous move'}
      </button>
      {events}
    </div>
  </div>
  const { tape } = playback
  const move = moves[index]
  const header = move.group + (move.actor ? ' · ' + sideName(move.actor) : '')
  const both = tape.perspective === 'omni'
  return <div className="scrub" role="group" aria-label="Match review">
    <div className="replayCaption">
      <small className={move.actor}>{header}</small>
      <button className="bare" aria-haspopup="dialog" aria-label="Browse moves" onClick={() => {
        play(false)
        showMoves(true)
      }}>Moves <Glyph name="chevron" /></button>
    </div>
    <div className="replayMove" key={index} aria-live="polite">{prose(move.label)}</div>
    <div className="replayTrack">
      <div aria-hidden="true">
        <span style={{ width: 100 * index / (last || 1) + '%' }} />
        {markers.map(m => <i key={m.index} className={m.score} style={{ left: 100 * m.index / last + '%' }} />)}
      </div>
      <input autoFocus aria-label="Replay move" aria-valuetext={index + ' of ' + last + ', ' + header + ', ' + text(move.label)}
        title="Seek · Marks show agenda points gained" type="range" value={index} max={last} onChange={e => step(+e.target.value)} />
    </div>
    <div className="replayTransport">
      <select aria-label="Playback speed" value={speed} onChange={e => setSpeed(+e.target.value)}>
        {[0.5, 1, 2, 4].map(s => <option key={s} value={s}>{s}×</option>)}
      </select>
      <button className="bare" title="Previous move (←)" aria-label="Previous move" disabled={!index}
        onClick={() => step(index - 1)}><Glyph name="back" /></button>
      <button className="playMove" aria-label={playing ? 'Pause' : 'Play'}
        title={playing ? 'Pause' : index === last ? 'Play from start' : 'Play'}
        disabled={!last || loading} onClick={toggle}>
        <Glyph name={playing ? 'pause' : index === last ? 'replay' : 'play'} />
      </button>
      <button className="bare" title="Next move (→)" aria-label="Next move" disabled={index === last}
        onClick={() => step(index + 1, true)}><Glyph name="arrow" /></button>
      <span>{index}/{last}</span>
    </div>
    <div className="reviewTools">
      {result}
      {b.shared ? <select aria-label="Perspective" value={tape.perspective} disabled={!online || loading}
        onChange={e => { play(false); replay(e.target.value as Tape['perspective']) }}>
        <option value="corp">Corp view</option>
        <option value="runner">Runner view</option>
        <option value="omni">Both sides</option>
      </select> : <span title="Both players must agree to share other views"><Glyph name="lock" /> {sideName(b.side)} view</span>}
      {both && <button title="Flip board" aria-label="Flip board" onClick={() => flip(rival(near))}><Glyph name="swap" /></button>}
      {events}
    </div>
    {browse && <ReplayMoves moves={moves} index={index} seek={step} file={playback} close={() => showMoves(false)} />}
  </div>
}
