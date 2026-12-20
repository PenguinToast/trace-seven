import { cards } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { IdentityImage } from '../cards/IdentityRules.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { cardLabel, identityName } from '../cards/names.ts'
import { sideName } from '../playerName.ts'
import { Glyph, type IconName } from '../icons.tsx'
import type { RoomInfo } from '../../protocol.ts'

export function RoomCover({ identities, icon }: { identities: RoomInfo['identities']; icon: IconName }) {
  const art = useCardArt()
  const pair = [identities?.corp, identities?.runner].flatMap(id => id && cards[id] ? [cards[id]] : [])
  return <span className="mpCover" aria-hidden="true">
    {pair.length ? pair.map(card => <span key={card.id}>
      <IdentityImage src={art(card.art)} lazy />
    </span>) : <Glyph name={icon} />}
  </span>
}

export function RoomIdentity({ id, listing }: { id: string; listing?: boolean }) {
  const { t, card: localize } = useLanguage()
  const art = useCardArt()
  const card = cards[id] && localize(cards[id])
  if (!card) return null
  return <span className={'mpIdentity ' + card.side} title={cardLabel(card.title)}>
    <span className={listing ? 'mpSide' : 'mpPortrait'} role="img" aria-label={t(sideName(card.side))}>
      {listing ? <Glyph name={card.side} /> : <IdentityImage src={art(card.art)} lazy />}
    </span>
    <span>{identityName(card.title)}</span>
  </span>
}
