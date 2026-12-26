import { decisionPrompt } from './prompts.ts'
import { cardLabel } from '../cards/names.ts'
import { lossVisibility } from './cardLoss.ts'
import { publicPileBatches, type PublicPileBatch } from './publicPileBatches.ts'
import { asideBatch } from './asideAccess.ts'
import { useLiveLog, type LogStart } from './useLiveLog.ts'
import { projectStep } from './logHistory.ts'
import type { Language } from '../i18n/translator.ts'
import { changeDescription, changeLabel, paymentText, receiptFaces, resourceLabel } from './feedbackText.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { AccessReceipt } from './AccessCard.tsx'
import { IceCascade } from './Cascade.tsx'
import { IceStats } from './Subroutines.tsx'
import { Fragment, useLayoutEffect, useRef, useState } from 'react'
import type { Face, View } from '../../types.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Playback } from './Review.tsx'
import { cards } from '../../catalog.ts'
import { boardEvents, logWindow } from '../../logEvents.ts'
import type { IncomingLog } from './recapEntries.ts'
import { namedCard, type LogPart, type StructuredLog } from '../../engine/logMessages.ts'
import { richText } from '../shared.tsx'
import { LogAmount, LogProse, LogText } from './LogTextParts.tsx'
import { english } from '../../engine/messages.ts'
import { CostBreakdown, PrivateCost } from './LogCost.tsx'
import { cardPayouts, changeHistory, hasDetails, destinationName, runCreditChange, statusChange, subroutineReceipt, summarizeChanges, type ChangeRow, type ChangeStep } from './changeSummary.ts'
import { awardMessage } from './agendaFeedback.ts'
import { preparePulses, pulseChanges } from './changeMotion.ts'
import { showMark } from './ServerMark.tsx'
import { showShift } from './turnShift.ts'
import { prepareClicks } from './clickMotion.ts'
import { showHandLimit } from './handLimitMotion.ts'
import { showSplice } from './subroutineMotion.ts'
import { identityCues } from './identityFeedback.ts'
import { showEffectRelays } from './effectRelay.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import './changes.css'

type Announcement = { step: number; rows: ChangeRow[]; discards: string[] }
type Observed = {
  history: ChangeStep[]
  incoming?: IncomingLog[]
  announcement?: Announcement
  matPool?: { step: number; batches: PublicPileBatch[]; play: boolean }
}
export type Feedback = Pick<Observed, 'incoming' | 'announcement'> & { latest?: ChangeStep; liveStep?: ChangeStep; log: ReturnType<typeof useLiveLog>; pools?: PublicPileBatch[] }

type Position = { scope: string; tape?: Playback['tape']; step: number; view: View; recordedAt?: number }

