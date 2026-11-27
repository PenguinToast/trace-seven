import { cards } from '../../catalog.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { Mark } from '../shared.tsx'
import './iceExample.css'

// A fixed public example, independent of the cards in the live game.
export function IceExample({ rezzed }: { rezzed: boolean }) {
  const card = cards.whitespace
  const stats = cardStats({
    uid: 'example', id: card.id, facedown: !rezzed, rezzed, strength: card.strength ?? undefined,
  }, { strength: rezzed, unrezzed: !rezzed })
  return (
    <figure className="iceExample">
      <figcaption>Example · {rezzed ? 'Rezzed ice · Strength ' + card.strength : 'Facedown ice'}</figcaption>
      {['Corp', 'Runner'].map(seat => (
        <div key={seat}>
          <strong>{seat} sees</strong>
          <div className="icebank">
            <div>
              <div className="face">
                {seat === 'Corp' || rezzed ? <>
                  <img className="cardart" src={card.art} alt={card.title} data-facedown={!rezzed || undefined} />
                  <CardTokens stats={stats} />
                </> : <div className="cardback" role="img" aria-label="Card back"><Mark /></div>}
              </div>
            </div>
          </div>
        </div>
      ))}
    </figure>
  )
}
