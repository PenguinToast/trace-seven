import { useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react'
import type { Action } from '../../types.ts'
import type { Message } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { visibleLimit } from '../disabled.ts'
import { richText } from '../shared.tsx'
import { observeLayout } from './observeLayout.ts'
import type { amountOffers } from './amountOffers.ts'
import './tracePanel.css'
import './amountChoices.css'

export function AmountChoices({ menu, button }: {
  menu: NonNullable<ReturnType<typeof amountOffers>>
  button: (action: Action, label?: Message, main?: boolean) => ReactNode
}) {
  const { t, translate } = useLanguage()
  const { options, alternatives, initial, caption, indices, hole, discount } = menu
  const [key, select] = useState<string | undefined>(initial)
  const [edit, type] = useState<string>()
  const shell = useRef<HTMLDivElement>(null)
  const [width, resize] = useState(0)
  useLayoutEffect(() => {
    const node = shell.current!
    return observeLayout(() => resize(node.clientWidth), node)
  }, [])
  const heading = useId(), label = t('Choose a number')
  const last = options.length - 1
  const min = options[0].amount, max = options[last].amount
  // Reserve room for both the zero-cost consequence and the largest
  // payment. Let the browser wrap them without measuring on every edit.
  const sizes = useMemo(() => last > 0 && [options[0], options[last]].map(({ action, amount }) =>
    <span key={amount} className="amountSize" aria-hidden="true">
      {richText(translate(caption(amount, action) ?? action.labelMessage!))}
    </span>), [options, last, caption, translate])
  const typed = edit?.normalize('NFKC')
  const selection = typed === undefined ? key : /^\d+$/.test(typed) ? Number(typed) : undefined
  const index = selection === undefined ? -1 : indices.get(selection) ?? -1
  const current = options[index]
  const prompt = menu.heading?.(current?.amount)
  const invalid = edit !== undefined && !current
  const segments = !last || width >= 2 + options.length * Math.max(44, 10 * String(max).length + 8)

  function choose(i: number) {
    type(undefined)
    select(options[i].action.key)
  }
  // Move through the legal offers. Neither dragging, typing nor changing
  // layout submits an action. Invalid text cannot silently pay an old amount.
  function navigate(e: KeyboardEvent, from = index) {
    const next = e.key === 'Home' ? 0 : e.key === 'End' ? last :
      e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? Math.max(0, from - 1) :
      e.key === 'ArrowRight' || e.key === 'ArrowUp' ? Math.min(last, from + 1) : undefined
    if (next === undefined) return
    e.preventDefault()
    e.stopPropagation()
    choose(next)
    if (segments) shell.current?.querySelectorAll<HTMLButtonElement>('.amountSegments button')[next]?.focus()
  }

  // Above three pixels per division every legal value gets its own notch.
  // With hundreds of choices show major divisions and keep one-step keys.
  const space = Math.max(1, width - 76)
  const interval = last * 3 <= space ? 1 : 10 ** Math.ceil(Math.log10(last * 3 / space))
  const groupedHole = interval > 1 && hole !== undefined
  const end = last + Number(groupedHole)
  const at = current ? groupedHole ? current.amount - min : index : 0
  function slide(position: number) {
    choose(groupedHole && position + min > hole ? position - 1 : position)
  }
  const percent = (n: number) => 100 * n / Math.max(1, end) + '%'
  return <div className="amountChoices" ref={shell}>
    <div role="group" aria-labelledby={prompt || discount ? heading : undefined}>
      {(prompt || discount > 0) && <div id={heading} className="amountHeading">
        {prompt ? richText(translate(prompt)) : 'X'}
        {discount > 0 && <strong>{richText('−' + discount + '₡')}</strong>}
      </div>}
      {last === 0 && current ? null : segments ?
        <div className="amountSegments" role="group" aria-label={label}>
          {current && <i aria-hidden="true" style={{ width: 100 / options.length + '%',
            transform: 'translateX(' + index * 100 + '%)' }} />}
          {options.map(({ amount, action }, i) =>
            <button type="button" key={action.key} aria-pressed={i === index}
              aria-label={t('Choose {amount}', { amount })} onKeyDown={e => navigate(e, i)}
              onClick={() => choose(i)}>{amount}</button>)}
        </div> :
        <div className="amountRail">
          <div className="amountTrack">
            <div className="traceMeter" aria-hidden="true" data-typing={edit !== undefined || undefined} style={{
              '--cell': percent(interval),
              '--division': space * interval >= end * 7 ? '2px' : '1px',
            } as CSSProperties}>
              {current && <i style={{ transform: 'scaleX(' + at / end + ')' }} />}
              <span />
              {current && <b style={{ transform: 'translateX(' + percent(at) + ')' }} />}
            </div>
            <div className="amountBounds" aria-hidden="true">
              <span>{min}</span>{interval > 1 && <span>×{interval}</span>}
              {hole !== undefined && <span>≠ {hole}</span>}<span>{max}</span>
            </div>
            <input type="range" min={0} max={end} step={1} value={at} aria-label={label}
              aria-valuetext={current ? String(current.amount) : label}
              onChange={e => slide(e.currentTarget.valueAsNumber)}
              onPointerUp={e => { if (!current) slide(e.currentTarget.valueAsNumber) }}
              onKeyDown={e => navigate(e)} />
          </div>
          <input type="text" className="amountEntry" inputMode="numeric" role="spinbutton"
            value={edit ?? current?.amount ?? ''} autoComplete="off" placeholder="—"
            aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={current?.amount}
            aria-invalid={invalid || undefined} onFocus={e => e.currentTarget.select()}
            onChange={e => type(e.currentTarget.value)}
            onBlur={() => { if (edit !== undefined && current) choose(index) }}
            onKeyDown={e => {
              if (e.key === 'ArrowUp' || e.key === 'ArrowDown') navigate(e)
              else if (e.key === 'Escape' || e.key === 'Enter') {
                e.preventDefault()
                e.stopPropagation()
                if (e.key === 'Escape') type(undefined)
                else if (current) shell.current?.querySelector<HTMLButtonElement>('.amountSubmit button')?.focus()
              }
            }} />
        </div>}
      <div className="amountSubmit" aria-live="polite" aria-atomic="true"
        onKeyDown={e => { if (e.repeat && e.key === 'Enter') e.preventDefault() }}>
        {sizes}
        {current ? button(current.action, caption(current.amount, current.action), true)
          : <button type="button" className="panelCommand" disabled={visibleLimit(!current, 'input')}>
              {label}{invalid && ' · ' + min + '–' + max}
            </button>}
      </div>
    </div>
    {alternatives.map(a => button(a))}
  </div>
}
