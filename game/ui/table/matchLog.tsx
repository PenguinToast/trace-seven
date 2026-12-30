import { canonicalSpelling, cardLabel } from '../cards/names.ts'
import { duration } from '../animationSpeed.ts'
import { feedMotion, followPanel } from './panelMotion.ts'
import { puzzleTurn } from '../../puzzles/types.ts'
import { puzzleTurnMessage } from '../../puzzles/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Select } from '../Select.tsx'
import { useState, useEffect, useLayoutEffect, useMemo, useRef, useCallback, memo } from 'react'
import { cards } from '../../catalog.ts'
import { raid, type Heist } from '../../heist/model.ts'
import { boardRaid, formerSystemTitles, prizeId, systemId } from '../../heist/physical.ts'
import { control } from '../../heist/systems.ts'
import { displayLog, type MessagePart } from '../i18n/log.ts'
import type { StructuredLog, LogEvent, LogPart } from '../../engine/logMessages.ts'
import { collectLog, replayLogTail } from '../../logEvents.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Playback } from './Review.tsx'
import type { Side, View } from '../../types.ts'
import { Details, Icon, Modal, richText, text } from '../shared.tsx'
import { LogText } from './LogTextParts.tsx'
import { Glyph } from '../icons.tsx'
import { ArtworkContext, useCardArt, useMatchArtwork, type Artwork } from '../cards/artwork.ts'
import { pickMotion } from '../cards/pickMotion.ts'
import { obscured } from '../visibility.ts'
import { fullArt, previewTranslation } from '../cards/cardArt.ts'
import { CardPrint } from '../cards/CardPrint.tsx'
import { systemPrintingForId } from '../cards/systemArt.ts'
import { SystemRules } from '../cards/SystemRules.tsx'
import { FullChange, type ReceiptLink, type Feedback } from './ChangeFeedback.tsx'
import { IceCascade } from './Cascade.tsx'
import { receiptFaces, receiptText } from './feedbackText.ts'
import { describeChange, type ChangeStep } from './changeSummary.ts'
import { breakCaptions, logRows } from './breakLog.ts'
import type { LogTimeMode } from './useTableControls.ts'
import { LogTime, useLogClock, type LogClock } from './LogTime.tsx'
import { earlierReplaySteps, logTimes } from './logHistory.ts'
import { english, msg, type Message } from '../../engine/messages.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { paidActionLog } from './paidActionLog.ts'
import { pricedReceipt } from './logPrice.ts'
import { LogCost } from './LogCost.tsx'
import { LogClickCost } from './LogClickCost.tsx'
import { activationCaptions, clickCaptions, clickCostLabel, logReceipts, playCaptions, playWithGain, type Receipt } from './logReceipts.ts'
import './matchLog.css'

type DisplayEvent = Omit<LogEvent, 'parts'> & { parts: MessagePart[] }
type Entry = { firstTime?: number; lastTime?: number; at?: number; repeatedAt?: number; notedAt?: number; clickCost?: number; cost?: Message; original?: StructuredLog[]; raw: string; event: DisplayEvent; count: number; receipt?: Receipt }
type Group = { start: number; turn?: number; side?: Side; entries: Entry[] }
const highlights = new Set(['score', 'damage', 'tags', 'result'])
const fold = (term: string) => term.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

// All four forms share a name and are excluded from normal card lookup.
// Resolve only exact, public log names against this job's starting pieces,
// so trashing a card or moving it to a hidden zone never changes the link.
function systemNames(heist?: Heist) {
  if (!heist || !boardRaid(heist)) return
  const { runner, corp } = control(heist)
  const ids = [...runner.map(id => systemId(id, 'hardware')), ...corp.map(id => systemId(id, 'upgrade'))]
  const target = raid(heist)
  if (target && !target.audit) ids.push(prizeId(target))
  const names = new Map<string, string>(ids.map(id => [canonicalSpelling(cards[id]), id]))
  for (const id of ids) {
    const former = formerSystemTitles.get(id)
    if (former) names.set(former, id)
  }
  return names
}

