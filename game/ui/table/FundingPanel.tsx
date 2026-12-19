import { display } from '../i18n/slots.ts'
import { visibleLimit } from '../disabled.ts'
import { useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import type { Action, Face, Funding } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText } from '../shared.tsx'
import { cardLocations, fundingName } from './choiceLabels.ts'
import { adjustSplit, clearedSplit, paymentRanges, unassigned, type Split } from './fundingSplit.ts'
import { useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './fundingPanel.css'

export function FundingPanel({ payment, board, actions, log }: {
  payment: Funding; board: BoardControls; actions: Action[]; log: ReactNode
}) {
  const language = useLanguage()
  const { t, translate, text } = language
  const faceArt = useFaceArt()
  const hints = useId()
  const { v, control, pressed, disabled, preview } = board
  const { reason, sources, cost, restriction } = payment
  const [detail, inspect] = useState<Face>()
  const { paymentDraft, editPayment: setDraft } = board
  const focusRow = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (paymentDraft?.focus) {
      setEntry(undefined)
      focusRow.current?.scrollIntoView({ block: 'nearest' })
    }
  }, [paymentDraft])
  const [entry, setEntry] = useState<{ index: number; value: string; before: Split; invalid: boolean }>()
  const at = sources.findIndex(s => s.assigned == null)
  if (at < 0) return null
  const places = cardLocations(v)
  const ranges = paymentRanges(payment, paymentDraft?.split)
  // Older recordings only name the current source and previous commitments.
  const wholeSplit = sources[at].suggested != null
  const initial: Split = { amounts: sources.map((s, i) => s.assigned ?? s.suggested ?? ranges[i].max), edited: [] }
  const split = paymentDraft?.split ?? initial
  const editing = actions.length > 0 && wholeSplit
  const changed = split.independent || split.amounts.some((amount, i) => amount !== initial.amounts[i])
  const left = wholeSplit ? unassigned(payment, split) : 0
  const action = left === 0 ? actions.find(a => a.mode === split.amounts[at]) : undefined
  const paymentLabel = left > 0 ? t('{n}₡ to go', { n: left })
    : wholeSplit ? t('Pay {0}₡', { 0: cost }) : t('Use {0}₡', { 0: split.amounts[at] })
  const pay = () => {
    if (!action || entry?.invalid) return
    if (!wholeSplit) return pressed(action.key)
    pressed(action.key, false, { fundingPlan: sources.slice(at).map((s, j) => ({
      source: s.uid ?? s.kind, amount: split.amounts[at + j],
    })) })
  }
  function adjust(i: number, n: number, base = split) {
    setDraft(wholeSplit ? adjustSplit(payment, base, i, n)
      : { ...base, amounts: base.amounts.map((a, j) => i === j ? n : a) })
  }
  return <section className="fundingPanel" aria-label={t('Choose credit sources')}>
    <header>
      <b>{payment.reasonMessage ? translate(payment.reasonMessage) : reason}</b>
      {editing && split.independent && <span className="fundingCount" role="progressbar"
        aria-label={t('Choose credit sources')} aria-valuemin={0} aria-valuemax={cost} aria-valuenow={cost - left}
        aria-valuetext={text(t('{0} of {1}₡ assigned', { 0: cost - left, 1: cost }))}>
        {richText((cost - left) + ' / ' + cost + '₡')}
      </span>}
      {log}
    </header>
    <div id={hints} className="fundingHints">
      {payment.warning && <div className="fundingRestriction">
        {t('Spending outside your pool can trigger {0}.', { 0: language.title({ id: payment.warning }) })}
      </div>}
      {restriction && <div>{restriction === 'stealth' ? t('Stealth credits only') : t('Credit pool locked')}</div>}
      {editing && !split.independent && sources.length - at > 2 && <div>{t('Other amounts adjust to keep the total.')}</div>}
    </div>
    <div className="fundingRows" aria-describedby={hints}>
      {sources.map((s, i) => {
        const name = s.kind === 'pool' ? t('Pool') : s.kind === 'run' ? t('Run credits')
          : (s.uid && fundingName(v, s.uid, places, language)) || t('Card')
        const face = s.uid && (places.get(s.uid)?.face ?? (v.focus?.uid === s.uid ? v.focus : undefined))
        const amount = split.amounts[i]
        const editable = actions.length > 0 && (wholeSplit ? i >= at : i === at)
        const known = editable || s.assigned != null
        const emptied = known && s.trashOnEmpty && amount === s.total
        const note = s.kind === 'run' ? t('Expires after run') : s.recurring ? t('Recurring') : undefined
        const { min, max } = ranges[i]
        const input = entry?.index === i ? entry : undefined
        const focused = !!s.uid && paymentDraft?.focus === s.uid
        return <div key={s.uid ?? s.kind} ref={focused ? focusRow : undefined} data-focused={focused || undefined} className="fundingRow" data-spent={known && amount > 0 || undefined}>
          <div className="fundingLabel">
            {face && face.id
              ? <button className="bare" {...preview.link(undefined, s.uid)} data-preview={faceArt(face)}
                  aria-label={t('Inspect') + ' ' + name} onClick={() => inspect(face)}>{name} <Glyph name="info" /></button>
              : <b>{name}</b>}
            <span aria-live="polite" className={emptied ? 'fundingRestriction' : undefined}>
              {richText([emptied ? t('Trashes this card') : known ? t('{0}₡ left', { 0: s.total - amount })
                : t('{0}₡ available', { 0: s.total }), s.stealth && t('Stealth'), note].filter(Boolean).join(' · '))}
            </span>
          </div>
          {editable ? <fieldset className="fundingStep" disabled={disabled}>
            <button disabled={visibleLimit(amount <= min, 'count')} aria-label={t('Spend one less') + ' · ' + name}
              onClick={() => adjust(i, amount - 1)}>−</button>
            <input type="text" inputMode="numeric" role="spinbutton" value={input?.value ?? amount}
              aria-label={t('Credits to spend') + ' · ' + name} aria-valuemin={min} aria-valuemax={max}
              aria-valuenow={amount} aria-invalid={input?.invalid || undefined}
              onFocus={e => e.currentTarget.select()} onBlur={() => setEntry(undefined)}
              onChange={e => {
                const value = e.currentTarget.value
                const before = input?.before ?? split
                const invalid = !/^\d+$/.test(value) || +value < min || +value > max
                setEntry({ index: i, value, before, invalid })
                if (!invalid) adjust(i, +value, before)
                else setDraft(before)
              }}
              onKeyDown={e => {
                if (e.key === 'Enter' || e.key === 'Escape') {
                  e.preventDefault()
                  if (e.key === 'Escape' && input) setDraft(input.before)
                  e.currentTarget.blur()
                } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
                  e.preventDefault()
                  setEntry(undefined)
                  adjust(i, Math.max(min, Math.min(max, amount + (e.key === 'ArrowUp' ? 1 : -1))))
                }
              }} />
            <button disabled={visibleLimit(amount >= max, 'count')} aria-label={t('Spend one more') + ' · ' + name}
              onClick={() => adjust(i, amount + 1)}>+</button>
          </fieldset> : s.assigned != null && <strong>{richText(amount + '₡')}</strong>}
          {input?.invalid && <span className="fundingRestriction" role="alert">{richText(min + '–' + max + '₡')}</span>}
          {s.rewards && <span className="fundingBonus">{t('Spending from this card can trigger {0}.',
            { 0: display(language.list(s.rewards.map(id => language.title({ id })))) })}</span>}
        </div>
      })}
    </div>
    <div className="fundingFooter">
      {editing && <>
        <button className="fundingClear" disabled={disabled || visibleLimit(!split.amounts.slice(at).some(Boolean), 'selection')}
          title={t('Set editable amounts to zero')} aria-description={t('Set editable amounts to zero')}
          onClick={() => { setEntry(undefined); setDraft(clearedSplit(payment)) }}>{t('Clear')}</button>
        <button className="fundingSuggested" disabled={disabled || visibleLimit(!changed, 'unchanged')}
          title={t('Use suggested split')} aria-description={t('Use suggested split')}
          onClick={() => { setEntry(undefined); setDraft(undefined) }}>{t('Suggested')}</button>
      </>}
      {editing || action ? <button className="primary" {...control(action)} disabled={disabled || visibleLimit(!action || entry?.invalid, 'input')}
        data-incomplete={left > 0 || undefined} aria-describedby={hints} aria-label={text(wholeSplit ? paymentLabel : action!.label)}
        onClick={pay}>
        <span aria-live="polite">{richText(paymentLabel)}</span>
        {left > 0 && <i aria-hidden style={{ width: (100 * (cost - left) / cost) + '%' }} />}
      </button> : <b>{richText(t('Pay {0}₡', { 0: cost }))}</b>}
    </div>
    {detail && <Modal wide close={() => inspect(undefined)}><Details card={cards[detail.id!]} face={detail} /></Modal>}
  </section>
}
