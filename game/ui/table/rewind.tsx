import { catalogKey } from '../i18n/messages.ts'
import { type NativeDisabled, pending as pendingRequest, visibleLimit } from '../disabled.ts'
import { joinMessages, msg, type Message } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { useClockFormat, useLanguage } from '../i18n/language.tsx'
import { display } from '../i18n/slots.ts'
import { Select } from '../Select.tsx'
import { useState, useEffect, useLayoutEffect, useRef } from 'react'
import type { Brief, HistoryPoint, Rewind, Snapshot } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { stops } from '../../engine/timing.ts'
import { puzzleTurnMessage } from '../../puzzles/messages.ts'
import { rpc } from '../client.ts'
import { richText } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { Readout } from './Readout.tsx'
import { observeLayout } from './observeLayout.ts'

const phases: Record<string, string> = {
  ...stops, action: 'Actions', choice: 'Choose', mulligan: 'Mulligan', access: 'Access',
  movement: 'Movement', response: 'Response', breach: 'Breach', finished: 'Finished',
}
const phaseName = (phase: string) => phases[phase] ?? phase.replaceAll('-', ' ')

const turnName = (turn: number, b: Brief) => b.puzzle ? puzzleTurnMessage(turn)
  : turn ? msg('Turn {0}', turn) : msg('Setup')
function amount(n: number, available?: boolean) {
  return msg(available ? (n === 1 ? '{0} decision available' : '{0} decisions available')
    : (n === 1 ? '{0} decision' : '{0} decisions'), n)
}

// A response is enough to close Undo. Don't infer a pass or reveal what
// caused a timing window from a hidden menu or an empty public log.
function undoReason({ brief, view, lastDecisionBy }: Snapshot) {
  if (!lastDecisionBy || lastDecisionBy === brief.side)
    return 'New information or an opponent’s response can prevent Undo.'
  if (lastDecisionBy === 'corp' && view.run?.traversal)
    return 'The Corp made a decision after you started the run. Choosing to pass counts.'
  return 'Your opponent made a decision. Choosing to pass counts.'
}

export function RewindTool({ snap, undo, offline, confirmed, openHistory }: {
  snap: Snapshot
  undo?: { busy: boolean; perform: () => void }
  offline?: boolean
  confirmed: boolean
  openHistory: () => void
}) {
  const { t } = useLanguage()
  // Keep the split control the same size in both states. Prefer text
  // when the slot can't fit both, then the icon with its full readout.
  const slot = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const el = slot.current!, icon = el.firstElementChild!, label = el.lastElementChild!
    return observeLayout(() => {
      const spare = el.getBoundingClientRect().width - label.getBoundingClientRect().width
      el.dataset.fit = spare < 0 ? 'icon' :
        spare < icon.getBoundingClientRect().width + parseFloat(getComputedStyle(el).columnGap) ? 'label' : ''
    }, el, label)
  }, [])
  const help = undo ? 'Undo your last decision immediately' : <>
    {t('Review earlier decisions.')}
    {!!snap.step && !snap.undo && !snap.brief.puzzle && <span className="undoLimit">
      <strong><Glyph name="lock" />{t('Undo unavailable')}</strong>
      {t(undoReason(snap))}
    </span>}
  </>
  return <div className="toolPair historyTools" role="group" aria-label={t('Take back moves')}>
    <Readout label={undo ? 'Undo' : 'Rewind'} help={help} preferAbove
      disabled={pendingRequest(offline) || visibleLimit(!undo && !snap.brief.revision, 'position')} aria-disabled={pendingRequest(undo?.busy) || undefined}
      aria-haspopup={undo ? undefined : 'dialog'}
      open={undo ? () => { if (!undo.busy) undo.perform() } : openHistory}>
      <span className="historyLabel" ref={slot}>
        <Glyph name={confirmed ? 'check' : undo ? 'undo' : 'archive'} />
        <span>{undo ? t('Undo') : t('Rewind') + '…'}</span>
      </span>
    </Readout>
    {undo && <Readout className="toolArrow" label="Rewind" help="Choose an earlier decision to return to."
      disabled={pendingRequest(offline || undo.busy)} open={openHistory}>
      <Glyph name="chevron" />
    </Readout>}
  </div>
}