function groupsOf(language: Language, lines: StructuredLog[], partial: boolean, history: ChangeStep[], view: View, heist?: Heist, replay?: Playback, solver?: Side): Group[] {
  const { logCount } = view
  if (replay) history = [...history, ...earlierReplaySteps(replay.tape.views, replay.index, lines.length, view.side, replay.tape.recordedAt)]
  else if (partial && logCount !== undefined) {
    const start = logCount - lines.length
    const past = history.findIndex(batch => batch.logCount !== undefined && batch.logCount < start)
    if (past >= 0) history = history.slice(0, past)
  }
  const systems = systemNames(heist)
  const groups: Group[] = []
  let group: Group = { start: 0, turn: partial ? undefined : solver ? 1 : 0, side: partial ? undefined : solver, entries: [] }
  const captions = breakCaptions(history.flatMap(batch => batch.breaks ?? []))
  const receipts = logReceipts(lines, logCount, history.map(batch => ({ ...batch, rows: logRows(batch) })))
  const plays = playCaptions(lines, logCount, receipts)
  const activations = activationCaptions(lines, logCount, history, receipts)
  const played = new Map<number, Entry>()
  const priced = clickCaptions(history)
  function addReceipts(at: number) {
    for (const receipt of receipts.get(at) ?? []) {
      const prev = group.entries.at(-1)
      if (at && !receipt.standalone && prev && !prev.receipt) prev.receipt = pricedReceipt(receipt, lines[at - 1].message)
      else group.entries.push({
        raw: '', count: 1, receipt,
        event: { kind: 'other', parts: [] },
      })
    }
  }
  addReceipts(0)
  const folded = new Set<number>()
  let lastCaption: StructuredLog | undefined
  for (const [index, line] of lines.entries()) {
    if (folded.has(index)) continue
    const ordinal = (logCount ?? lines.length) - lines.length + index + 1
    const activation = activations.get(index)
    if (activation) {
      folded.add(index + 1)
      group.entries.push({ at: ordinal - 1, notedAt: ordinal, repeatedAt: ordinal, count: 1,
        event: { kind: activation.kind, side: activation.side, parts: displayLog(activation, language, systems) },
        raw: activation.raw, original: [line, lines[index + 1]], receipt: receipts.get(index + 2)![0] })
      lastCaption = undefined
      continue
    }
    const payment = paidActionLog(line, index, receipts)
    if (payment) {
      const { action, cost, children, receipt } = payment
      for (const child of children) folded.add(child)
      const display = language.parts(action, systems)
      const last = ordinal - 1 + (children.at(-1) ?? index) - index
      group.entries.push({ at: ordinal - 1, notedAt: last, repeatedAt: last, count: 1,
        event: { kind: line.kind, side: line.side, parts: display }, raw: english(action),
        cost, original: [line, ...children.map(i => lines[i])], receipt })
      continue
    }
    const summary = captions.get(ordinal)
    if (summary && ordinal !== summary.last) continue
    const play = plays.get(ordinal)
    if (play === null) {
      const owner = played.get(line.playAt!)
      if (owner) owner.notedAt = ordinal - 1
      addReceipts(index + 1)
      continue
    }
    const entry = priced(play ?? summary?.caption ?? line, ordinal)
    const { raw, turn, side, clickCost } = entry
    if (turn !== undefined) {
      if (group.entries.length) groups.push(group)
      group = { start: ordinal, turn: solver && side ? puzzleTurn({ turn, active: side }, solver) : turn, side, entries: [] }
    } else {
      const prev = group.entries.at(-1)
      if (prev && !prev.cost && !prev.receipt && !receipts.has(index + 1) && sameJSON(lastCaption, entry)) {
        prev.count++
        prev.repeatedAt = ordinal - 1
      } else {
        const display = displayLog(entry, language, systems)
        const event = { kind: entry.kind, tagChange: entry.tagChange, side, parts: display }
        group.entries.push({ at: ordinal - 1, original: summary?.original, raw, clickCost, event, count: 1 })
      }
      lastCaption = entry
      if (play) played.set(ordinal, group.entries.at(-1)!)
    }
    addReceipts(index + 1)
  }
  if (group.entries.length || group.side) groups.push(group)
  const end = logCount ?? lines.length
  const times = logTimes(history, end - lines.length, end)
  for (const { entries } of groups) for (const entry of entries) {
    entry.firstTime = entry.at === undefined ? times.steps.get(entry.receipt!.step) : times.captions.get(entry.at)
    entry.lastTime = entry.repeatedAt === undefined ? entry.firstTime : times.captions.get(entry.repeatedAt)
  }
  return groups
}

function useLogScope(log: Feedback['log'], replay?: Playback) {
  const art = useCardArt()
  const pins = replay ? undefined : log.printings
  const merged = useMemo(() => pins && { ...art.printings, ...pins }, [art.printings, pins])
  const historical = useMatchArtwork(art.corp, art.runner, merged)
  return merged ? historical : art
}

function useLogArt(cardArt: Artwork) {
  return useCallback((part: LogPart) => {
    const c = cards[part.id!]
    return fullArt(cardArt(part.face ? c.faces[part.face - 1].art : c.art))
  }, [cardArt])
}

