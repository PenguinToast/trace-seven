import { useCardArt } from './artwork.ts'
import type { Card } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { searchCards } from '../workshop/search.ts'
import { PrintedRules } from './PrintedRules.tsx'

export function IdentityArt({ card, inspect }: { card: Card; inspect: () => void }) {
  const cardArt = useCardArt()
  return <button className="identityArt" data-preview={cardArt(card.art)} aria-label={'Inspect ' + card.title}
    aria-haspopup="dialog" onClick={inspect}>
    <img loading="lazy" src={cardArt(card.art)} alt="" />
    <Glyph name="info" />
  </button>
}

export function IdentityRules({ card, query = '' }: { card: Card; query?: string }) {
  return <>
    <div className="rulesText printedRules"><PrintedRules id={card.id} rules={card.text} /></div>
    {card.faces.length > 0 && <details open={!!query && !searchCards(query, [{ ...card, faces: [] }]).length}>
      <summary>{card.faces.length === 1 ? 'Other side' : card.faces.length + ' other faces'}</summary>
      {card.faces.map((face, i) => <div key={face.title}>
        <strong data-preview={face.art}>{face.title}</strong>
        <div className="rulesText printedRules"><PrintedRules id={card.id} face={i + 1} rules={face.text} /></div>
      </div>)}
    </details>}
  </>
}
