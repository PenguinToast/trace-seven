import { Fragment } from 'react'
import { counter } from '../../engine/logMessages.ts'
import { Glyph } from '../icons.tsx'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { paymentTotal, splitTemplate, trashGrip, type BreakAmount, type BreakPayment } from './breakPayment.ts'

export function Amount({ value }: { value: BreakAmount }) {
  const { translate, inline } = useLanguage()
  if (typeof value === 'number') return <span className="breakAmount">{value}₡</span>
  if (value.type === 'grip') {
    const name = translate(trashGrip(value.count))
    return <span className="breakAmount gripAmount" role="img" aria-label={name} title={name}>
      {inline('Trash {0}', { 0: <span key="hand">{value.count}<Glyph name="hand" /></span> })}
    </span>
  }
  const name = translate(counter(value.count, value.type))
  return <span className="breakAmount" role="img" aria-label={name} title={name}>
    {value.count}<StatGlyph kind={value.type} />
  </span>
}

export function Amounts({ parts }: { parts: BreakAmount[] }) {
  return <>{parts.map((value, i) =>
    <Fragment key={i}>{i > 0 && ' + '}<Amount value={value} /></Fragment>)}</>
}

export function SplitPrice({ payment }: { payment: BreakPayment }) {
  const { inline, t } = useLanguage()
  const first = payment.boost[0]
  if (typeof first !== 'number' && first.type === 'grip')
    return <>{t('+{0} strength', { 0: first.gain })}</>
  if (payment.boost.length > 1 || payment.breaks.length > 1)
    return <>{t('Strength')} <Amounts parts={payment.boost} /> · {t('Break')} <Amounts parts={payment.breaks} /></>
  return <>{inline(splitTemplate, {
    0: <Amounts key="boost" parts={payment.boost} />,
    1: <Amounts key="break" parts={payment.breaks} />,
  })}</>
}

export function TotalPrice({ payment }: { payment: BreakPayment }) {
  return <Amounts parts={paymentTotal(payment)} />
}

export function InlinePrice({ payment }: { payment: BreakPayment }) {
  const { boost, breaks } = payment
  if (boost.length !== 1 || breaks.length !== 1 || typeof boost[0] !== 'number' || typeof breaks[0] !== 'number')
    return <strong className="boostFirst"><TotalPrice payment={payment} /></strong>
  return <span className="breakSum">
    <span className="breakMath">{boost[0]}<span>+</span>{breaks[0]}<span>=</span></span>
    <strong><TotalPrice payment={payment} /></strong>
  </span>
}
