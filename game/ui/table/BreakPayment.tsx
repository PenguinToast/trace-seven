import { Fragment } from 'react'
import { counter } from '../../engine/logMessages.ts'
import type { CounterCost } from '../../types.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { paymentTotal, splitTemplate, type BreakPayment } from './breakPayment.ts'

export function Amount({ value }: { value: number | CounterCost }) {
  const { translate } = useLanguage()
  if (typeof value === 'number') return <span className="breakAmount">{value}₡</span>
  const name = translate(counter(value.count, value.type))
  return <span className="breakAmount" role="img" aria-label={name} title={name}>
    {value.count}<StatGlyph kind={value.type} />
  </span>
}

export function SplitPrice({ payment }: { payment: BreakPayment }) {
  const { inline } = useLanguage()
  return <>{inline(splitTemplate, {
    0: <Amount key="boost" value={payment.boost} />,
    1: <Amount key="break" value={payment.breaks} />,
  })}</>
}

export function TotalPrice({ payment }: { payment: BreakPayment }) {
  return <>{paymentTotal(payment).map((value, i) =>
    <Fragment key={i}>{i > 0 && ' + '}<Amount value={value} /></Fragment>)}</>
}
