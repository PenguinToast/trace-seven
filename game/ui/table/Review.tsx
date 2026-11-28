import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { newEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import type { Brief } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Icon } from '../shared.tsx'

type Tape = { decisions: string[]; version: string; views: View[]; perspective: string; branch: number }
function reviewLabel(tape: Tape, index: number) {
  const label = tape.decisions[index]
  if (!index || (label !== 'corp decision' && label !== 'runner decision')) return label
  // A private decision may still have visible consequences. The log is a
  // rolling window. Only show an entry added by this step, in this seat's view.
  const events = newEvents(tape.views[index - 1], tape.views[index])
  return events.findLast((entry) => !/^(corp|runner) wins ·/i.test(entry)) || label
}

type Selection = 'live' | 'final' | { tape: Tape; index: number }

export function useReview(b: Brief, markReviewed: () => void) {
  const [selection, select] = useState<Selection>('live')
  const request = useRef(0)
  // A rewind in another tab or by the other seat invalidates both the
  // displayed result and any replay download still on its way.
  useLayoutEffect(() => {
    select('live')
    return () => { request.current++ }
  }, [b.branch])
  function closeReview() {
    request.current++
    select('live')
  }
  function finalBoard() {
    request.current++
    markReviewed()
    select('final')
  }
  async function replay(perspective: string, previous = false) {
    const serial = ++request.current
    const tape = await rpc<Tape>('replay', { match: b.id, perspective })
    if (serial !== request.current || tape.branch !== b.branch) return
    markReviewed()
    select(current => {
      const last = tape.views.length - 1
      const index = typeof current === 'object'
        ? Math.min(current.index, last)
        : previous ? Math.max(0, last - 1) : 0
      return { tape, index }
    })
  }
  function seek(index: number) {
    select(current => typeof current === 'object' ? { ...current, index } : current)
  }
  const playback = typeof selection === 'object' && selection.tape.branch === b.branch ? selection : undefined
  const recorded = playback && (b.puzzle && !playback.index
    ? 'Starting position'
    : reviewLabel(playback.tape, playback.index))
  return { active: !!b.winner && selection !== 'live', recorded, playback, closeReview, finalBoard, replay, seek }
}

export type Review = ReturnType<typeof useReview>

export function ReviewControls({ b, online, review }: { b: Brief; online: boolean; review: Review }) {
  const { recorded, playback, closeReview, replay, seek } = review
  const [speed, tick] = useState(0)
  const tape = playback?.tape
  const index = playback?.index ?? 0
  useEffect(() => {
    if (!speed || !tape) return
    if (index >= tape.views.length - 1) {
      tick(0)
      return
    }
    const t = setTimeout(() => {
      if (document.querySelector('dialog[open]')) tick(0)
      else seek(index + 1)
    }, 1150 / speed)
    return () => clearTimeout(t)
  }, [tape, index, speed])
  const step = (i: number) => {
    tick(0)
    seek(i)
  }
  const offer = b.opponent?.rematch && !b.rematched ? 'Rematch offered' :
    b.opponent?.share && !b.shared ? 'Full replay offered' : undefined
  const result = (
    <button onClick={closeReview} title={offer} aria-description={offer} data-offer={offer}>Result</button>
  )
  if (!tape) return (
    <>
      {result}
      <button autoFocus disabled={!online} onClick={() => replay(b.side, true)}>Previous move</button>
    </>
  )
  return (
    <>
      {result}
      <select
        aria-label="Perspective"
        value={tape.perspective}
        onChange={(e) => { tick(0); replay(e.target.value) }}
      >
        {(b.shared ? ['corp', 'runner', 'omni'] : [b.side]).map((s) => (
          <option key={s}>{s}</option>
        ))}
      </select>
      <div className="timeline">
        <button title="Previous move" aria-label="Previous move" disabled={!index} onClick={() => step(index - 1)}>
          <Icon name="back" />
        </button>
        <button
          aria-label={speed ? 'Pause' : 'Play'}
          title={speed ? 'Pause' : 'Play'}
          onClick={() => {
            if (!speed && index === tape.views.length - 1) seek(0)
            tick(speed ? 0 : 1)
          }}
        >
          <Icon name={speed ? 'pause' : 'play'} />
        </button>
        <button
          title="Next move" aria-label="Next move"
          disabled={index === tape.views.length - 1}
          onClick={() => step(index + 1)}
        >
          <Icon name="arrow" />
        </button>
        <button title="Fast forward" aria-label="Fast forward" onClick={() => tick(speed === 2 ? 4 : 2)}>
          {speed > 1 ? speed + '×' : <Icon name="fastForward" />}
        </button>
        <input
          autoFocus
          aria-label="Decision"
          aria-valuetext={recorded}
          type="range"
          value={index}
          max={tape.views.length - 1}
          onChange={(e) => step(+e.target.value)}
        />
        <small>{index + 1}/{tape.views.length}</small>
      </div>
      <button
        onClick={() => {
          const a = document.createElement('a')
          a.download = 'netrunner-' + tape.perspective + '.json'
          a.href = URL.createObjectURL(new Blob([JSON.stringify(tape)]))
          a.click()
          setTimeout(() => URL.revokeObjectURL(a.href), 2000)
        }}
      >
        Export
      </button>
    </>
  )
}
