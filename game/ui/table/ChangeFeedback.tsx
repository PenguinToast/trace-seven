import type { Language } from '../i18n/translator.ts'
import { changeDescription, changeLabel, resourceLabel } from './feedbackText.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { AccessReceipt } from './AccessCard.tsx'
import { IceCascade } from './Cascade.tsx'
import { useLayoutEffect, useRef, useState } from 'react'
import type { Face, Side, View } from '../../types.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Playback } from './Review.tsx'
import { cards } from '../../catalog.ts'
import { boardEvents } from '../../logEvents.ts'
import { namedCard, type LogPart } from '../../engine/logMessages.ts'
import { useFaceArt } from './presentation.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { cardPayouts, changeHistory, compactDeltas, destinationName, paymentReceipt, runCreditChange, seatSummary, summarizeChanges, isStatus, statusChange, type ChangeRow, type ChangeStep } from './changeSummary.ts'
import { awardMessage } from './agendaFeedback.ts'
import { pulseChanges } from './changeMotion.ts'
import { showMark } from './ServerMark.tsx'
import { showShift } from './turnShift.ts'
import { showClicks } from './clickMotion.ts'
import { showHandLimit } from './handLimitMotion.ts'
import { showSplice } from './subroutineMotion.ts'
import { identityCues } from './identityFeedback.ts'
import { showEffectRelays } from './effectRelay.ts'
import type { useTableMotion } from './motion.tsx'
import './changes.css'

export type Feedback = { history: ChangeStep[]; replayMotion?: boolean }

type Position = { scope: string; tape?: Playback['tape']; step: number; view: View }

function stepChanges(position: Position, language: Language, before?: Position & Feedback) {
  const { scope, tape, step, view } = position
  const advancing = before && before.scope === scope && before.tape === tape && step > before.step
  // A seek still explains the selected move, but only forward play animates it.
  let previous = tape ? tape.views[step - 1] : advancing ? before.view : undefined
  if (previous && tape?.perspective === 'omni' && previous.side !== view.side)
    previous = { ...previous, side: view.side }
  const { rows, targets } = summarizeChanges(previous, view)
  const cascades = view.cascades?.filter(c => c.complete)
  const mode = tape ? 'replay' : advancing ? 'live' : 'history'
  const history = changeHistory(before?.history ?? [], { step, turn: view.turn, rows, cascades, mode })
  const from = advancing && !view.winner ? previous : undefined
  const events = from ? boardEvents(from, view) : []
  const cues = from ? identityCues(from, view, events, rows, language) : []
  const tags = from && statusChange(from, view, 'tags', language.translate)
  const badPub = from && statusChange(from, view, 'badPub', language.translate)
  const pass = from && runCreditChange(from, view, events)
  return { ...position, advancing, targets, rows, cues, tags, badPub, pass, history }
}

