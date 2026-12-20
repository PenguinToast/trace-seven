import { cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import type { DisplayText } from '../i18n/slots.ts'
import type { NativeDisabled } from '../disabled.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { AbilityGrid } from './AbilityGrid.tsx'
import { english, joinMessages, msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { type MouseEvent, type ReactNode, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { AbilityButton, readSource } from './AbilityButton.tsx'
import { sharedAbilitySource } from './abilitySources.ts'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { richText } from '../richText.tsx'
import { StrengthReadout } from '../cards/CardTokens.tsx'
import { breakCost, canBreak } from '../../engine/breakPlan.ts'
import type { Action, BreakQuote, Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { Readout } from './Readout.tsx'
import { displayKeywords } from './keywordText.tsx'
import { definitionText, glossaryEntry, type Term } from './lessonTerms.ts'
import type { BoardControls } from './useTableControls.ts'
import { slots } from './shortcuts.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'
import { cardLocations, rigCopies } from './choiceLabels.ts'
import { breakPrice, fullBreakPrice } from './presentation.ts'
import { quotedPayment, splitPrice, totalPrice } from './breakPayment.ts'
import { InlinePrice } from './BreakPayment.tsx'
import './subroutines.css'

type Offer = Action & { breakQuote: BreakQuote }
const none: number[] = []

// A selection is local to this decision. The board and the sidebar always
// quote the same targets, including when only part of the ice is affordable.
export function useBreakSelection(actions: Action[] | undefined, chosen?: Face) {
  const [picked, pick] = useState(none)
  return useMemo(() => {
    const offers = (actions ?? []).filter((a): a is Offer => !!a.breakQuote && (!chosen || a.card === chosen.uid))
    const sources = picked.length ? offers.filter(a => canBreak(a.breakQuote, picked)) : []
    const toggle = (index: number) => pick(
      picked.includes(index) ? picked.filter(i => i !== index) : [...picked, index].sort((a, b) => a - b)
    )
    return { picked, sources, offers, pick, toggle, clear: () => pick(none) }
  }, [actions, chosen, picked])
}

const subroutine = glossaryEntry('Subroutine')!
export function SubroutineNumber({ index, status, icon }: {
  index?: number; status: string; icon?: 'close' | 'check'
}) {
  const { locale, t } = useLanguage()
  const number = index === undefined ? undefined : index + 1
  const suffix = number ? ' ' + number : ''
  const label = locale === 'en' ? status + ' subroutine' + suffix : t('Subroutine') + suffix + ' · ' + t(catalogKey(status))
  return <Readout className="subNumber" localizedLabel label={label} help={subroutine.help}>
    {icon ? <Glyph name={icon} /> : number ?? <Glyph name="branch" />}
  </Readout>
}

export function IceStats({ ice }: { ice: Face }) {
  const language = useLanguage()
  const types = ice.iceTypes?.length ? ice.iceTypes.map(type => msg(catalogKey(type))) : [msg('Ice')]
  const stats = ice.rezzed ? joinMessages(types) : msg('Unrezzed · Subroutines off')
  return <>{displayKeywords(language.translate(stats), undefined, language, english(stats))}
    {ice.rezzed && ice.strength !== undefined && <> · <StrengthReadout face={ice} /></>}
  </>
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

export function SubroutineChoice({ sub, index: i, verb, action, controls, selected, disabled,
  unavailable, numbered, note, description, preview, resolved, onSelect }: {
  index: number
  sub: NonNullable<Face['subs']>[number]
  verb: string
  action?: Action
  controls: BoardControls
  selected?: boolean
  disabled: NativeDisabled
  unavailable?: DisplayText
  numbered?: boolean
  note?: ReactNode
  description?: string
  preview?: 'break' | 'broken' | 'fired'
  resolved?: 'Broken' | 'Fired'
  onSelect: (event: MouseEvent) => void
}) {
  const language = useLanguage()
  const { t: tr, translate, text } = language
  const terms = new Set<Term>()
  const instruction = translate(sub.labelMessage ?? msg('@legacy', sub.label))
  const line = displayKeywords(instruction, terms, language, sub.label, true)
  const label = verb + ' ' + tr('Subroutine') + ' ' + (i + 1) + ' · ' + text(instruction)
  const body = <>
    <span aria-hidden="true" className="subSheen" />
    <span aria-hidden="true" className="subNumber">{selected ? <Glyph name="check" /> : i + 1}</span>
    <span className="subText">{line}</span>
    {note}
  </>
  return (
    <div className="subChoice" data-preview-state={preview}>
      {resolved ? <div className={'subRow was' + resolved} data-sub={i} role="group"
        aria-label={translate(msg('Subroutine {0}', i + 1))}>
        {body}
      </div> : unavailable ? <DisabledButton className="subRow" data-sub={i} label={label}
        reason={unavailable}>
        {body}
      </DisabledButton> : <button
        className="subRow"
        data-sub={i}
        data-number-key={numbered || undefined}
        {...controls.control(action)}
        aria-label={label}
        aria-description={description}
        aria-pressed={selected}
        disabled={disabled}
        onClick={onSelect}
      >{body}</button>}
      <Readout className="subExplain bare" aria-label={translate(msg('Explain subroutine {0}', i + 1))}
        localizedLabel label={translate(msg('Subroutine {0}', i + 1))}
        help={<>{tr(catalogKey(subroutine.help))}{[...terms].filter(t => t !== subroutine).map(t => (
          <span className="subDefinition" key={t.label}><b>{tr(catalogKey(t.label))}</b> {definitionText(t, language)}</span>
        ))}</>}>
        <Glyph name="info" />
      </Readout>
    </div>
  )
}

export function Subroutines({ controls, ice, manual, full, other, disabled, keyboard }: {
  controls: BoardControls
  keyboard: TableShortcuts
  ice: Face
  manual: Action[]
  full: Action[]
  other: Action[]
  disabled: NativeDisabled
}) {
  const language = useLanguage()
  const { t: tr, translate } = language
  const { breaks, pressed } = controls
  const { picked, offers, sources, toggle, clear } = breaks
  const n = picked.length
  const numbered = !manual.length && keyboard.binding('subs') && keyboard.group !== 'actions'
  const max = Math.max(0, ...offers.map(a => a.breakQuote.max))
  const remaining = ice.subs!.flatMap((s, i) => s.broken || s.fired ? [] : [i])
  const live = remaining.length
  const markAll = live > 3 && offers.some(a => canBreak(a.breakQuote, remaining))
  // Full and selective abilities can arrive in different engine orders.
  // Keep the same installed copy under the pointer. Extra choices (including
  // a separate trash ability on the same card) follow the shared sources.
  const rank = (a: Action) => {
    const index = full.findIndex(f => f.card === a.card && a.abilityMode !== 'trash')
    const extra = other.findIndex(o => o.key === a.key)
    return index >= 0 ? index : full.length + (extra >= 0 ? extra : other.length)
  }
  const actions = n ? sources.toSorted((a, b) => rank(a) - rank(b)) : full
  const prices = useBreakPrices(controls, actions, live, full)
  const batches = n && !actions.length ? offers.filter(a => a.breakQuote.fixedBatch && canBreak(a.breakQuote, picked, true)) : []
  const missing = Math.min(...batches.map(({ breakQuote: q }) => Math.min(q.max - n, q.per - n % q.per)))
  const heading = batches.length ? missing === 1 ? msg('Select one more subroutine') : msg('Select {0} more', missing)
    : full.length || prices.entries.length > 1 ? prices.effect
    : n ? joinMessages([msg('{0} selected', n), ...(n < live ? [msg('Leave {0}', live - n)] : [])])
    : max < live ? msg('Select up to {0} to break', max)
    : msg(markAll ? 'Select breaks' : 'Select subroutines to break')
  const paid = manual.find(a => a.paidSub)?.paidSub
  const cost = paid && translate(joinMessages([msg('Break'), msg('{0}₡', paid.price)]))
  const paidRows = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    // On a short screen the already broken rows can fill the whole pane.
    // Reveal a priced row once, then keep the player's scroll on repeats.
    const pane = paidRows.current
    const first = pane?.querySelector('button.subRow[data-action]')
    if (!pane || !first) return
    const box = pane.getBoundingClientRect(), row = first.getBoundingClientRect()
    if (row.bottom > box.bottom) pane.scrollTop += row.top - box.top
  }, [paid?.ice])
  const picker = (
    <fieldset className="breakPicker" disabled={!controls.repeatOffer && disabled} aria-label={tr("Ice subroutines")}>
      {!manual.length && (
        <div className="breakHeading" data-full={!!full.length || undefined}>
          <span>{displayKeywords(translate(heading), undefined, language, english(heading))}</span>
          {n ? <button className="bare" onClick={clear} disabled={disabled}>{tr('Clear')}</button>
            : markAll && <button className="bare markAll" disabled={disabled} onClick={() => breaks.pick(remaining)} aria-label={tr('Select all')}>
              <span>{tr('Select all')}</span>
              <span aria-hidden="true"><Glyph name="check" /> {tr('All')}</span>
            </button>}
          {prices.sharedKey && <CostHelp entries={prices.entries} />}
        </div>
      )}
      {ice.subs!.map((sub, i) => {
        const action = manual.find(a => a.subIndex === i || a.paidSub?.eligible.includes(i))
        const selected = picked.includes(i)
        const available = manual.length
          ? !!action
          : selected || offers.some(a => canBreak(a.breakQuote, max === 1 ? [i] : [...picked, i], true))
        const resolved = sub.broken ? 'Broken' : sub.fired ? 'Fired' : undefined
        if (resolved && !paid) return <SubStatus sub={sub} index={i} key={i} />
        return <SubroutineChoice key={i} index={i} sub={sub} controls={controls} action={action}
          resolved={resolved}
          numbered={!!numbered && keyboard.keys[slots[i]] === String(i + 1)}
          selected={manual.length ? undefined : selected} disabled={disabled}
          verb={tr(action ? 'Break' : 'Select')}
          note={cost && (resolved || action?.paidSub) && <span className="subBreakPrice">
            <span aria-hidden={resolved ? true : undefined}>{richText(cost)}</span>
            <span aria-hidden={resolved !== 'Broken' || undefined}>{tr('Broken')}</span>
            <span aria-hidden={resolved !== 'Fired' || undefined}>{tr('Fired')}</span>
          </span>}
          description={action?.paidSub && cost && language.text(cost)}
          unavailable={available ? undefined : tr(n ? 'No single ability can break these together' : 'Cannot break with this ability')}
          onSelect={() => {
            if (action?.paidSub) pressed(action.key, false, { breakPlan: { ice: ice.uid, subs: [i] } })
            else if (action) pressed(action.key)
            else if (max === 1 && !selected) breaks.pick([i])
            else toggle(i)
          }} />
      })}
      {!!(actions.length || other.length) && <BreakButtons controls={controls} prices={prices} keyboard={keyboard} disabled={disabled}
        heading={controls.chosen} other={other.filter(o => !actions.some(a => a.key === o.key))} />}
    </fieldset>
  )
  return paid ? <div className="paidSubScroll" ref={paidRows}>{picker}</div> : picker
}

function useBreakPrices(controls: BoardControls, actions: Action[], live?: number, full: Action[] = []) {
  const { title, translate, text } = useLanguage()
  const n = controls.breaks.picked.length
  const effect = n || live === 1 ? msg('Break {0}', n || 1) : msg('Break all')
  const source = useMemo(() => {
    const locations = cardLocations(controls.v)
    const installed = [...locations.values()].filter(s => s.face.hostedState === 'installed')
    const copies = rigCopies([...controls.v.rig, ...installed.map(s => s.face)])
    return (a: Action) => {
      const face = locations.get(a.card!)?.face ?? { id: a.id, uid: a.card! }
      const copy = copies.get(a.card!)
      return { face, copy, name: cardLabel(title(face)) + (copy ? ' #' + copy : '') }
    }
  }, [controls.v, title])
  function quote(a: Action, n: number) {
    const q = n ? a.breakQuote : undefined
    const payment = quotedPayment(a, n)
    const counters = q ? breakCost(q, n).breakCounter : a.breakCounter
    const cost = payment ? totalPrice(payment) : q ? breakPrice(q, n) : fullBreakPrice(a)
    const price = cost && translate(cost)
    const math = payment && text(translate(splitPrice(payment)))
    const amount = payment ? <InlinePrice payment={payment} />
      : <strong>{counters && !a.creditCost
          ? translate(msg(counters.type === 'virus' ? '{0} virus' : '{0} power', counters.count))
          : price && richText(price)}</strong>
    return { payment, cost, price, math, amount }
  }
  const entries = actions.map(a => {
    // Keep room for the full price as translated units wrap or a digit
    // disappears. The reserve is invisible and excluded from speech.
    const original = n && a.abilityMode !== 'trash' ? full.find(f => f.card === a.card) : undefined
    return { a, ...source(a), ...quote(a, n), fullKey: original?.key ?? a.key,
      reserve: original && quote(original, 0) }
  })
  return { entries, n, source, effect, verb: translate(effect), sharedKey: entries.some(e => e.payment) }
}

type Prices = ReturnType<typeof useBreakPrices>

// Measure the translated label against the space left by the verb and Clear.
// The text keeps its intrinsic width even while the info icon is showing.
function CostHelp({ entries }: { entries: Prices['entries'] }) {
  const { t, text } = useLanguage()
  const label = t('Strength') + ' + ' + t('Break')
  const slot = useRef<HTMLSpanElement>(null)
  const caption = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const space = slot.current!, content = caption.current!
    const fit = () => space.toggleAttribute('data-icon', content.getBoundingClientRect().width > space.getBoundingClientRect().width)
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(space)
    observer.observe(content)
    return () => observer.disconnect()
  }, [])
  return <span className="costSlot" ref={slot}>
    <Readout className="bare costHelp" localizedLabel label={'↑ ' + label} heading={label} help={<>
      {entries.map(({ a, name, price, payment, math }) => (
        <span className="costDetail" key={a.key}>
          <b>{name}</b>
          {price && (!payment || typeof payment.boost === 'number' && typeof payment.breaks === 'number') && ' · ' + text(price)}
          {math && <span>{math}</span>}
        </span>
      ))}
    </>}>
      <span className="legendText" ref={caption}>{label}</span><Glyph name="info" />
    </Readout>
  </span>
}

type ButtonProps = { controls: BoardControls; keyboard: TableShortcuts; disabled: NativeDisabled; other: Action[]; heading?: Face }

export function BreakOffers({ actions, live, ...props }: ButtonProps & { actions: Action[]; live?: number }) {
  const prices = useBreakPrices(props.controls, actions, live)
  const common = sharesBreakVerb(prices, props.other)
  return <div className="breakGroup">
    {(prices.sharedKey || common) && <div className="breakKey">
      {common && <b>{prices.verb}</b>}
      {prices.sharedKey && <CostHelp entries={prices.entries} />}
    </div>}
    <BreakButtons {...props} prices={prices} />
  </div>
}

// Different modes on the same card or a mixed set of run abilities
// must retain their verbs. All other quotes share the selected count.
function sharesBreakVerb({ entries }: Prices, other: Action[]) {
  return !other.length && entries.length >= 2 &&
    new Set(entries.map(e => e.face.uid)).size === entries.length
}

function BreakButtons({ controls, prices, keyboard, disabled, other, heading }: ButtonProps & { prices: Prices }) {
  const { text, label, locale } = useLanguage()
  const { n, verb, entries } = prices
  const extra = other.map(a => ({ a, ...prices.source(a) }))
  const offers = [...entries, ...extra]
  const sources = offers.map(e => e.face)
  const shared = sharedAbilitySource(heading ? [heading, ...sources] : sources)
  const commonVerb = sharesBreakVerb(prices, other)
  // Only these offers hide the changing verb and reserve a full price per
  // copy. Reprice them in place. Extra modes still need their own sizing.
  const reservedQuotes = commonVerb && entries.every(e => (n ? e.reserve : e)?.price != null) &&
    new Set(entries.map(e => e.fullKey)).size === entries.length
    ? JSON.stringify([locale, entries.map(e => [e.fullKey, e.name, (e.reserve ?? e).price, (e.reserve ?? e).payment])])
    : undefined
  return <>
    {shared && shared.uid !== heading?.uid &&
      <ChoiceSource face={shared} copy={offers[0].copy} onBoard inspect={() => readSource(controls, shared)} />}
    <AbilityGrid className="breakOffers" reservedQuotes={reservedQuotes} aria-live="polite">
      {entries.map(({ a, face, name, copy, amount, fullKey, reserve, cost, price, math }) => {
        return (
          <AbilityButton key={reservedQuotes ? fullKey : a.key} controls={controls} face={face} copy={copy} shared={!!shared} verb={verb}
            price={<span className="quoteSlot">
              <span>{amount}</span>{reserve && <span aria-hidden="true">{reserve.amount}</span>}
            </span>}
            className="breakConfirm" disabled={disabled}
            {...keyboard.button(entries.length === 1 && (n || a.gripBreak) ? 'break' : controls.runKey(a))}
            {...controls.control(a)} data-kind={a.kind}
            data-full-break={n ? undefined : a.card}
            data-shared-break={commonVerb || undefined}
            data-trash={cost?.key === 'Trash' || a.abilityMode === 'trash' || undefined}
            aria-label={[verb, name, price && text(price)].filter(Boolean).join(' · ')}
            aria-description={math}
            aria-haspopup={a.gripBreak ? 'dialog' : undefined}
            onClick={e => {
              if (e.detail >= 2) return
              if (!n && a.gripBreak) controls.startGrip(a, a.gripBreak.eligible)
              else if (n) controls.breakSelected(a)
              else controls.pressed(a.key)
            }} />
        )
      })}
      {extra.map(({ a, face, copy }) => {
        const q = a.breakQuote
        const terms = a.terms ?? (q?.breakCounter && a.breakCount ? {
          effect: msg('Break {0}', a.breakCount), cost: msg(q.breakCounter.type === 'virus' ? '{0} virus' : '{0} power', q.breakCounter.count),
          cue: undefined, detail: undefined,
        } : undefined)
        return <AbilityButton key={a.key} controls={controls} face={face} copy={copy} shared={!!shared}
          terms={terms} verb={!terms ? richText(label(a)) : undefined}
          className="runAbility" data-run-ability={face.uid} data-kind={a.kind} {...controls.control(a)}
          data-trash={terms?.cue === 'trash' || a.abilityMode === 'trash' || undefined}
          blocked={n ? { terms: terms ?? { effect: a.labelMessage ?? msg('@legacy', a.label) },
            reason: msg('Clear the selected subroutines to use this ability.') } : undefined}
          disabled={controls.repeatOffer !== a && disabled}
          onClick={e => {
            if (e.detail < 2 || controls.repeatOffer === a) controls.pressed(a.key)
          }} />
      })}
    </AbilityGrid>
  </>
}
