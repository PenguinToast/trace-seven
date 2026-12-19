import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { extraPiles } from '../table/piles.ts'
import { useFaceArt } from '../table/presentation.ts'
import { CopyBadge } from '../table/AbilityButton.tsx'
import { abilityLimitNote } from './AbilityLimits.tsx'
import { compactName } from './names.ts'

export function ChoiceSource({ face, copy, inspect, reacting, onBoard, showPile = !onBoard, suffix = '', icon = 'info' }: {
  face: Face; inspect: () => void; reacting?: boolean; onBoard?: boolean; showPile?: boolean
  suffix?: string; icon?: 'info' | 'launch'; copy?: number
}) {
  const { t, title } = useLanguage()
  const art = useFaceArt()(face)
  const card = cards[face.id!]
  const identity = card.type === 'identity'
  const pile = showPile && face.otherZone ? extraPiles[face.otherZone] : undefined
  const name = title(face)
  return <button className={'bare ' + (onBoard ? 'pickContext ' : 'pickSource ') + card.side}
    data-identity-signature={identity ? face.id : undefined} data-limit-note={abilityLimitNote(face, t)}
    data-reacting={!identity && reacting || undefined} aria-haspopup="dialog"
    aria-label={t('Inspect') + ' ' + name + (copy ? ' #' + copy : '') + suffix} aria-description={pile && t(pile.title)}
    data-preview={art} onClick={inspect}>
    {(art || copy) && <span className="pickPortrait" data-type={card.type} aria-hidden="true">
      {art && <img src={art} alt="" draggable={false} />}
      <CopyBadge copy={copy} />
    </span>}
    <span className="pickName">
      {compactName(face, name)}{suffix}&nbsp;<Glyph name={icon} />
      {pile && <span className="changeDestination" data-destination={face.otherZone}>
        <Glyph name={pile.icon} /> {t(pile.title)}
      </span>}
    </span>
  </button>
}