export function useChangeFeedback(snap: Snapshot, motion: ReturnType<typeof useTableMotion>, replay?: Playback): Feedback {
  const language = useLanguage()
  const { counters, timeline: scope, origins } = motion
  const cardArt = useCardArt()
  const { brief: b, view } = snap
  const step = replay?.index ?? snap.step ?? b.revision
  const pulses = useRef(new Map<Element, Animation>())
  const stopMark = useRef<(() => void) | undefined>(undefined)
  const stopShift = useRef<(() => void) | undefined>(undefined)
  const clicks = useRef<(() => void)[]>([])
  const limits = useRef<(() => void)[]>([])
  const splices = useRef<(() => void)[]>([])
  const stopRelays = useRef<(() => void) | undefined>(undefined)
  const tape = replay?.tape
  // Commit receipts with the board. A vote or chat update at the same
  // step must neither replay a cue nor replace the previous position.
  const [frame, setFrame] = useState(() => stepChanges({ scope, tape, step, view }, language))
  if (frame.scope !== scope || frame.tape !== tape || frame.step !== step)
    setFrame(stepChanges({ scope, tape, step, view }, language, frame))
  useLayoutEffect(() => () => {
    stopMark.current?.()
    stopMark.current = undefined
  }, [scope, tape, view.active, view.turn, view.winner])
  useLayoutEffect(() => () => {
    stopShift.current?.()
    stopShift.current = undefined
  }, [scope, tape, view.active, view.turn, view.winner, !!view.run, view[view.active].clicks])
  useLayoutEffect(() => () => {
    stopRelays.current?.()
    counters.clear()
    for (const pulse of pulses.current.values()) pulse.cancel()
    pulses.current.clear()
  }, [scope, tape])
  useLayoutEffect(() => () => {
    for (const stop of clicks.current.splice(0)) stop()
  }, [scope, tape, view.active, view.turn, view.winner, view.runner.clicks, view.corp.clicks])
  useLayoutEffect(() => () => {
    for (const stop of limits.current.splice(0)) stop()
  }, [scope, tape, view.winner, view.runner.handSize, view.corp.handSize])
  useLayoutEffect(() => () => {
    for (const stop of splices.current.splice(0)) stop()
  }, [scope, tape, view.run?.ice, view.winner])
  useLayoutEffect(() => {
    const { advancing, targets, rows, cues, view, tape } = frame
    // A silent priority pass can arrive while the credit trail is in flight.
    if (!advancing || rows.length || cues.length || view.winner) {
      stopRelays.current?.()
      stopRelays.current = undefined
    }
    if (advancing) {
      if (rows.length || view.cascades?.length) for (const stop of splices.current.splice(0)) stop()
      if (!view.winner) for (const change of targets) {
        if (!change.uid || !change.subroutines) continue
        const stop = showSplice(change.uid, change.subroutines, view.run?.ice === change.uid)
        if (stop) splices.current.push(stop)
      }
      const payouts = cardPayouts(rows, view.cascades)
      counters.show(targets)
      pulseChanges(targets, rows, pulses.current, cardArt, payouts.deposits)
      if (!view.winner) for (const change of targets) {
        if (change.clicks) {
          const stop = showClicks(change.side, change.clicks)
          if (stop) clicks.current.push(stop)
        }
        if (change.handLimit) {
          const stop = showHandLimit(change.side, change.handLimit)
          if (stop) limits.current.push(stop)
        }
      }
      if (!view.winner && (cues.length || rows.length))
        stopRelays.current = showEffectRelays(frame, payouts, origins.current)
      if (targets.some(t => t.target === 'turn')) {
        const refreshed = targets.find(t => t.side === view.active && t.clicks)?.clicks?.from
        stopShift.current = showShift(view.active === view.side, refreshed)
      }
      const mark = targets.find(t => t.target === 'mark')
      if (mark?.server && !view.winner) stopMark.current = showMark(mark.server, !tape && !view.run && !view.prompt)
    } else counters.clear()
  }, [frame])
  return { history: frame.history, replayMotion: replay?.forward }
}

function Deltas({ row, compact, payment = paymentReceipt(row) }: {
  row: ChangeRow; compact?: boolean; payment?: ReturnType<typeof paymentReceipt>
}) {
  const language = useLanguage()
  const { t } = language
  const deltas = payment ? row.deltas.filter(d => d.reason !== 'paid') : row.deltas
  const shown = !compact ? deltas : payment && deltas.length
    ? [deltas.find(isStatus) ?? deltas[0]] : compactDeltas(deltas)
  return <>
    {payment && <b className="changeDelta paymentAmount" data-loss>
      −{payment.total}₡
      {!compact && <span className="paidFrom"> {t('from')} {payerList(payment, language)}</span>}
    </b>}
    {shown.map((delta, i) => (
      <b key={i} className="changeDelta" data-kind={delta.kind} data-loss={delta.amount < 0 || undefined}>
        {compact && delta.kind === 'badPub'
          ? <>{delta.amount > 0 ? '+' : '−'}{Math.abs(delta.amount)}<Glyph name="badPub" /></>
          : resourceLabel(delta, !!compact, language)}
      </b>
    ))}
    {shown.length < deltas.length && <span>…</span>}
  </>
}

function payerList({ shares }: NonNullable<ReturnType<typeof paymentReceipt>>, language: Language) {
  return shares.length === 1 ? language.translate(shares[0].message)
    : shares.map(s => language.translate(s.message) + ' ' + s.amount + '₡').join(' + ')
}