function rewindNote(b: Brief, first: HistoryPoint | undefined, instant: boolean, opponent: boolean) {
  if (b.heist) return opponent
    ? 'In Heist, you can’t rewind past a Corp decision. Choosing to pass counts.'
    : 'Draws, reveals, random results and Corp moves set the limit.'
  if (!b.room) return !b.winner && !b.puzzle && opponent
    ? 'Select your move to take it back along with your opponent’s response.' : undefined
  if (b.winner) return 'Both players must agree.'
  if (!instant && opponent) return 'You need your opponent’s approval to rewind past their decision. Choosing to pass counts.'
  if (!instant) return 'Ask to rewind past new information or an opponent’s move.'
  if (first) return 'Your opponent will see how far you rewound.'
  return 'Instant rewinds notify your opponent. “Ask” pauses play for approval.'
}

// Never infer a hidden action from the present board. Events come from this
// seat's historical log and can be a consequence rather than the action itself.
function decision(p: HistoryPoint, side: Side, language: Language) {
  const { t } = language
  if (p.side === side) return richText(language.translate(p.labelMessage))
  const event = p.eventMessage && language.translate(p.eventMessage.message)
  return event ? richText(t('Result') + ' · ' + event) : t('Decision hidden')
}

function Step({ p, brief, tag }: { p: HistoryPoint; brief: Brief; tag: Message }) {
  const { side } = brief
  const language = useLanguage()
  const { t } = language
  return (
    <span>
      <span className="decisionHead">
        <span>
          {language.translate(turnName(p.turn, brief))} ·{' '}
          <strong className={p.side}>
            {p.side === side ? t('You') : p.side === 'corp' ? t('Corp') : t('Runner')}
          </strong>{' '}
          · {t(catalogKey(phaseName(p.phase)))}
        </span>
        <b>{language.translate(tag)}</b>
      </span>
      <span className="decisionTitle">{decision(p, side, language)}</span>
    </span>
  )
}

function ReopenDeadline({ at }: { at: number }) {
  const { t, locale } = useLanguage()
  const format = useClockFormat()
  const time = new Date(at).toLocaleTimeString(locale, {
    timeStyle: 'medium', hourCycle: format === 'auto' ? undefined : format === '12' ? 'h12' : 'h23',
  })
  return <span>{t('Rewind closes at {time}.', { time: display(time) })}</span>
}

type Props = {
  brief: Brief
  request?: Rewind
  disabled?: NativeDisabled
  updated: boolean
  rewind: (rev: number) => void
  answer: (agree: boolean) => void
}

// A history read costs two seconds of the shared request budget. Open the
// dialog immediately, then leave room for other commands while play continues.
const refreshInterval = 2500
type Decisions = { revision: number; history?: HistoryPoint[]; error?: string }