function Inspect({ part, close }: { part: LogPart; close: () => void }) {
  return (
    <Modal close={close} wide>
      <Details card={cards[part.id!]} face={{ uid: '', face: part.face }} />
    </Modal>
  )
}

// Keep the disclosure and card links separate so a tap on a title
// always inspects the card, including when it is the entire caption.
const EventLine = memo(function EventLine({ entry, expanded, cardLink, clock, feedback }: {
  clock: LogClock
  entry: Entry
  feedback?: boolean
  expanded: boolean
  cardLink: (part: LogPart, className: string, key?: string) => React.ReactNode
}) {
  const { event, receipt } = entry
  const display = event.parts
  const language = useLanguage()
  const [open, setOpen] = useState(expanded)
  const caption = useRef<HTMLDivElement>(null)
  const expandable = !!receipt && !!display.length
  function toggle() {
    setOpen(!open)
    if (!open) requestAnimationFrame(() => {
      const row = caption.current?.parentElement
      const stream = row?.closest('.eventStream, .recentStream, .opponentTask')
      if (!row || !stream) return
      const bounds = row.getBoundingClientRect()
      const pane = stream.getBoundingClientRect()
      const header = stream.matches('.eventStream') ? row.closest('section')?.querySelector('h3')?.offsetHeight ?? 0 : 0
      const reveal = Math.min(bounds.bottom - pane.bottom, bounds.top - pane.top - header)
      if (reveal > 0) stream.scrollTop += reveal
    })
  }
  const captionLink = (part: LogPart) => cardLink(part, 'eventCard')
  const link: ReceiptLink = (part, key) => cardLink(part, 'card-mention', key)
  const contents = <>
    {entry.clickCost && <LogClickCost cost={entry.clickCost} />}
    <LogText parts={display} source={entry.raw} link={captionLink} />
    {entry.cost && <LogCost cost={entry.cost} />}
    {entry.count > 1 && (
      <span className="eventRepeat" aria-label={language.translate(msg('{0} times', entry.count))}>
        {feedback && tint}×{entry.count}
      </span>
    )}
  </>
  return <li className={'eventLine ' + (event.side ?? '')} data-log-at={entry.at} data-kind={event.kind} data-tags={event.tagChange}>
    {feedback && tint}
    <LogTime clock={clock} first={entry.firstTime} last={entry.lastTime} />
    {expandable ? <div className="eventCaption" ref={caption} onClick={e => {
      if (!(e.target as Element).closest('button')) toggle()
    }}>
      {contents}
      <button className="bare eventExpand" aria-expanded={open} onClick={toggle}
        aria-label={display.map(p => p.text).join('')}>
        <Glyph name="chevron" />
      </button>
    </div> : contents}
    {receipt && (!expandable || open) && <div className="eventReceipt">
      {receipt.cascades?.map(c => <IceCascade key={c.seq} cascade={c} />)}
      {receipt.rows.map((row, j) => (
        <FullChange key={j} row={row} link={link} inline
          mentioned={event.side === row.side && !(row.destination && receipt.rows.some(r => r.price)) ? display : undefined} />
      ))}
    </div>}
  </li>
}, (a, b) => a.expanded === b.expanded && a.feedback === b.feedback &&
  a.clock === b.clock && a.cardLink === b.cardLink && sameEntry(a.entry, b.entry))

// Regrouping creates fresh captions and receipt wrappers on each move.
// Compare the small caption once and use identity for the detailed rows.
function sameItems<T>(a?: readonly T[], b?: readonly T[]) {
  return a === b || !!a && !!b && a.length === b.length && a.every((item, i) => item === b[i])
}

function sameEntry(a: Entry, b: Entry) {
  return a === b || a.at === b.at && a.count === b.count && a.raw === b.raw &&
    a.firstTime === b.firstTime && a.lastTime === b.lastTime &&
    a.clickCost === b.clickCost && sameJSON(a.cost, b.cost) &&
    sameJSON(a.event, b.event) &&
    sameItems(a.receipt?.rows, b.receipt?.rows) && sameItems(a.receipt?.cascades, b.receipt?.cascades)
}

// Only the short, following feed needs these. Lay them out with the
// captions so starting and finishing a fade only changes opacity.
const tint = <mark className="boardFlash" data-light="tint" data-motion-layer="" aria-hidden="true" />