function causeCard({ labelMessage }: ChangeRow) {
  const title = labelMessage?.key === '@card' && labelMessage.args?.[0]
  return typeof title === 'string' ? namedCard(title) : undefined
}

function CompactChange({ row, only }: { row: ChangeRow; only: boolean }) {
  const language = useLanguage()
  const { t } = language
  const label = changeLabel(row, language, true)
  const payment = paymentReceipt(row)
  const sources = payment && payerList(payment, language)
  const spareLine = sources && only && !row.destination && row.deltas.every(d => d.reason === 'paid')
  return <>
    <span className="changeLine">
      <span className="changeCause" data-advance-source={row.advanceSource}
        data-credit-source={row.deltas.find(d => d.kind === 'credits' && d.amount > 0)?.sourceUid}>
        {richText(label)}
        {sources && !spareLine && <span className="paidFrom" data-split={payment.shares.length > 1 || undefined}>
          <span> · {sources}</span>
        </span>}
      </span>
      {row.destination && <span className="changeDestination" data-destination={row.destination}>
        <Glyph name={row.destination === 'removed' ? 'removed' : 'archive'} />
        <span>{t(row.destination === 'removed' ? 'Removed' : destinationName(row))}</span>
      </span>}
      <Deltas row={row} compact payment={payment} />
    </span>
    {spareLine && <span className="changeLine"><span className="changeCause paidFrom">{t('From')} {sources}</span></span>}
  </>
}

export function SeatChanges({ side, hint, changes, open }: {
  side: Side; hint?: 'card' | 'identity'; changes: Feedback; open: () => void
}) {
  const language = useLanguage()
  const { t } = language
  const { batch, rows, visible, extra } = seatSummary(changes.history, side)
  const live = batch?.mode === 'live'
  const label = t(batch?.mode === 'replay' ? 'This step' : 'Last change')
  const details = rows.map(row => changeDescription(row, language))
  const description = batch && [label, ...details].join('\n')
  return (
    <div className="seatChanges">
      <span className="sr-only" role="status">
        {live &&
          <span key={batch.step}>{t(side === 'corp' ? 'Corp' : 'Runner')} · {details.join('. ')}</span>}
      </span>
      {changes.history.length ? (
        <button className="changes" aria-haspopup="dialog" aria-label={t(side === 'corp' ? 'Corp' : 'Runner') + ' · ' + t('Recent changes')}
          data-idle={!batch || undefined} title={description && description + '\n' + t('Show recent changes')}
          aria-description={description} onClick={open}>
          {batch ? <span className="changeBatch" key={batch.step} data-animate={live || changes.replayMotion || undefined}>
            <span className="changeLabel">{label}</span>
            <span className="changeItems">
              {visible.map((row, i) => <CompactChange key={i} row={row} only={visible.length === 1} />)}
            </span>
            <span className="changeMore">{extra ? '+' + extra : <Glyph name="archive" />}</span>
          </span> : <span className="changeIdle">{t('Recent changes')} <Glyph name="chevron" /></span>}
        </button>
      ) : hint && (
        <span className="seatHint">
          {hint === 'card' ? <><span>{t('Hover over a card to read it')}</span><span>{t('Hold a card to read it')}</span></>
            : t('Select an identity for details')}
        </span>
      )}
    </div>
  )
}

