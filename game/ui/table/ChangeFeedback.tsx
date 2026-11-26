import { useLayoutEffect, useRef, useState } from 'react'
import type { Side, View } from '../../types.ts'
import type { Snapshot } from '../../protocol.ts'
import type { LogReplay } from './matchLog.tsx'
import { cards } from '../../catalog.ts'
import { namedCard, type LogPart } from './logText.ts'
import { faceArt } from './presentation.ts'
import { Details, Modal, text } from '../shared.tsx'
import { compactDeltas, describeChange, signedResource, seatSummary, summarizeChanges, type ChangeRow, type ChangeStep } from './changeSummary.ts'
import { pulseChanges } from './changeMotion.ts'
import './changes.css'

export type Feedback = { history: ChangeStep[]; live?: number }

export function useChangeFeedback(snap: Snapshot, replay?: LogReplay) {
  const { brief: b, view } = snap
  const scope = [b.id, b.branch, view.side].join('/')
  const step = snap.step ?? b.revision
  const last = useRef<{ step: number; view: View } | undefined>(undefined)
  const pulses = useRef(new Map<Element, Animation>())
  const [feedback, setFeedback] = useState<Feedback>({ history: [] })
  const tape = replay?.views
  useLayoutEffect(() => {
    last.current = undefined
    return () => {
      for (const pulse of pulses.current.values()) pulse.cancel()
      pulses.current.clear()
    }
  }, [scope, tape])
  useLayoutEffect(() => {
    const before = last.current
    if (!replay && before?.step === step) return
    last.current = { step, view }
    const live = !replay && before && step > before.step
    const previous = replay ? replay.views[replay.index - 1] : live ? before.view : undefined
    const { rows, targets } = summarizeChanges(previous, view)
    if (live) pulseChanges(targets, rows, pulses.current)
    if (live && !rows.length) return
    const batch = rows.length ? [{ step: replay?.index ?? step, turn: view.turn, rows }] : []
    setFeedback(old => live ? { history: batch.concat(old.history.slice(0, 19)), live: step } : { history: batch })
  }, [scope, step, tape, replay?.index, view])
  return feedback
}

function Deltas({ row, compact }: { row: ChangeRow; compact?: boolean }) {
  const shown = compact ? compactDeltas(row) : row.deltas
  return <>
    {shown.map((delta, i) => (
      <b key={i} className="changeDelta" data-kind={delta.kind} data-loss={delta.amount < 0 || undefined}>
        {signedResource(delta, compact)}
      </b>
    ))}
    {shown.length < row.deltas.length && <span>…</span>}
  </>
}

export function SeatChanges({ side, changes, open }: { side: Side; changes: Feedback; open: () => void }) {
  const { visible, extra } = seatSummary(changes.history, side)
  return (
    <div className="seatChanges">
      <span className="sr-only" role="status">
        {changes.live !== undefined && changes.live === visible[0]?.step &&
          <span key={changes.live}>{side} · {changes.history[0].rows.filter(r => r.side === side).map(describeChange).join('. ')}</span>}
      </span>
      {!!visible.length && (
        <button className="changes" aria-haspopup="dialog" aria-label={side + ' recent changes'}
          title={visible.map(r => describeChange(r.row)).join('\n') + '\nShow recent changes'}
          aria-description={visible.map(r => describeChange(r.row)).join('. ')} onClick={open}>
          {visible.map(({ step, index, row }, i) => (
            <span className="changeLine" key={step + '-' + index}
              data-fresh={changes.live === step || undefined} data-prior={step !== visible[0].step || undefined}>
              <span className="changeCause">{text(row.label)}</span>
              <Deltas row={row} compact />
              {i === visible.length - 1 && <span className="changeMore">{extra ? '+' + extra : '›'}</span>}
            </span>
          ))}
        </button>
      )}
    </div>
  )
}

function FullChange({ row, inspect }: { row: ChangeRow; inspect?: (part: LogPart) => void }) {
  const cause = row.deltas.length && inspect ? namedCard(row.label) : undefined
  return <div className={'fullChange ' + row.side}>
    <small>{row.side}</small>
    <div>
      {cause?.id && inspect ? (
        <button className="card-mention" aria-haspopup="dialog" aria-label={'Inspect ' + cause.text}
          data-preview={faceArt({ uid: '', id: cause.id, face: cause.face })} onClick={() => inspect(cause)}>
          {cause.text}
        </button>
      ) : <span>{text(row.label)}</span>}
      <Deltas row={row} />
    </div>
  </div>
}

export function RecentChanges({ changes, close }: { changes: Feedback; close: () => void }) {
  const [detail, inspect] = useState<LogPart>()
  return <Modal close={close} label="Recent changes">
    <h2>Recent changes</h2>
    <div className="changeHistory">
      {changes.history.map(({ step, turn, rows }, i) => (
        <div className="changeStep" key={step}>
          {turn !== changes.history[i - 1]?.turn && <small>Turn {turn}{!i && ' · Latest first'}</small>}
          {rows.map((row, j) => <FullChange key={j} row={row} inspect={inspect} />)}
        </div>
      ))}
    </div>
    {detail?.id && <Modal close={() => inspect(undefined)} wide>
      <Details card={cards[detail.id]} face={{ uid: '', face: detail.face }} />
    </Modal>}
  </Modal>
}

// Choices and results can cover the balances immediately after a payment.
export function CurrentResources({ view }: { view: View }) {
  if (!view.resources?.length) return null
  const { rows } = summarizeChanges(undefined, view)
  return <div className="choiceChanges">
    {rows.map((row, i) => <FullChange key={i} row={row} />)}
  </div>
}
