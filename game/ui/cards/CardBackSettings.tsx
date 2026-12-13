import { useId } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { cardBacks, type CardBack } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { Sleeve } from './Sleeve.tsx'
import './cardBackSettings.css'

export type BackChoice = {
  current: CardBack
  select: (name: CardBack) => void
  status: string
}

export function BackGallery({ current, select, status, side }: BackChoice & { side?: Side }) {
  const { t } = useLanguage()
  const group = useId()
  return (
    <fieldset className="backPicker" aria-label={t('Your card back')}>
      <p>{t('Opponents and spectators see this on your cards. Each match keeps the back you start with.')}</p>
      <div className="backGallery">
        {cardBacks.map(back => (
          <label key={back}>
            <input type="radio" name={group} checked={current === back} onChange={() => select(back)} />
            <Sleeve side={side} back={back} />
            <span>{current === back && <Glyph name="check" />}{t(back)}</span>
          </label>
        ))}
      </div>
      {status && <small role="status">{status}</small>}
    </fieldset>
  )
}

export function CardBackSettings(choice: BackChoice) {
  const { t } = useLanguage()
  return (
    <details className="backSettings">
      <summary>
        <Sleeve back={choice.current} />
        {t('Your card back')}
        <span className="backName">{t(choice.current)}</span>
        <Glyph name="chevron" />
      </summary>
      <BackGallery {...choice} />
    </details>
  )
}
