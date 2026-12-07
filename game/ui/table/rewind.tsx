import { recordedCaption } from '../i18n/log.ts'
import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Select } from '../Select.tsx'
import { useState, useEffect, useLayoutEffect, useRef } from 'react'
import type { Brief, HistoryPoint, Rewind } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { stops } from '../../engine/timing.ts'
import { rpc } from '../client.ts'
import { richText } from '../shared.tsx'
import { Glyph } from '../icons.tsx'

const phases: Record<string, string> = {
  ...stops, action: 'Actions', choice: 'Choose', mulligan: 'Mulligan', access: 'Access',
  movement: 'Movement', response: 'Response', breach: 'Breach', finished: 'Finished',
}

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
function decision(p: HistoryPoint, side: Side, language: Language) {
  const { t } = language
  if (p.side === side) return richText(recordedCaption(p.label, language))
  return p.event ? richText(t('Result') + ' · ' + recordedCaption(p.event, language)) : t('Decision hidden')
}

function Step({ p, side, tag }: { p: HistoryPoint; side: Side; tag: string }) {
  const language = useLanguage()
  const { t } = language
  return (
    <span>
      <span className="decisionHead">
        <span>
          {t(turnName(p.turn))} ·{' '}
          <strong className={p.side}>
            {p.side === side ? t('You') : p.side === 'corp' ? t('Corp') : t('Runner')}
          </strong>{' '}
          · {language.phrase(p.phase.replaceAll('-', ' '), phases[p.phase])}
        </span>
        <b>{t(tag)}</b>
      </span>
      <span className="decisionTitle">{decision(p, side, language)}</span>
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
  const language = useLanguage()
  const { t } = language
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
        {t('Undo ' + amount(back))} · {keep ? t('Keep ' + keep) : t('Back to setup')}
      </strong>
    )
  const note = (
    <p className="rewindNote">
      {limit && <><Glyph name="lock" /> </>}
      {b.winner && t('Rewinding clears this result and reopens the match.') + ' '}
      {t(rewindNote(b, !!r, first, instant))}
      {' '}{t('Timing settings rewind too.')}
    </p>
  )

  if (r) {
    const own = r.by === side
    // The proposal itself includes the target and a public snapshot. It
    // remains actionable on reconnect even if detailed history fails to load.
    const snapshot = at >= 0 ? r.context?.replace(/^\d+ decisions? back · /, '') : r.context
    const context = language.locale === 'en' ? snapshot : snapshot?.split(' · ').map(part =>
      part.startsWith('Run on ') ? language.caption('Run ' + part.slice('Run on '.length)) : t(part)
    ).join(' · ')
    return (
      <section className="proposal">
        <div className="proposalReview">
          <p>{!b.winner && t('Play paused') + ' · '}{own ? t('Waiting for your opponent') : t('Your approval is needed')}</p>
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
              <summary>{t('Show ' + amount(back - 1) + ' after this one')}</summary>
              <ol className="rewindList" tabIndex={0} aria-label={t('Later decisions to undo')}>
                {points.slice(at + 1).map((p) => (
                  <li key={p.rev} data-status="undo">
                    <Step p={p} side={side} tag="Undo" />
                  </li>
                ))}
              </ol>
            </details>
          )}
          {error && <p role="status">{t('Detailed history unavailable.')}</p>}
        </div>
        <div className="rewindSummary">
          {summary || <strong>{t('Undo this decision and everything after it')}</strong>}
          {context && <p>{t('Board then ·')} {context}</p>}
        </div>
        {note}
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
  if (error) return <p role="alert">{t(error)}</p>
  if (!history) return <p role="status">{t('Loading decisions…')}</p>
  if (!history.length) return <p>{t('No earlier decisions.')}</p>
  if (!points.length) return <>
    <p role="status">{t('No decisions to rewind right now.')}</p>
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
        {updated && !first && t('The board changed.') + ' '}
        {points.length === 1 ? t('Select the decision to undo.') : t('Pick the first decision to undo. Newest at the bottom.')}
      </p>
      {points.length > 1 && (
        <div className="historyNav">
          {turns.length > 1 ? (
            <Select
              value=""
              aria-label={t('Jump to the first decision of a turn')}
              onChange={(e) => jump(+e.target.value)}
            >
              <option value="" disabled>
                {t('Jump to turn')}
              </option>
              {turns.map((i) => (
                <option key={i} value={i}>
                  {t(turnName(points[i].turn))}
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
              <Step p={p} side={side} tag={tag(p, i)} />
            </label>
          </li>
        ))}
      </ol>
      <div className="rewindSummary" aria-live="polite" aria-atomic="true">
        {summary || <strong>{t(amount(points.length) + (b.heist ? ' available' : ''))}</strong>}
        {first && (
          <p>
            {t(turnName(first.turn))} {t('· Resume before')}{' '}
            {first.side === side ? richText('“' + recordedCaption(first.label, language) + '”') : t('your opponent’s decision')}
          </p>
        )}
      </div>
      {note}
      <div className="rewindButtons">
        <button className="primary" disabled={!first || disabled} onClick={() => rewind(first.rev)}>
          {instant ? t('Rewind now') : t('Request rewind')}
        </button>
      </div>
    </>
  )
}
