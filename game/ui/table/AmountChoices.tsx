import { useId, useState, type ReactNode } from 'react'
import type { Action } from '../../types.ts'
import type { Message } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { visibleLimit } from '../disabled.ts'
import { Select } from '../Select.tsx'
import type { amountOffers } from './amountOffers.ts'
import './amountChoices.css'

export function AmountChoices({ menu, button }: {
  menu: NonNullable<ReturnType<typeof amountOffers>>
  button: (action: Action, label?: Message, main?: boolean) => ReactNode
}) {
  const { t } = useLanguage()
  const { options, alternatives, initial, replaces, caption } = menu
  const [key, select] = useState(initial)
  const heading = useId()
  const index = Math.max(options.findIndex(o => o.action.key === key), 0)
  const current = options[index]
  const last = options.length - 1
  // Step only between offered amounts. A restriction may leave holes, and
  // choosing an amount must never itself send a payment or replace a breach.
  function step(i: number, symbol?: string) {
    const entry = options[i]
    const label = symbol === '−' ? t('Previous amount') : symbol === '+' ? t('Next amount')
      : t('Choose {amount}', { amount: entry.amount })
    return <button type="button" aria-label={label}
      disabled={visibleLimit(!entry || i === index, 'position')}
      onClick={() => select(entry.action.key)}>{symbol ?? entry.amount}</button>
  }
  return <div className="amountChoices">
    {alternatives.map(a => button(a))}
    <div role="group" aria-labelledby={replaces ? heading : undefined}>
      {replaces && <div id={heading} className="amountHeading">{t('Instead of breaching')}</div>}
      {last < 2 ? options.map(({ action, amount }) => button(action, caption(amount, action))) : <>
        <div className="amountStep">
          {step(0)}
          {step(index - 1, '−')}
          <Select aria-label={t('Choose a number')} value={current.action.key} onChange={e => select(e.target.value)}>
            {options.map(({ amount, action }) => <option key={action.key} value={action.key}>{amount}</option>)}
          </Select>
          {step(index + 1, '+')}
          {step(last)}
        </div>
        <div className="amountSubmit" aria-live="polite" aria-atomic="true">
          {button(current.action, caption(current.amount, current.action), true)}
        </div>
      </>}
    </div>
  </div>
}
