import { Select } from '../Select.tsx'
import { useState, useEffect, useLayoutEffect, useRef } from 'react'
import type { Brief, HistoryPoint, Rewind } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { rpc } from '../client.ts'
import { richText } from '../shared.tsx'
import { Glyph } from '../icons.tsx'

const turnName = (turn: number) => (turn ? 'Turn ' + turn : 'Setup')
const amount = (n: number) => n + (n === 1 ? ' decision' : ' decisions')
function rewindNote(b: Brief, pending: boolean, first: HistoryPoint | undefined, instant: boolean) {
  if (pending) return 'Chat stays. You both keep what you learned.'
  if (b.heist) return 'Draws, reveals, random results and Corp moves set the limit.'
  if (!b.room) return 'The AI takes its turns automatically.'
  if (b.winner) return 'Both players must agree.'
  if (!instant) return 'Ask to rewind past new information or an opponent’s move.'
  if (first) return 'Your opponent will see how far you rewound.'
  return 'Instant rewinds notify your opponent. “Ask” pauses play for approval.'
}

// Never infer a hidden action from the present board. Events come from this
// seat's historical log and can be a consequence rather than the action itself.
function decision(p: HistoryPoint, side: Side) {
  if (p.side === side) return richText(p.label)
  return p.event ? richText('Result · ' + p.event) : 'Decision hidden'
}

function Step({ p, side, tag }: { p: HistoryPoint; side: Side; tag: string }) {
  return (
    <span>
      <span className="decisionHead">
        <span>
          {turnName(p.turn)} ·{' '}
          <strong className={p.side}>
            {p.side === side ? 'You' : p.side === 'corp' ? 'Corp' : 'Runner'}
          </strong>{' '}
          · {p.phase.replaceAll('-', ' ')}
        </span>
        <b>{tag}</b>
      </span>
      <span className="decisionTitle">{decision(p, side)}</span>
    </span>
  )
}

type Props = {
  brief: Brief
  request?: Rewind
  disabled?: boolean
  updated: boolean
  rewind: (rev: number) => void
  answer: (agree: boolean) => void
}