const Entries = memo(function Entries({
  groups,
  timed,
  live,
  detailed,
  preview,
  inspect,
  compact,
  feedback,
  puzzle,
  showTurn,
}: {
  groups: Group[]
  timed: boolean
  live: boolean
  detailed: boolean
  preview?: (part?: LogPart) => void
  inspect: (part: LogPart) => void
  puzzle?: boolean
  compact?: boolean
  feedback?: boolean
  showTurn?: (turn: number) => void
}) {
  const language = useLanguage()
  const { title, t, locale } = language
  const clock = useLogClock(timed, live)
  const art = useLogArt(useCardArt())
  const cardLink = useCallback(function cardLink(p: LogPart, className: string, key?: string) {
    if (!p.id || !cards[p.id]) return <span key={key}>{p.text}</span>
    const name = cardLabel(title({ id: p.id, face: p.face }))
    const image = art(p)
    const withNotes = systemPrintingForId(p.id) || previewTranslation(image, language)
    return (
      <button
        key={key}
        className={className}
        data-preview={image}
        data-custom-hover={!preview || withNotes ? undefined : true}
        aria-haspopup="dialog"
        aria-label={t('Inspect') + ' ' + name}
        onPointerEnter={(e) => {
          if (e.pointerType === 'mouse') preview?.(compact && withNotes ? undefined : p)
        }}
        onFocus={(e) => {
          if (e.currentTarget.matches(':focus-visible')) preview?.(p)
        }}
        onPointerLeave={compact ? () => preview?.() : undefined}
        onBlur={compact ? () => preview?.() : undefined}
        onClick={() => inspect(p)}
      >
        {name}
      </button>
    )
  }, [art, language, compact, preview, inspect])
  // A burst of run events can evict the oldest turn from the recent
  // log. Preserve the other turns and their receipts as the window rolls.
  return groups.map(({ start, turn, side, entries }) => (
    <section className="eventGroup" key={start} data-hour12={timed && clock.hour12 || undefined}>
      {turn !== undefined && (
        <h3 className={'eventTurn ' + (side || '')}>
          {side && <Icon name={side} />}
          {turn || puzzle ? language.translate(puzzleTurnMessage(turn)) : t('Opening hands')}
          {side && ' · ' + (locale === 'en' ? side : t(side === 'corp' ? 'Corp' : 'Runner'))}
          {showTurn && (turn > 0 || puzzle) && (
            <button className="bare" onClick={() => showTurn(turn)}
              aria-label={turn ? language.translate(msg('Show all of turn {0}', turn)) : t('Full turn')}>
              {t('Full turn')} <Glyph name="launch" />
            </button>
          )}
        </h3>
      )}
      <ol>
        {entries.map((entry, i) => (
          <EventLine key={entry.at === undefined ? 'silent-' + i : entry.at + '/' + entry.receipt?.step + '/' + detailed}
            entry={entry} clock={clock} expanded={detailed} feedback={feedback} cardLink={cardLink} />
        ))}
      </ol>
    </section>
  ))
})

// A move can span several decisions. Use the same seat-visible captions,
// payments and outcomes as the transcript, including after reconnect.
export function OpponentPlay({ after, log, view, heist }: {
  after: number; log: Feedback['log']; view: View; heist?: Heist
}) {
  const language = useLanguage()
  const scope = useLogScope(log)
  const [detail, inspect] = useState<LogPart>()
  const groups = useMemo(() => {
    const end = log.history.findIndex(batch => batch.step <= after)
    const history = end < 0 ? log.history : log.history.slice(0, end)
    const count = history.reduce((sum, batch) => sum + (batch.newLines ?? 0), 0)
    const lines = count ? log.lines.slice(-count) : []
    const start = (view.logCount ?? lines.length) - lines.length
    // The status above the receipt already names the turn.
    return groupsOf(language, lines, true, history, view, heist)
      .filter(group => group.entries.length).map(group => {
        const entries: Entry[] = []
        for (const entry of group.entries) {
          const prev = entries.at(-1)
          const merged = prev?.receipt && prev.at !== undefined && entry.receipt && entry.at !== undefined &&
            playWithGain(prev.receipt, prev.at + 1, lines[entry.at - start], entry.receipt)
          if (merged) prev.receipt = merged
          else entries.push(entry)
        }
        return { ...group, turn: undefined, entries }
      })
  }, [after, language, view, heist, log.history, log.lines])
  if (!groups.length) return log.start && log.start.step > after && (log.loading || log.failed)
    ? <LogStatus log={log} move /> : null
  return <ArtworkContext.Provider value={scope}>
    <div className="opponentPlay" ref={scope.bindPreview}>
      <Entries groups={groups} timed={false} live={false} detailed inspect={inspect} />
      {detail && <Inspect part={detail} close={() => inspect(undefined)} />}
    </div>
  </ArtworkContext.Provider>
}

const logBatch = 32
const followDistance = 12