function FullChange({ row, inspect }: { row: ChangeRow; inspect?: (part: LogPart) => void }) {
  const language = useLanguage()
  const { title, t } = language
  const faceArt = useFaceArt()
  const award = inspect && row.award?.points !== undefined ? row.award : undefined
  const faces = award ? [{ id: award.id, uid: award.uid ?? '' }] :
    row.revealed?.map((id, i): Face => ({ id, uid: 'reveal-' + i })) ?? row.faces
  const cause = (row.deltas.length || row.destination) && inspect ? causeCard(row) : undefined
  return <div className={'fullChange ' + row.side}>
    <small>{t(row.side === 'corp' ? 'Corp' : 'Runner')}</small>
    <div>
      {cause?.id && inspect ? (
        <button className="card-mention" aria-haspopup="dialog" aria-label={t('Inspect') + ' ' + title(cause)}
          data-preview={faceArt({ uid: '', id: cause.id, face: cause.face })} onClick={() => inspect(cause)}>
          {title(cause)}
        </button>
      ) : <span>{award ? language.translate(awardMessage(award)) : richText(changeLabel(row, language))}</span>}
      {inspect && faces?.map(f => (
        <button key={f.uid} className="card-mention" aria-haspopup="dialog"
          aria-label={t('Inspect') + ' ' + title(f)} data-preview={faceArt(f)}
          onClick={() => inspect({ kind: 'card', text: title(f), id: f.id, face: f.face })}>
          {title(f)}
        </button>
      ))}
      <Deltas row={row} />
      {row.destination && <span className="changeDestination" data-destination={row.destination}>→ {t(destinationName(row))}</span>}
    </div>
  </div>
}

export function RecentChanges({ changes, close }: { changes: Feedback; close: () => void }) {
  const { t } = useLanguage()
  const [detail, inspect] = useState<LogPart>()
  return <Modal close={close} label={t('Recent changes')}>
    <h2>{t('Recent changes')}</h2>
    <div className="changeHistory">
      {changes.history.map(({ step, turn, rows, cascades }, i) => (
        <div className="changeStep" key={step}>
          {turn !== changes.history[i - 1]?.turn && <small>{t('Turn')} {turn}{!i && ' · ' + t('Latest first')}</small>}
          {cascades?.map(c => <IceCascade key={c.seq} cascade={c} />)}
          {rows.map((row, j) => <FullChange key={j} row={row} inspect={inspect} />)}
        </div>
      ))}
    </div>
    {detail?.id && <Modal close={() => inspect(undefined)} wide>
      <Details card={cards[detail.id]} face={{ uid: '', face: detail.face }} />
    </Modal>}
  </Modal>
}

// An automatic target picker can cover both the score area and the
// award. Carry only this decision's result into that dialog.
export function ChoiceAgenda({ snap, changes }: { snap: Snapshot; changes: Feedback }) {
  const language = useLanguage()
  const { card: localize } = language
  const cardArt = useCardArt()
  const batch = changes.history[0]
  const result = batch?.mode === 'live' && batch.step === (snap.step ?? snap.brief.revision)
    ? batch.rows.findLast(r => r.award || r.blockedSteal) : undefined
  if (snap.view.priorAccess && !result?.award) return <AccessReceipt result={snap.view.priorAccess} />
  if (result?.blockedSteal) return <div className="pickHint" role="status" data-preview={cardArt(cards[result.blockedSteal].art)}>
    {richText(changeLabel(result, language))}
  </div>
  const award = result?.award
  if (!award) return null
  const card = cards[award.id]
  return <div className={'choiceAward ' + award.side} data-agenda={award.uid ?? award.id}
    data-preview={cardArt(card.art)} role="status">
    <img alt="" src={cardArt(card.art)} />
    <span>{language.translate(awardMessage(award))}</span> {localize(card).title}
  </div>
}

// Choices and results can cover the balances immediately after a payment.
export function CurrentResources({ view }: { view: View }) {
  const { t, card, label } = useLanguage()
  if (!view.resources?.length && !view.cascades?.length) return null
  const { rows } = summarizeChanges(undefined, view)
  return <div className="choiceChanges">
    {view.cascades?.map(c => {
      if (view.phase !== 'choice') return <IceCascade key={c.seq} cascade={c} />
      const i = c.rows.findIndex(row => row.status === 'resolving')
      const next = i < 0 ? undefined : c.rows.slice(i + 1).find(row => row.status === 'live')
      return <details key={c.seq} className="pickCascade">
        <summary>{view.focus?.uid === c.ice.uid ? t('Subroutine') : card(cards[c.ice.id]).title}
          {i >= 0 && !c.standalone && ' #' + (i + 1)}
          {next && <> {t('· Next')} {richText(label(next))}</>}
        </summary>
        <IceCascade cascade={c} />
      </details>
    })}
    {rows.map((row, i) => <FullChange key={i} row={row} />)}
  </div>
}
