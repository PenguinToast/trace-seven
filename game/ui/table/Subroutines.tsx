import { english, joinMessages, msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { cards } from '../../catalog.ts'
import { breakCost, canBreak } from '../../engine/breakPlan.ts'
import type { Action, BreakQuote, Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { Readout } from './Readout.tsx'
import { displayKeywords } from './keywordText.tsx'
import { definitionText, glossaryEntry, type Term } from './lessonTerms.ts'
import type { BoardControls } from './useTableControls.ts'
import { slots } from './shortcuts.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'
import { rigCopies } from './choiceLabels.ts'
import { breakPrice, fullBreakPrice } from './presentation.ts'
import { quotedPayment, splitPrice, totalPrice } from './breakPayment.ts'
import { Amount, SplitPrice, TotalPrice } from './BreakPayment.tsx'
import './subroutines.css'

type Offer = Action & { breakQuote: BreakQuote }
const none: number[] = []

// A selection is local to this decision. The board and the sidebar always
// quote the same targets, including when only part of the ice is affordable.
export function useBreakSelection(actions: Action[], chosen?: Face) {
  const [picked, pick] = useState(none)
  const offers = actions.filter((a): a is Offer => !!a.breakQuote && (!chosen || a.card === chosen.uid))
  const sources = picked.length ? offers.filter(a => canBreak(a.breakQuote, picked)) : []
  const toggle = (index: number) => pick(
    picked.includes(index) ? picked.filter(i => i !== index) : [...picked, index].sort((a, b) => a - b)
  )
  return { picked, sources, offers, pick, toggle, clear: () => pick(none) }
}

const subroutine = glossaryEntry('Subroutine')!
export function SubroutineNumber({ index, status, icon }: {
  index?: number; status: string; icon?: 'close' | 'check'
}) {
  const { locale, t } = useLanguage()
  const number = index === undefined ? undefined : index + 1
  const suffix = number ? ' ' + number : ''
  const label = locale === 'en' ? status + ' subroutine' + suffix : t('Subroutine') + suffix + ' · ' + t(status)
  return <Readout className="subNumber" localizedLabel label={label} help={subroutine.help}>
    {icon ? <Glyph name={icon} /> : number ?? <Glyph name="branch" />}
  </Readout>
}

export function IceStats({ ice }: { ice: Face }) {
  const language = useLanguage()
  const types = ice.iceTypes?.length ? ice.iceTypes.map(type => msg(type)) : [msg('Ice')]
  const stats = ice.rezzed ? joinMessages([...types, msg('Strength {0}', ice.strength ?? 0)]) : msg('Unrezzed · Subroutines off')
  return displayKeywords(language.translate(stats), undefined, language, english(stats))
}

export function SubStatus({ sub, index }: {
  sub: NonNullable<Face['subs']>[number]
  index: number
}) {
  const language = useLanguage()
  const instruction = language.translate(sub.labelMessage ?? msg('@legacy', sub.label))
  const status = sub.broken ? 'Broken' : sub.fired ? 'Fired' : 'Unbroken'
  return (
    <div className={'subRow ' + (sub.broken ? 'wasBroken' : sub.fired ? 'wasFired' : 'sub')} data-sub={index}>
      <span aria-hidden="true" className="subSheen" />
      <SubroutineNumber index={index} status={status} icon={sub.broken ? 'close' : sub.fired ? 'check' : undefined} />
      <span className="subText">{displayKeywords(instruction, undefined, language, sub.label)}</span>
    </div>
  )
}

export function Subroutines({ controls, ice, manual, disabled, keyboard }: {
  controls: BoardControls
  keyboard: TableShortcuts
  ice: Face
  manual: Action[]
  disabled: boolean
}) {
  const language = useLanguage()
  const { t: tr, translate, text } = language
  const { breaks, pressed, control } = controls
  const { picked, offers, sources, toggle, clear } = breaks
  const n = picked.length
  const multi = sources.length > 1
  const numbered = !manual.length && keyboard.binding('subs') && keyboard.group !== 'actions'
  const max = Math.max(0, ...offers.map(a => a.breakQuote.max))
  const remaining = ice.subs!.flatMap((s, i) => s.broken || s.fired ? [] : [i])
  const live = remaining.length
  const markAll = live > 3 && offers.some(a => canBreak(a.breakQuote, remaining))
  const heading = multi ? msg('Break {0} with…', n)
    : n ? joinMessages([msg('{0} selected', n), ...(n < live ? [msg('Leave {0}', live - n)] : [])])
    : max < live ? msg('Select up to {0} to break', max)
    : msg(markAll ? 'Select breaks' : 'Select subroutines to break')
  return (
    <fieldset className="breakPicker" disabled={disabled} aria-label={tr("Ice subroutines")}>
      {!manual.length && (
        <div className="breakHeading">
          <span>{displayKeywords(translate(heading), undefined, language, english(heading))}</span>
          {n ? <button className="bare" onClick={clear}>{tr('Clear')}</button>
            : markAll && <button className="bare" onClick={() => breaks.pick(remaining)}>{tr('Select all')}</button>}
        </div>
      )}
      {ice.subs!.map((sub, i) => {
        const action = manual.find(a => a.subIndex === i)
        const selected = picked.includes(i)
        const available = manual.length
          ? !!action
          : selected || offers.some(a => canBreak(a.breakQuote, max === 1 ? [i] : [...picked, i]))
        if (sub.broken || sub.fired) return <SubStatus sub={sub} index={i} key={i} />
        const terms = new Set<Term>()
        const instruction = translate(sub.labelMessage ?? msg('@legacy', sub.label))
        const line = displayKeywords(instruction, terms, language, sub.label, true)
        return (
          <div className="subChoice" key={i}>
            <button
              className="subRow"
              data-sub={i}
              data-number-key={(numbered && keyboard.keys[slots[i]] === String(i + 1)) || undefined}
              {...control(action)}
              aria-label={tr(action ? 'Break' : 'Select') + ' ' + tr('Subroutine') + ' ' + (i + 1) + ' · ' + text(instruction)}
              aria-pressed={manual.length ? undefined : selected}
              disabled={!available}
              title={available ? undefined : n ? tr('No single ability can break these together') : tr('Cannot break with this ability')}
              onClick={() => {
                if (action) pressed(action.key)
                else if (max === 1 && !selected) breaks.pick([i])
                else toggle(i)
              }}
            >
              <span aria-hidden="true" className="subSheen" />
              <span aria-hidden="true" className="subNumber">{selected ? <Glyph name="check" /> : i + 1}</span>
              <span className="subText">{line}</span>
            </button>
            <Readout className="subExplain bare" aria-label={translate(msg('Explain subroutine {0}', i + 1))}
              localizedLabel label={translate(msg('Subroutine {0}', i + 1))}
              help={<>{tr(subroutine.help)}{[...terms].filter(t => t !== subroutine).map(t => (
                <span className="subDefinition" key={t.label}><b>{tr(t.label)}</b> {definitionText(t, language)}</span>
              ))}</>}>
              <Glyph name="info" />
            </Readout>
          </div>
        )
      })}
      {!!n && <BreakOffers controls={controls} actions={sources} keyboard={keyboard} disabled={disabled} />}
    </fieldset>
  )
}

// Keep the payment and source in the same place when a row is selected.
// The board already owns the full-break shortcut, even with the rig offscreen.
export function BreakOffers({ controls, actions, keyboard, disabled }: {
  controls: BoardControls
  actions: Action[]
  keyboard: TableShortcuts
  disabled: boolean
}) {
  const { t, card, translate, text } = useLanguage()
  const n = controls.breaks.picked.length
  const verb = n ? translate(msg('Break {0}', n)) : t('Break all')
  const multi = actions.length > 1
  const copies = rigCopies(controls.v.rig)
  const payments = actions.map(a => quotedPayment(a, n))
  const sharedKey = multi && payments.some(Boolean)
  return <>
    {sharedKey && <div className="breakKey">
      {!n && <b>{verb}</b>}<span>↑ {t('Strength')} + {t('Break')}</span>
    </div>}
    <div className={'breakOffers' + (multi ? ' multi' : '')} aria-live="polite">
      {actions.map((a, i) => {
        const q = n ? a.breakQuote : undefined
        const copy = copies.get(a.card!)
        const name = card(cards[a.id!]).title + (copy ? ' #' + copy : '')
        const payment = payments[i]
        const counters = q ? breakCost(q, n).breakCounter : a.breakCounter
        const cost = payment ? totalPrice(payment) : q ? breakPrice(q, n) : fullBreakPrice(a)
        const price = cost && translate(cost)
        const math = payment && text(translate(splitPrice(payment)))
        return (
          <button
            key={a.key}
            className="breakConfirm"
            disabled={disabled}
            {...keyboard.button(n && !multi ? 'break' : undefined)}
            data-full-break={n ? undefined : a.card}
            data-extra-cost={!!(q?.price && q.otherCostMessage) || undefined}
            data-trash={cost?.key === 'Trash' || a.abilityMode === 'trash' || undefined}
            aria-label={[verb, name, price && text(price)].filter(Boolean).join(' · ')}
            title={math}
            aria-description={math}
            {...controls.preview.link(undefined, a.card)}
            onClick={e => {
              if (e.detail >= 2) return
              if (n) controls.breakSelected(a)
              else controls.pressed(a.key)
            }}
          >
            <span className="breakLabel">
              {(!multi || (!n && !sharedKey)) && <b>{verb}</b>}
              <span>{name}</span>
            </span>
            {multi && payment && typeof payment.boost === 'number' && typeof payment.breaks === 'number'
              ? <span className="breakSum">
                  <span className="breakMath">↑{payment.boost}<span>+</span>{payment.breaks}<span>=</span></span>
                  <strong><TotalPrice payment={payment} /></strong>
                </span>
              : <strong className={multi && payment ? 'boostFirst' : undefined}>
                  {payment ? <TotalPrice payment={payment} /> : multi && counters && !a.creditCost
                    ? <Amount value={counters} /> : price}
                </strong>}
            {payment && !multi && <span className="breakMath"><SplitPrice payment={payment} /></span>}
          </button>
        )
      })}
    </div>
  </>
}