// Keep the first visible row at the same distance from the top, even as
// the decision panel changes height. A receipt arriving late can remount it.
function readingPosition(el: HTMLElement) {
  const { top, height } = el.getBoundingClientRect()
  // The rows are chronological even in the bottom-anchored scrollport.
  // Avoid measuring the entire history on every scroll.
  const rows = el.querySelectorAll<HTMLElement>('.eventLine, .eventTurn')
  let lo = 0, hi = rows.length
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (rows[mid].getBoundingClientRect().bottom <= top) lo = mid + 1
    else hi = mid
  }
  const row = rows[lo]
  if (!row) return
  return { row, offset: row.getBoundingClientRect().top - top, scroll: el.scrollTop, height }
}

function clearTint(root: Element) {
  for (const move of root.getAnimations({ subtree: true })) if (move.id === 'boardFeedback') move.cancel()
}

// Use the source positions after grouping. Older rows can remount as the
// window rolls, and one new line can change just a count or a play note.
function tintChanges(stream: HTMLElement, groups: Group[], batch: ChangeStep) {
  if (batch.logCount === undefined || !pickMotion(stream) || obscured(stream) ||
      stream.clientHeight < 26 || getComputedStyle(stream).visibility !== 'visible') return
  const first = batch.logCount - (batch.newLines ?? 0)
  const rows = stream.querySelectorAll('.eventLine')
  const highlights: Element[] = []
  groups.flatMap(g => g.entries).forEach((entry, index) => {
    const row = rows[index]
    const changed = (entry.at ?? -1) >= first || (entry.notedAt ?? -1) >= first || entry.receipt?.step === batch.step
    const target = changed ? row : (entry.repeatedAt ?? -1) >= first ? row.querySelector('.eventRepeat') : null
    if (!target) return
    clearTint(row)
    const light = target.querySelector(':scope > .boardFlash')
    if (light) highlights.push(light)
  })
  // Finish querying previous animations before starting new ones.
  for (const target of highlights)
    target.animate({ opacity: [1, 0] }, { duration: duration(315), easing: 'ease-in-out' }).id = 'boardFeedback'
}