// One reader per table, seat, branch and proposal. Only the newest revision
// gets a turn after the preceding read and its refill interval have passed.
export function RewindControls(props: Props) {
  const { id, revision } = props.brief
  const [page, show] = useState<Decisions>()
  const previous = useRef<{ next: number; done: Promise<void> }>(undefined)
  useEffect(() => {
    let active = true
    let timer: number | undefined
    function read() {
      const next = performance.now() + refreshInterval
      const done = rpc<{ history: HistoryPoint[] }>('history', { match: id }).then(
        ({ history }) => { if (active) show({ revision, history }) },
        e => { if (active) show({ revision, error: e.message }) },
      )
      previous.current = { next, done }
    }
    const last = previous.current
    if (!last) read()
    else void last.done.then(() => {
      if (!active) return
      const wait = last.next - performance.now()
      if (wait > 0) timer = window.setTimeout(read, wait)
      else read()
    })
    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [id, revision])
  return <RewindForm key={revision} {...props} page={page?.revision === revision ? page : undefined} />
}

// A new board can remove the focused row, as can a proposal replacing the
// Request button. Keep Escape inside the dialog without focusing a vote.
function keepDialogFocus(element: HTMLElement | null) {
  const dialog = element?.closest('dialog')
  if (dialog?.open && document.activeElement === document.body) dialog.focus({ preventScroll: true })
}

// Remount the selection immediately so a click cannot confirm a longer rewind
// than the one shown. Counts use timeline indices, never differences between IDs.
function RewindForm({ brief: b, request: r, disabled, updated, rewind, answer, page }: Props & { page?: Decisions }) {
  const language = useLanguage()
  const { t, translate } = language
  const { history, error } = page ?? {}
  const [selected, pick] = useState(-1)
  const list = useRef<HTMLOListElement>(null)
  useLayoutEffect(() => {
    const el = list.current
    if (el) el.scrollTop = el.scrollHeight
  }, [history])

  // Heist keeps the information boundary. A room can go further by agreement.
  const limit = b.heist ? history?.findLast(p => !p.free) : undefined
  const points = b.heist ? history?.filter(p => p.free) ?? [] : history ?? []
  const deadline = b.reopenExpiresAt !== undefined && <ReopenDeadline at={b.reopenExpiresAt} />
  const at = r ? points.findIndex((p) => p.rev === r.to) : selected
  const first = points[at]
  const back = at < 0 ? r?.count ?? 0 : points.length - at
  const keep = at < 0 ? 0 : (history?.length ?? 0) - back
  const side = b.side
  const instant = !b.room || !!(first ?? points.at(-1))?.free
  const summary =
    !back ? null : (
      <strong>
        {translate(msg(back === 1 ? 'Undo {0} decision' : 'Undo {0} decisions', back))}
        {!r?.to && <> · {keep ? translate(msg('Keep {0}', keep)) : t(b.puzzle ? 'Starting position' : 'Back to setup')}</>}
      </strong>
    )
  // A selected rewind covers the entire suffix. With nothing selected,
  // explain the newest decision, or the boundary in a live Heist.
  const opponent = limit ? limit.side !== side :
    points.findLastIndex(p => p.side !== side) >= (first ? at : Math.max(0, points.length - 1))
  const mine = points.findLastIndex(p => p.side === side)
  const result = b.winner && t('Rewinding clears this result and reopens the match.')
  const timing = t('Timing settings rewind too.')

  if (r) {
    const own = r.by === side
    // The proposal itself includes the target and a public snapshot. It
    // remains actionable on reconnect even if detailed history fails to load.
    const parts = r.contextMessages
    const context = parts ? translate(summary ? parts.board : joinMessages([parts.distance, parts.board]))
      : r.context
    return (
      <section className="proposal" ref={keepDialogFocus}>
        <div className="proposalReview" data-kept={!!r.to || undefined} tabIndex={0}
          role="region" aria-label={t('Review rewind')}>
          <p>{!b.winner && t('Play paused') + ' · '}{own ? t('Waiting for your opponent') : t('Your approval is needed')}
            {deadline && <> · {deadline}</>}</p>
          <div className="reviewPoint" data-status="undo">
            <Step p={first ?? r.point} brief={b} tag={msg('Undo first')} />
          </div>
          {at >= 0 && back > 1 && (
            <details>
              <summary>{translate(msg(back === 2 ? 'Show {0} decision after this one'
                : 'Show {0} decisions after this one', back - 1))}</summary>
              <ol className="rewindList" tabIndex={0} aria-label={t('Later decisions to undo')}>
                {points.slice(at + 1).map((p) => (
                  <li key={p.rev} data-status="undo">
                    <Step p={p} brief={b} tag={msg('Undo')} />
                  </li>
                ))}
              </ol>
            </details>
          )}
          {!history && !error && !!r.to && <div className="reviewPoint" role="status">
            <span className="decisionHead"><b>{t('Last kept')}</b></span>
            <span className="decisionTitle">{t('Loading decisions…')}</span>
          </div>}
          {at > 0 && (
            <div className="reviewPoint">
              <Step p={points[at - 1]} brief={b} tag={joinMessages([msg('Last kept'), msg('#{0}', at)])} />
            </div>
          )}
          {error && <p role="status">{t('Detailed history unavailable.')}</p>}
        </div>
        <div className="rewindSummary">
          <div className="rewindCount">
            {summary || <strong>{t('Undo this decision and everything after it')}</strong>}
            <Readout className="bare timingHelp" label="Rewind" heading={false} preferAbove
              aria-label={t('{0} details', { 0: t('Rewind') })}
              help={<>{[result, timing, t('Chat stays. You both keep what you learned.')].filter(Boolean).join(' ')}</>}>
              <Glyph name="info" />
            </Readout>
          </div>
          {context && <p>{t('Board then ·')} {context}</p>}
        </div>
        {own ? (
          <button disabled={disabled} onClick={() => answer(false)}>
            {t('Cancel request')}
          </button>
        ) : (
          <div className="rewindButtons">
            <button disabled={disabled} onClick={() => answer(false)}>
              {t('Decline')}
            </button>
            <button disabled={disabled} className="primary" onClick={() => answer(true)}>
              {t('Accept rewind')}
            </button>
          </div>
        )}
      </section>
    )
  }
  if (error) return <p role="alert">{t(catalogKey(error))}</p>
  const warning = rewindNote(b, first, instant, opponent && (!!b.heist || !!b.room || mine >= 0))
  const noteText = [result, warning && t(warning), points.length && timing].filter(Boolean).join(' ')
  const note = (
    <p className="rewindNote" aria-live="polite">
      {limit && <Glyph name="lock" />}
      <span>{limit ? ' ' + noteText : noteText}</span>
    </p>
  )
  if (!history) return <p role="status" ref={keepDialogFocus}>{t('Loading decisions…')}</p>
  if (!history.length) return <p>{t('No earlier decisions.')}</p>
  if (!points.length && limit) {
    const previous = history.at(-2)
    return <>
      <p role="status">{t('No decisions to rewind right now.')}</p>
      {opponent && previous?.side === side && <div className="reviewPoint">
        <strong className={side}>{t('You')}</strong> · {decision(previous, side, language)}
      </div>}
      <div className="reviewPoint">
        {opponent ? <span className="decisionHead">
          <span><strong className="corp">{t('Corp')}</strong> · {t(catalogKey(phaseName(limit.phase)))}</span>
          <b>{t('Locked')}</b>
        </span> : <Step p={limit} brief={b} tag={msg('Locked')} />}
      </div>
      {note}
    </>
  }

  const prompt = points.length === 1 ? t('Select the decision to undo.') : t('Pick the first decision to undo. Newest at the bottom.')
  const turns = points.flatMap((p, i) => p.turn !== points[i - 1]?.turn ? [i] : [])
  function tag(p: HistoryPoint, i: number) {
    if (first) return msg(i < at ? 'Keep' : i === at ? 'Undo first' : 'Undo')
    if (b.room) return msg(p.free ? 'Instant' : 'Ask')
    return msg('{0} back', points.length - i)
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
        <span>{(updated && !first ? t('The board changed.') + ' ' : '') + prompt + (deadline ? ' ' : '')}</span>
        {deadline}
      </p>
      {points.length > 1 && (
        <div className="historyNav">
          {turns.length > 1 ? (
            <Select
              value=""
              aria-label={t('Jump to the first decision of a turn')}
              onChange={(e) => jump(+e.target.value)}
            >
              <option value="" disabled={visibleLimit(true, 'selection')}>
                {t('Jump to turn')}
              </option>
              {turns.map((i) => (
                <option key={i} value={i}>
                  {language.translate(turnName(points[i].turn, b))}
                </option>
              ))}
            </Select>
          ) : mine !== 0 && <button onClick={() => jump(0)}>{t('First decision')}</button>}
          {mine >= 0 && <button onClick={() => jump(mine)}>{t('My last decision')}</button>}
        </div>
      )}
      <ol className="rewindList" ref={list} role="radiogroup" aria-label={t('First decision to undo')}>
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
              <Step p={p} brief={b} tag={tag(p, i)} />
            </label>
          </li>
        ))}
      </ol>
      <div className="rewindSummary" aria-live="polite" aria-atomic="true">
        {summary || <strong>{translate(amount(points.length, !!b.heist))}</strong>}
        {first && (
          <p>
            {language.translate(turnName(first.turn, b))} {t('· Resume before')}{' '}
            <span>{first.side === side ? richText('“' + language.translate(first.labelMessage) + '”') : t('your opponent’s decision')}</span>
          </p>
        )}
      </div>
      {note}
      <div className="rewindButtons">
        <button className="primary" disabled={visibleLimit(!first, 'selection') || disabled} onClick={() => rewind(first.rev)}>
          {instant ? t('Rewind now') : t('Request rewind')}
        </button>
      </div>
    </>
  )
}
