import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { extraPiles } from '../table/piles.ts'
import { useFaceArt } from '../table/presentation.ts'
import { abilityLimitNote } from './AbilityLimits.tsx'
import { identityName } from './names.ts'

export function ChoiceSource({ face, inspect, reacting, onBoard, suffix = '', icon = 'info' }: {
  face: Face; inspect: () => void; reacting?: boolean; onBoard?: boolean
  suffix?: string; icon?: 'info' | 'launch'
}) {
  const { t, title } = useLanguage()
  const art = useFaceArt()(face)
  const card = cards[face.id!]
  const identity = card.type === 'identity'
  const pile = !onBoard && face.otherZone ? extraPiles[face.otherZone] : undefined
  const name = title(face)
  return <button className={'bare ' + (onBoard ? 'pickContext ' : 'pickSource ') + card.side}
    data-identity-signature={identity ? face.id : undefined} data-limit-note={abilityLimitNote(face, t)}
    data-reacting={!identity && reacting || undefined} aria-haspopup="dialog"
    aria-label={t('Inspect') + ' ' + name + suffix} aria-description={pile && t(pile.title)}
    data-preview={art} onClick={inspect}>
    {art && <span className="pickPortrait" data-type={card.type} aria-hidden="true">
      <img src={art} alt="" draggable={false} />
    </span>}
    <span className="pickName">
      {identity ? identityName(name) : name}{suffix}&nbsp;<Glyph name={icon} />
      {pile && <span className="changeDestination" data-destination={face.otherZone}>
        <Glyph name={pile.icon} /> {t(pile.title)}
      </span>}
    </span>
  </button>
}