// Remounted on a new revision so a click cannot confirm a longer rewind than
// the one shown. Counts use timeline indices, never differences between IDs.
export function RewindControls({ brief: b, request: r, disabled, updated, rewind, answer }: Props) {
  const [history, load] = useState<HistoryPoint[]>()
  const [error, report] = useState('')
  const [selected, pick] = useState(-1)
  const list = useRef<HTMLOListElement>(null)
  useEffect(() => {
    let active = true
    rpc<{ history: HistoryPoint[] }>('history', { match: b.id })
      .then((data) => {
        if (active) load(data.history)
      })
      .catch((e) => {
        if (active) report(e.message)
      })
    return () => {
      active = false
    }
  }, [b.id])
  useLayoutEffect(() => {
    const el = list.current
    if (el) el.scrollTop = el.scrollHeight
  }, [history])

  // Heist keeps the information boundary. A room can go further by agreement.
  const limit = b.heist ? history?.findLast(p => !p.free) : undefined
  const points = b.heist ? history?.filter(p => p.free) ?? [] : history ?? []
  const at = r ? points.findIndex((p) => p.rev === r.to) : selected
  const first = points[at]
  const back = points.length - at
  const keep = (history?.length ?? 0) - back
  const side = b.side
  const instant = !b.room || !!(first ?? points.at(-1))?.free
  const summary =
    at < 0 ? null : (
      <strong>
        Undo {amount(back)} · {keep ? 'Keep ' + keep : 'Back to setup'}
      </strong>
    )
  const note = (
    <p className="rewindNote">
      {limit && <><Glyph name="lock" /> </>}
      {b.winner && 'Rewinding clears this result and reopens the match. '}
      {rewindNote(b, !!r, first, instant)}
      {' '}Timing settings rewind too.
    </p>
  )

  if (r) {
    const own = r.by === side
    // The proposal itself includes the target and a public snapshot. It
    // remains actionable on reconnect even if detailed history fails to load.
    const context = at >= 0 ? r.context?.replace(/^\d+ decisions? back · /, '') : r.context
    return (
      <section className="proposal">
        <div className="proposalReview">
          <p>{!b.winner && 'Play paused · '}{own ? 'Waiting for your opponent' : 'Your approval is needed'}</p>
          {at > 0 && (
            <div className="reviewPoint">
              <Step p={points[at - 1]} side={side} tag="Last kept" />
            </div>
          )}
          <div className="reviewPoint" data-status="undo">
            <Step p={first ?? r.point} side={side} tag="Undo first" />
          </div>
          {at >= 0 && back > 1 && (
            <details>
              <summary>Show {amount(back - 1)} after this one</summary>
              <ol className="rewindList" tabIndex={0} aria-label="Later decisions to undo">
                {points.slice(at + 1).map((p) => (
                  <li key={p.rev} data-status="undo">
                    <Step p={p} side={side} tag="Undo" />
                  </li>
                ))}
              </ol>
            </details>
          )}
          {error && <p role="status">Detailed history unavailable.</p>}
        </div>
        <div className="rewindSummary">
          {summary || <strong>Undo this decision and everything after it</strong>}
          {context && <p>Board then · {context}</p>}
        </div>
        {note}
        {own ? (
          <button disabled={disabled} onClick={() => answer(false)}>
            Cancel request
          </button>
        ) : (
          <div className="rewindButtons">
            <button disabled={disabled} onClick={() => answer(false)}>
              Decline
            </button>
            <button disabled={disabled} className="primary" onClick={() => answer(true)}>
              Accept rewind
            </button>
          </div>
        )}
      </section>
    )
  }
  if (error) return <p role="alert">{error}</p>
  if (!history) return <p role="status">Loading decisions…</p>
  if (!history.length) return <p>No earlier decisions.</p>
  if (!points.length) return <>
    <p role="status">No decisions to rewind right now.</p>
    {limit && <div className="reviewPoint"><Step p={limit} side={side} tag="Locked" /></div>}
    {note}
  </>

  const mine = points.findLastIndex((p) => p.side === side)
  const turns = points.flatMap((p, i) => p.turn !== points[i - 1]?.turn ? [i] : [])
  function tag(p: HistoryPoint, i: number) {
    if (first) return i < at ? 'Keep' : i === at ? 'Undo first' : 'Undo'
    if (b.room) return p.free ? 'Instant' : 'Ask'
    return points.length - i + ' back'
  }
  function jump(i: number) {
    pick(i)
    const el = list.current?.children[i]
    el?.querySelector('input')?.focus({ preventScroll: true })
    el?.scrollIntoView({ block: 'center' })
  }
  return (
    <>
      <p role="status">
        {updated && !first && 'The board changed. '}
        {points.length === 1 ? 'Select the decision to undo.' : 'Pick the first decision to undo. Newest at the bottom.'}
      </p>
      {points.length > 1 && (
        <div className="historyNav">
          {turns.length > 1 ? (
            <Select
              value=""
              aria-label="Jump to the first decision of a turn"
              onChange={(e) => jump(+e.target.value)}
            >
              <option value="" disabled>
                Jump to turn
              </option>
              {turns.map((i) => (
                <option key={i} value={i}>
                  {turnName(points[i].turn)}
                </option>
              ))}
            </Select>
          ) : mine !== 0 && <button onClick={() => jump(0)}>First decision</button>}
          {mine >= 0 && <button onClick={() => jump(mine)}>My last decision</button>}
        </div>
      )}
      <ol className="rewindList" ref={list} role="radiogroup" aria-label="First decision to undo">
        {points.map((p, i) => (
          <li role="presentation" key={p.rev} data-instant={!!b.room && !first && p.free || undefined}>
            <label className="rewindStep" data-status={first && i >= at ? 'undo' : 'keep'}>
              <input
                type="radio"
                name="rewind"
                checked={i === at}
                tabIndex={i === (first ? at : points.length - 1) ? 0 : -1}
                onChange={() => pick(i)}
              />
              <Step p={p} side={side} tag={tag(p, i)} />
            </label>
          </li>
        ))}
      </ol>
      <div className="rewindSummary" aria-live="polite" aria-atomic="true">
        {summary || <strong>{amount(points.length)}{b.heist && ' available'}</strong>}
        {first && (
          <p>
            {turnName(first.turn)} · Resume before{' '}
            {first.side === side ? richText('“' + first.label + '”') : 'your opponent’s decision'}
          </p>
        )}
      </div>
      {note}
      <div className="rewindButtons">
        <button className="primary" disabled={!first || disabled} onClick={() => rewind(first.rev)}>
          {instant ? 'Rewind now' : 'Request rewind'}
        </button>
      </div>
    </>
  )
}