export const RecentLog = memo(function RecentLog({ view, log, liveStep, heist, replay, solver, open, detailed, timed, unread, hidden }: { hidden?: boolean; timed: boolean; solver?: Side; unread?: boolean; detailed: boolean; view: View; log: Feedback['log']; liveStep?: ChangeStep; heist?: Heist; replay?: Playback; open: () => void }) {
  const language = useLanguage()
  const { t } = language
  const scope = useLogScope(log, replay)
  const art = useLogArt(scope)
  const [hover, preview] = useState<LogPart>()
  const [detail, inspect] = useState<LogPart>()
  const stream = useRef<HTMLDivElement>(null)
  const seen = useRef(liveStep)
  const position = useRef<ReturnType<typeof readingPosition>>(undefined)
  const { history, lines: available, start, loadEarlier } = log
  const [held, hold] = useState<{ start: typeof start; since: number; count: number; updates: number }>()
  const earlier = useRef<HTMLSpanElement>(null)
  const [extra, setExtra] = useState(0)
  // Retain the oldest loaded caption while reading, even as new moves
  // arrive. Only expand within the same uninterrupted run of decisions.
  const count = view.logCount ?? available.length
  const initialRows = replay ? Math.max(logBatch, Math.ceil(window.innerHeight / 26)) : logBatch
  const rows = initialRows + extra + (held && held.start === start ? count - held.since : 0)
  const { groups, more } = useMemo(() => {
    if (replay) {
      const tail = replayLogTail(replay.tape.views, replay.index, rows, true)
      return { groups: groupsOf(language, tail.lines, true, history, view, heist, replay, solver), more: tail.more }
    }
    const first = Math.max(0, available.length - rows)
    const groups = groupsOf(language, available.slice(first), first > 0 || log.partial, history, view, heist, undefined, solver)
    // A heading outside this batch still owns its rows. Use its key so
    // loading it won't remount a receipt the reader has already opened.
    if (groups[0]?.start === 0) {
      for (let i = first - 1; i >= 0; i--) {
        if (available[i].turn === undefined) continue
        groups[0].start = count - available.length + i + 1
        break
      }
    }
    return { groups, more: first > 0 }
  }, [available, count, log.partial, view.side, history, replay?.tape.views, replay?.index, rows, heist, solver, language])

  function latest() {
    position.current = undefined
    hold(undefined)
    setExtra(0)
    stream.current!.scrollTop = 0
  }
  function restore() {
    const anchor = position.current
    const el = stream.current!
    if (!anchor || !el.clientHeight) return
    if (!el.contains(anchor.row)) {
      const replacement = el.querySelector<HTMLElement>(`[data-log-at="${anchor.row.dataset.logAt}"]`)
      if (!replacement) { position.current = readingPosition(el); return }
      anchor.row = replacement
    }
    const pane = el.getBoundingClientRect()
    const delta = anchor.row.getBoundingClientRect().top - pane.top - anchor.offset
    if (Math.abs(delta) > .5) el.scrollTop += delta
    anchor.scroll = el.scrollTop
    anchor.height = pane.height
  }
  function scrolled() {
    const el = stream.current!
    const anchor = position.current
    if (!el.clientHeight || anchor?.scroll === el.scrollTop) return
    if (anchor && anchor.height !== el.getBoundingClientRect().height) return restore()
    if (el.scrollTop >= -followDistance) {
      if (anchor) latest()
      return
    }
    position.current = readingPosition(el)
    if (!anchor && position.current) {
      clearTint(el)
      hold({ start, since: count, count, updates: 0 })
    }
  }
  useLayoutEffect(() => {
    if (replay) return
    const el = stream.current!
    const slide = feedMotion()
    let previous = 0
    const follow = () => {
      const height = el.clientHeight
      // Older rows stay under the stationary header. When following,
      // the newest row moves with the bottom of the resized scrollport.
      if (position.current) restore()
      else if (height && previous) slide(el, previous - height)
      previous = height
    }
    const stop = followPanel(el, follow)
    const resize = new ResizeObserver(follow)
    resize.observe(el)
    if (held) resize.observe(el.firstElementChild!)
    return () => {
      stop?.()
      resize.disconnect()
    }
  }, [!!held, !!replay])
  useLayoutEffect(() => {
    const next = seen.current !== liveStep
    seen.current = liveStep
    const el = stream.current!
    if (held) {
      if (held.start !== start || count < held.count) return latest()
      restore()
      if (count > held.count || next && liveStep && groups.some(g => g.entries.some(e => e.receipt?.step === liveStep.step)))
        hold({ ...held, count, updates: held.updates + 1 })
    } else if (next) {
      el.scrollTop = 0
      if (liveStep) tintChanges(el, groups, liveStep)
      else clearTint(el)
    }
  }, [liveStep, groups, start, count, held, detailed, timed, view.side, log.loading, log.failed])
  // Zero is the newest end of this column-reverse scrollport.
  useLayoutEffect(() => {
    if (!replay) return
    stream.current!.scrollTop = 0
    setExtra(0)
  }, [replay?.tape.views, replay?.index])
  useEffect(() => {
    if (!earlier.current) return
    // Also fills tall or resized panels without a scroll gesture.
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting || !stream.current?.clientHeight) return
      if (more) setExtra(n => n + logBatch)
      else loadEarlier?.()
    }, { root: stream.current, rootMargin: '200px 0px 0px' })
    observer.observe(earlier.current)
    return () => observer.disconnect()
  }, [more, rows, loadEarlier, hidden])
  useLayoutEffect(() => {
    if (hover) preview(undefined)
  }, [groups])
  return (
    <ArtworkContext.Provider value={scope}><section hidden={hidden} className={hidden ? undefined : 'tape'} ref={scope.bindPreview}>
      <div className="recentHeader">
        <button className="bare logLink" data-unread={unread || undefined} onClick={open} aria-haspopup="dialog">
          <Icon name="log" /> {t('Match log')} <span aria-hidden="true"><Glyph name="launch" /></span>
        </button>
        {held && <button className="bare recentLatest" onClick={latest} title={t('Latest')}
          aria-live="polite" data-new={!!held.updates || undefined}>
          {held.updates ? t('{updates} new', { updates: held.updates }) : t('Latest')} <Glyph name="down" />
        </button>}
      </div>
      <div className="recentWindow">
        <div className="recentStream" ref={stream} onScroll={replay ? undefined : scrolled}>
          <div>
            {(more || !replay && loadEarlier) && <span ref={earlier} className="earlierEvents" aria-hidden="true" />}
            {!replay && !more && (log.loading || log.failed) && <LogStatus log={log} />}
            <Entries live={!replay && !view.winner} timed={timed} detailed={detailed} groups={groups} preview={preview} inspect={inspect} compact puzzle={!!solver} feedback={!replay && !held} />
          </div>
          {!groups.length && <p>{t('Waiting for opening hands.')}</p>}
        </div>
      </div>
      {hover && !detail && <CardPrint className="eventHover" art={art(hover)} />}
      {detail && <Inspect part={detail} close={() => inspect(undefined)} />}
    </section></ArtworkContext.Provider>
  )
})

