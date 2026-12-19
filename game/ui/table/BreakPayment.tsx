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

export function SplitPrice({ payment }: { payment: BreakPayment }) {
  const { inline, t } = useLanguage()
  if (typeof payment.boost !== 'number' && payment.boost.type === 'grip')
    return <>{t('+{0} strength', { 0: payment.boost.gain })}</>
  return <>{inline(splitTemplate, {
    0: <Amount key="boost" value={payment.boost} />,
    1: <Amount key="break" value={payment.breaks} />,
  })}</>
}

export function TotalPrice({ payment }: { payment: BreakPayment }) {
  return <>{paymentTotal(payment).map((value, i) =>
    <Fragment key={i}>{i > 0 && ' + '}<Amount value={value} /></Fragment>)}</>
}

export function InlinePrice({ payment }: { payment: BreakPayment }) {
  if (typeof payment.boost !== 'number' || typeof payment.breaks !== 'number')
    return <strong className="boostFirst"><TotalPrice payment={payment} /></strong>
  return <span className="breakSum">
    <span className="breakMath">{payment.boost}<span>+</span>{payment.breaks}<span>=</span></span>
    <strong><TotalPrice payment={payment} /></strong>
  </span>
}
