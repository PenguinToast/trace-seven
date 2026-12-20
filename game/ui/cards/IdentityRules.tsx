import { cardLabel } from './names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from './artwork.ts'
import type { Card } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { searchCards } from '../workshop/search.ts'
import { PrintedRules } from './PrintedRules.tsx'

// Start the entrance when this portrait has pixels to show, even when
// the browser deferred its request until the seat scrolled into view.
export function IdentityImage({ src, lazy }: { src: string; lazy?: boolean }) {
  return <img key={src} src={src} loading={lazy ? 'lazy' : undefined} alt=""
    onLoad={event => { event.currentTarget.dataset.ready = '' }} />
}

export function IdentityArt({ card, inspect }: { card: Card; inspect: () => void }) {
  const cardArt = useCardArt()
  const { card: localize, t } = useLanguage()
  const src = cardArt(card.art)
  return <button className="identityArt" data-preview={src} aria-label={t('Inspect') + ' ' + cardLabel(localize(card).title)}
    aria-haspopup="dialog" onClick={inspect}>
    <IdentityImage src={src} lazy />
    <Glyph name="info" />
  </button>
}

export function IdentityRules({ card, query = '' }: { card: Card; query?: string }) {
  const language = useLanguage()
  const { card: localize, t } = language
  return <>
    <div className="rulesText printedRules"><PrintedRules id={card.id} rules={card.text} /></div>
    {card.faces.length > 0 && <details open={!!query && !searchCards(query, [{ ...card, faces: [] }], language).length}>
      <summary>{card.faces.length === 1 ? t('Other side') : t('Other face') + ' ×' + card.faces.length}</summary>
      {card.faces.map((face, i) => <div key={face.art}>
        <strong data-preview={face.art}>{cardLabel(localize(card).faces[i].title)}</strong>
        <div className="rulesText printedRules"><PrintedRules id={card.id} face={i + 1} rules={face.text} /></div>
      </div>)}
    </details>}
  </>
}