function LogStatus({ log: { failed, retry }, move }: { log: Feedback['log']; move?: boolean }) {
  const { t } = useLanguage()
  const message = failed || !retry
    ? move ? t('Match log') : t('Recent events only.')
    : move ? t('Loading…') : t('Loading earlier turns…')
  return <div className="eventStatus" role="status">
    <span>{message + (failed && retry ? ' ' : '')}</span>
    {failed && retry && <button onClick={retry}>{t('Retry')}</button>}
  </div>
}

export function MatchLog({ snap, log, solver = snap.brief.puzzle ? snap.brief.side : undefined, replay, close, detailed, setDetailed, timeMode, setTimeMode }: {
  timeMode?: LogTimeMode; setTimeMode: (value: LogTimeMode) => void
  detailed: boolean; setDetailed: (value: boolean) => void; snap: Snapshot; log: Feedback['log']; solver?: Side; replay?: Playback; close: () => void
}) {
  const language = useLanguage()
  const { t, title, card } = language
  const [defaultMode, setDefaultMode] = useState<LogTimeMode>()
  const mode = timeMode ?? defaultMode
  const timed = !!mode && mode !== 'off'
  const { history, failed } = log
  const partial = !replay && log.partial
  const lines = useMemo(() => replay ? collectLog(replay.tape.views.slice(0, replay.index + 1), true) : log.lines,
    [replay?.tape.views, replay?.index, log.lines])
  const [chosenTurn, select] = useState('')
  const [query, search] = useState('')
  const [only, highlight] = useState(false)
  const scope = useLogScope(log, replay)
  const art = useLogArt(scope)
  const [hover, preview] = useState<LogPart>()
  const [detail, inspect] = useState<LogPart>()
  const [away, setAway] = useState(false)
  const stream = useRef<HTMLDivElement>(null)
  const groups = useMemo(() => groupsOf(language, lines, partial, history, snap.view, snap.brief.heist, replay, solver),
    [language, lines, partial, history, solver, snap.view.logCount, snap.view.side, snap.brief.heist, replay?.tape.views, replay?.index])
  const turns = [...new Set(groups.map((g) => g.turn).filter((t) => t !== undefined))]
  // A partial log can also contain events from an unidentified earlier turn.
  const canFilter = turns.length > 1 || (turns.length === 1 && groups[0].turn === undefined)
  const turn = canFilter && chosenTurn !== '' && turns.includes(+chosenTurn) ? chosenTurn : ''
  const term = fold(text(query.trim()))
  const localTerm = fold(language.text(query.trim()))
  const filtered = useMemo(() => {
    const result = turn ? groups.filter((g) => g.turn === +turn) : groups
    if (!term && !only) return result
    return result
      .map((g) => ({
        ...g,
        entries: g.entries.filter(
          ({ raw, original, clickCost, cost, event, receipt }) =>
            (!only || highlights.has(event.kind)) &&
            (!term || fold(text(raw)).includes(term) ||
              (clickCost && (fold(english(clickCostLabel(clickCost))).includes(term) ||
                fold(language.translate(clickCostLabel(clickCost))).includes(localTerm))) ||
              (cost && (fold(english(cost)).includes(term) || fold(language.translate(cost)).includes(localTerm))) ||
              fold(language.text(event.parts.map(p => p.text).join(''))).includes(localTerm) ||
              original?.some(line => fold(text(line.raw)).includes(term) ||
                fold(language.text(language.translate(line.message))).includes(localTerm)) ||
              receipt?.rows.some(row => fold(describeChange(row)).includes(term) || fold(receiptText(row, language)).includes(localTerm)) ||
              event.parts.some(p => p.id && !p.face && fold(card(cards[p.id]).alias ?? '').includes(term))),
        ),
      }))
      .filter((g) => g.entries.length)
  }, [groups, turn, term, localTerm, only, language, card])
  const latest = useMemo(() => {
    for (let i = filtered.length - 1; i >= 0; --i) {
      const { entries } = filtered[i]
      for (let j = entries.length - 1; j >= 0; --j) {
        const faces = entries[j].receipt?.rows.flatMap(row => receiptFaces(row) ?? [])
        const face = faces?.findLast(f => f.id)
        if (face?.id) return { kind: 'card', id: face.id, face: face.face, text: title(face) } as LogPart
        const card = entries[j].event.parts.findLast((part) => part.id)
        if (card) return card
      }
    }
  }, [filtered, title])
  const showing = hover || latest
  const previewName = showing?.id ? title({ id: showing.id, face: showing.face }) : undefined
  const print = showing?.id && systemPrintingForId(showing.id)
  const translated = showing && previewTranslation(art(showing), language)
  const showTurn = useCallback((n: number) => {
    select(String(n))
    search('')
    highlight(false)
  }, [])
  const reset = () => {
    search('')
    select('')
    highlight(false)
  }
  const bottom = () => {
    if (!mode) return
    const el = stream.current!
    el.scrollTop = el.scrollHeight
    preview(undefined)
  }
  // The pane reserves its scrollbar and the card preview has its own width.
  // Measure before mounting the rows so their first render uses the right
  // clock. Keep this choice through rotation and preview changes.
  useLayoutEffect(() => {
    if (!mode) setDefaultMode(stream.current!.clientWidth >= 480 ? 'full' : 'off')
  }, [mode])
  useEffect(bottom, [])
  useLayoutEffect(() => {
    preview(undefined)
    if (turn) stream.current!.scrollTop = 0
    else bottom()
  }, [turn, term, only, partial, failed])
  useLayoutEffect(() => {
    if (!turn && !away) bottom()
  }, [lines, history, detailed, timed, !!mode])
  return (
    <ArtworkContext.Provider value={scope}><Modal close={close} wide>
      <section className="matchEvents">
        <header className="eventHeading">
          <div className="eventModes">
            <h2>{t('Match log')}</h2>
            <button className="bare eventDetailMode" aria-pressed={detailed} onClick={() => setDetailed(!detailed)}>
              <span aria-hidden="true" />{t('Detailed log')}
            </button>
          </div>
          <label className="eventTimePicker">
            {t('Timestamps')}
            <Select className="eventTimeMode" value={mode ?? 'off'} onChange={e => setTimeMode(e.target.value as LogTimeMode)}>
              <option value="off">{t('Off')}</option>
              <option value="full">{t('Full log only')}</option>
              <option value="both">{t('Board and full log')}</option>
            </Select>
          </label>
        </header>
        <div className="eventFilters">
          <input
            type="search"
            placeholder={t('Card or event')}
            aria-label={t('Search match log')}
            value={query}
            onChange={(e) => search(e.target.value)}
          />
          {canFilter && (
            <Select aria-label={t('Filter by turn')} value={turn} onChange={(e) => select(e.target.value)}>
              <option value="">{t('All turns')}</option>
              {turns.map((n) => (
                <option key={n} value={n}>
                  {n || solver ? language.translate(puzzleTurnMessage(n)) : t('Setup')}
                </option>
              ))}
            </Select>
          )}
          <button
            aria-pressed={only}
            onClick={() => highlight(!only)}
            title={t("Show scores, damage, tags and results")}
          >
            <Glyph name="diamond" /> {t('Highlights')}
          </button>
        </div>
        {partial && <LogStatus log={log} />}
        <div className="eventBody">
          <div className="eventPane">
            <div
              className="eventStream"
              ref={stream}
              tabIndex={0}
              role="region"
              aria-label={t("Match events in play order")}
              onScroll={({ currentTarget: el }) =>
                setAway(el.scrollHeight - el.scrollTop - el.clientHeight > 48)
              }
            >
              {mode && <Entries
                live={!replay && !snap.view.winner}
                timed={timed}
                detailed={detailed || !!term}
                groups={filtered}
                puzzle={!!snap.brief.puzzle}
                preview={preview}
                inspect={inspect}
                showTurn={term || only ? showTurn : undefined}
              />}
              {!filtered.length && (
                <div className="eventEmpty">
                  {term || only || turn ? (
                    <>
                      {t('No matching events.')} <button onClick={reset}>{t('Clear filters')}</button>
                    </>
                  ) : (
                    t('Waiting for opening hands.')
                  )}
                </div>
              )}
            </div>
            {away && !turn && (
              <button className="latestEvent" onClick={bottom}>
                {t('Latest')} <Glyph name="down" />
              </button>
            )}
          </div>
          {showing && previewName && (
            <aside className="eventPreview">
              <button
                className="bare"
                onClick={() => inspect(showing)}
                aria-label={t('Inspect') + ' ' + previewName}
                aria-haspopup="dialog"
              >
                <CardPrint art={art(showing)} alt={previewName} />
                <span>{t(hover ? 'Card preview' : 'Latest card')} · {t('Inspect')} <Glyph name="launch" /></span>
              </button>
              {print && <SystemRules print={print} />}
              {translated && <div className="previewTranslation">
                <strong>{cardLabel(translated.title)}</strong>{richText(translated.text)}
              </div>}
            </aside>
          )}
        </div>
        {detail && <Inspect part={detail} close={() => inspect(undefined)} />}
      </section>
    </Modal></ArtworkContext.Provider>
  )
}
