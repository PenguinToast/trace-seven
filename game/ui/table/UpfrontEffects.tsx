import { useState, type ReactNode } from 'react'
import type { Action } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { UpfrontPair } from './upfrontPair.ts'
import './upfrontEffects.css'
export { upfrontPair } from './upfrontPair.ts'

export function UpfrontEffects({ pair, hint, button }: {
  pair: UpfrontPair
  hint?: Action
  button: (answer: Action, first: Action) => ReactNode
}) {
  const { t } = useLanguage()
  const [count, setCount] = useState<'one' | 'both'>('both')
  const both = t('Choose what happens first')
  const one = t('Choose one effect')
  return <div className="upfrontEffects">
    <div className="effectCount" role="group" aria-label={t('Number of effects')}>
      {(['one', 'both'] as const).map(n =>
        <button key={n} type="button" aria-pressed={count === n} onClick={() => setCount(n)}
          data-hint={count !== n && pair.choices.some(row => row[n].key === hint?.key) || undefined}>
          {n === 'one' ? t('One effect') : t('Both effects')}
        </button>)}
    </div>
    <span role="status" data-alternate={count === 'both' ? one : both}>
      <span>{count === 'both' ? both : one}</span>
    </span>
    {pair.choices.map(row => button(row[count], row.one))}
  </div>
}
