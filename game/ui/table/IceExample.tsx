import { cardLabel } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { cards } from '../../catalog.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { CardPrint } from './CardPrint.tsx'
import './iceExample.css'

// A fixed public example, independent of the cards in the live game.
export function IceExample({ rezzed }: { rezzed: boolean }) {
  const { card: localize, t } = useLanguage()
  const art = useCardArt()
  const card = localize(cards.whitespace)
  const stats = cardStats({
    uid: 'example', id: card.id, facedown: !rezzed, rezzed, strength: card.strength ?? undefined,
  }, { strength: rezzed, unrezzed: !rezzed })
  return (
    <figure className="iceExample">
      <figcaption>{t('Example')} · {rezzed ? t('Rezzed ice') + ' · ' + t('Strength') + ' ' + card.strength : t('Facedown ice')}</figcaption>
      {['Corp', 'Runner'].map(seat => (
        <div key={seat}>
          <strong>{t(seat === 'Corp' ? 'Corp sees' : 'Runner sees')}</strong>
          <div className="icebank">
            <div>
              <div className="face">
                {seat === 'Corp' || rezzed ? <>
                  <CardPrint src={art(card.art)} alt={cardLabel(card.title)} facedown={!rezzed} />
                  <CardTokens stats={stats} />
                </> : <><Sleeve /><span className="srOnly">{t('Card back')}</span></>}
              </div>
            </div>
          </div>
        </div>
      ))}
    </figure>
  )
}