function stepChanges(position: Position, language: Language, before?: Position & Observed & { start?: LogStart; added: StructuredLog[] }) {
  const { scope, tape, step, view } = position
  const advancing = before && before.scope === scope && before.tape === tape && step > before.step
  // A seek still explains the selected move, but only forward play animates it.
  const mode = tape ? 'replay' : advancing ? 'live' : 'history'
  const { batch, previous, targets, lines, incoming } = projectStep(
    tape ? tape.views[step - 1] : advancing ? before.view : undefined, view, step, mode,
    !!tape || !!before && step === before.step + 1, position.recordedAt,
  )
  const { rows } = batch
  const history = changeHistory(before?.history ?? [], batch)
  const from = advancing && !view.winner ? previous : undefined
  const events = advancing && previous ? boardEvents(previous, view) : []
  const pools = from && events.length ? publicPileBatches(events, view) : undefined
  const cues = from ? identityCues(from, view, events, rows, language) : []
  const tags = from && statusChange(from, view, 'tags', language.translate)
  const badPub = from && statusChange(from, view, 'badPub', language.translate)
  const pass = from && runCreditChange(from, view, events)
  const follow = advancing && step === before.step + 1
  // Let the other seat finish reading through a quick install and shuffle.
  // Only the mat persists. A new chooser must never inherit the old group.
  let matPool = from && follow && !decisionPrompt(view) && !view.traceBid && before.matPool &&
    events.every(e => e.kind === 'install' || e.kind === 'shuffle' || e.kind === 'remove' || e.kind === 'resolve')
    ? before.matPool : undefined
  // An automatic single access already has the real face and controls.
  // Keep the receipt in pools so it doesn't launch a second zone flight.
  const direct = view.phase === 'access' && view.focus?.otherZone === 'aside' && asideBatch(view)
  const display = direct ? pools?.filter(b =>
    !(b.events.includes(direct.event) && b.ids.length === 1 && b.ids[0] === view.focus?.id)) : pools
  if (display?.length) {
    const play = events.findLast(e => e.kind === 'play')
    const source = display[0].source
    // Append confirmed losses without restarting or truncating the offer.
    matPool = matPool?.batches.at(-1)?.destination === 'aside' && display.every(b => b.fromAside)
      ? { ...matPool, batches: [...matPool.batches, ...display] }
      : { step, batches: display, play: !!play && (play.id !== source?.id || play.uid !== source.uid) }
  }
  // Freeze the history request at the join point. Later snapshots append
  // locally even while the first request is in flight. A gap starts over.
  const start = tape ? undefined : follow ? before.start : { step, lines: logWindow(view) }
  const added = !tape && follow ? before.added.concat(lines) : []
  const liveStep = !tape && follow ? batch : undefined
  // A discard can offer an install before its log caption arrives. Speak
  // those public titles with the transfer, even if it has no caption yet.
  const discards = events.flatMap(e => e.kind === 'transfer' && e.id ? [e.id] : [])
  const announcement = mode !== 'live' ? undefined
    : rows.length || discards.length ? { step, rows, discards } : before?.announcement
  return { ...position, start, added, liveStep, incoming, advancing, targets, rows, cues, tags, badPub, pass, history, announcement, pools, matPool }
}

export function useStepChanges(snap: Snapshot, scope: string, step: number, replay?: Playback) {
  const language = useLanguage()
  const view = snap.view
  const tape = replay?.tape
  const recordedAt = tape ? tape.recordedAt?.[step] ?? undefined : snap.recordedAt
  // Commit receipts with the board. A vote or chat update at the same
  // step must neither replay a cue nor replace the previous position.
  const [frame, setFrame] = useState(() => stepChanges({ scope, tape, step, view, recordedAt }, language))
  if (frame.scope !== scope || frame.tape !== tape || frame.step !== step)
    setFrame(stepChanges({ scope, tape, step, view, recordedAt }, language, frame))
  return frame
}

