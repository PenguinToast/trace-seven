import { cards } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { IdentityImage } from '../cards/IdentityRules.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { identityName } from '../cards/names.ts'
import { sideName } from '../playerName.ts'

export function RoomIdentity({ id }: { id: string }) {
  const { t, card: localize } = useLanguage()
  const art = useCardArt()
  const card = cards[id] && localize(cards[id])
  if (!card) return null
  return <span className={'mpIdentity ' + card.side} title={card.title}>
    <span className="mpPortrait" role="img" aria-label={t(sideName(card.side))}><IdentityImage src={art(card.art)} lazy /></span>
    <span>{identityName(card.title)}</span>
  </span>
}