export function useChangeFeedback({ snap, review, editor, boundary }: TableProps, { motion, popup, covered }: TableControls): Feedback {
  const replay = review?.playback
  const { counters, timeline: scope, origins } = motion
  const cardArt = useCardArt()
  const { view } = snap
  const { frame } = motion
  const tape = replay?.tape
  const pulses = useRef(new Map<Element, Animation>())
  const stopMark = useRef<(() => void) | undefined>(undefined)
  const stopShift = useRef<(() => void) | undefined>(undefined)
  const clicks = useRef<(() => void)[]>([])
  const limits = useRef<(() => void)[]>([])
  const splices = useRef<(() => void)[]>([])
  const stopRelays = useRef<(() => void) | undefined>(undefined)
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
    // The live finale covers the board. Keep its receipts and announcement,
    // but don't measure, pulse and repaint the controls underneath it.
    if (advancing && !(boundary?.animate && boundary.finale)) {
      if (rows.length || view.cascades?.length) for (const stop of splices.current.splice(0)) stop()
      if (!view.winner) for (const change of targets) {
        if (!change.uid || !change.subroutines) continue
        const stop = showSplice(change.uid, change.subroutines, view.run?.ice === change.uid)
        if (stop) splices.current.push(stop)
      }
      const payouts = cardPayouts(rows, view.cascades)
      // Check visibility before counters add layers. Once the counters
      // are in place the remaining surfaces can pulse without a reflow.
      const batch = preparePulses(targets, rows, pulses.current)
      const clocks = view.winner ? [] : targets.map(t => t.clicks && prepareClicks(t.side, t.clicks))
      if (batch) counters.show(batch.targets, view.corp.discard)
      else counters.clear()
      // The mat and opponent fan finish measuring after synchronous
      // refits. Add decorative layers after those reads, before paint.
      let stale = false
      queueMicrotask(() => {
        if (stale) return
        pulseChanges(batch, cardArt, payouts.deposits, snap.cardAnimations?.corp)
        for (const start of clocks) {
          const stop = start?.()
          if (stop) clicks.current.push(stop)
        }
      })
      if (!view.winner) for (const change of targets) {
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
      if (mark?.server && !view.winner) stopMark.current = showMark(mark.server, !tape && !view.run && !decisionPrompt(view))
      return () => { stale = true }
    } else counters.clear()
  }, [frame])
  // The result covers the live board. Final board resumes at this same
  // join point, while playback supplies its own history from the tape.
  const log = useLiveLog(snap, popup === 'log', covered ? undefined : frame.start, frame.added, frame.history, editor?.log)
  return { latest: frame.history.find(hasDetails), incoming: frame.incoming, liveStep: frame.liveStep, announcement: frame.announcement, log, pools: frame.pools }
}

export type ReceiptLink = (part: LogPart, key?: string) => React.ReactNode

function Deltas({ row, concise, link }: {
  row: ChangeRow; concise?: boolean; link?: ReceiptLink
}) {
  const language = useLanguage()
  const payment = paymentText(row, language)
  const deltas = payment ? row.deltas.filter(d => d.reason !== 'paid') : row.deltas
  const render = (text: string) => link ? <LogProse text={text} /> : richText(text)
  return <>
    {payment && <b className="changeDelta paymentAmount" data-loss>
      {render(payment.amount)}
      <span className="paidFrom"> {language.t('from')} {payment.sources.map(({ name, message, price }, i) => {
        const part = causeCard({ labelMessage: message })
        return <Fragment key={i}>{i > 0 && ' + '}{link && part?.id ? link(part) : name}{render(price)}</Fragment>
      })}</span>
    </b>}
    {deltas.map((delta, i) => (
      <b key={i} className="changeDelta" data-kind={delta.kind} data-loss={delta.amount < 0 || undefined}>
        {link && (delta.kind === 'tags' || delta.kind === 'badPub')
          ? <LogAmount icon={delta.kind} unit={delta.kind === 'tags' ? 'tag' : 'bad publicity'}
              amount={(delta.amount < 0 ? '−' : '+') + Math.abs(delta.amount)}
              words={resourceLabel(delta, !!concise, language)} />
          : render(resourceLabel(delta, !!concise, language))}
      </b>
    ))}
  </>
}

function causeCard({ labelMessage }: Pick<ChangeRow, 'labelMessage'>) {
  const title = labelMessage?.key === '@card' && labelMessage.args?.[0]
  return typeof title === 'string' ? namedCard(title) : undefined
}

export function ChangeAnnouncement({ changes }: { changes: Feedback }) {
  const language = useLanguage()
  const latest = changes.announcement
  const descriptions = latest?.rows.map(row =>
    language.t(row.side === 'corp' ? 'Corp' : 'Runner') + ' · ' + changeDescription(row, language) +
    (row.archiveFacedown === undefined ? '' : ' · ' + language.t('From R&D to Archives') + ' · ' +
      language.translate(lossVisibility(row.archiveFacedown)))) ?? []
  if (latest?.discards.length) {
    const titles = language.list(latest.discards.map(id => cardLabel(language.card(cards[id]).title)))
    descriptions.unshift(language.t('From Grip to Heap') + ' · ' + titles)
  }
  return <span className="changeAnnouncement" role="status">
    {latest && <span key={latest.step}>{descriptions.join('. ')}</span>}
  </span>
}

export function FullChange({ row, link, inline, mentioned }: {
  row: ChangeRow; link?: ReceiptLink; inline?: boolean; mentioned?: LogPart[]
}) {
  const language = useLanguage()
  const { t } = language
  const award = link && row.award?.points !== undefined ? row.award : undefined
  const message = award ? awardMessage(award) : (inline && row.inlineMessage) || row.logMessage?.message || row.labelMessage
  const faces = link && receiptFaces(row)
  if (link && row.price) return <CostBreakdown price={row.price} link={link} />
  if (link && faces && row.privateCost && message) return <PrivateCost heading={message} faces={faces} link={link} />
  const cause = (row.deltas.length || row.destination) && link ? causeCard(row) : undefined
  const captioned = inline && (row.drawAt !== undefined || (cause?.id && mentioned?.some(p => p.id === cause.id)))
  return <div className={'fullChange ' + row.side}>
    <small>{t(row.side === 'corp' ? 'Corp' : 'Runner')}</small>
    <div>
      {captioned ? null : cause?.id && link ? link(cause)
        : link && message
          ? <span><LogText parts={language.parts(message)} source={english(message)} link={link} /></span>
          : link ? <span><LogProse text={changeLabel(row, language)} source={row.label} /></span>
          : <span>{richText(changeLabel(row, language))}</span>}
      {link && faces?.map(f => link({ kind: 'card', text: language.title(f), id: f.id, face: f.face }, f.uid))}
      <Deltas row={row} concise={inline} link={link} />
      {row.destination && <span className="changeDestination" data-destination={row.destination}>→ {link
        ? <LogProse text={t(destinationName(row))} source={destinationName(row)} />
        : t(destinationName(row))}</span>}
    </div>
  </div>
}

// An automatic target picker can cover both the score area and the
// award. Carry only this decision's result into that dialog.
export function ChoiceAgenda({ snap, result }: { snap: Snapshot; result?: ChangeRow }) {
  const language = useLanguage()
  const { card: localize } = language
  const cardArt = useCardArt()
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
    <span>{language.translate(awardMessage(award))}</span> {cardLabel(localize(card).title)}
  </div>
}

// Choices and results can cover the balances immediately after a payment.
export function CurrentResources({ view, ice, inspect }: { view: View; ice?: Face; inspect?: (f: Face) => void }) {
  const { t, card, label } = useLanguage()
  if (!view.resources?.length && !view.cascades?.length) return null
  const { rows } = summarizeChanges(undefined, view)
  const receipt = view.phase === 'choice' && subroutineReceipt(view, rows)
  return <div className="choiceChanges">
    {view.cascades?.map(c => {
      if (view.phase !== 'choice') return <IceCascade key={c.seq} cascade={c} />
      const i = c.rows.findIndex(row => row.status === 'resolving')
      const next = i < 0 ? undefined : c.rows.slice(i + 1).find(row => row.status === 'live')
      const current = ice?.uid === c.ice.uid ? ice : undefined
      return <details key={c.seq} className="pickCascade">
        <summary>{view.focus?.uid === c.ice.uid ? t('Subroutine') : cardLabel(card(cards[c.ice.id]).title)}
          {i >= 0 && !c.standalone && ' #' + (i + 1)}
          {receipt && <> · {t(receipt.side === 'corp' ? 'Corp' : 'Runner')} <Deltas row={receipt} concise /></>}
          {next && <> {t('· Next')} {richText(label(next))}</>}
        </summary>
        {current && <div className="pickIce"><IceStats ice={current} /></div>}
        <IceCascade cascade={c} inspect={current && inspect ? () => inspect(current) : undefined} />
      </details>
    })}
    {!receipt && rows.map((row, i) => <FullChange key={i} row={row} />)}
  </div>
}
