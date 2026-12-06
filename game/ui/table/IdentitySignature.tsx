import { useLanguage } from '../i18n/language.tsx'
import type { ReactNode } from 'react'
import type { Face } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { identityName } from '../cards/names.ts'
import { abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { Glyph } from '../icons.tsx'
import { useFaceArt } from './presentation.ts'
import './identitySignature.css'

// A choice can belong to the other seat's identity. Its illustration,
// colour and name always follow the projected source, never the chooser.
export function IdentitySignature({ face, inspect, children }: {
  face: Face
  inspect: () => void
  children?: ReactNode
}) {
  const { title, t } = useLanguage()
  const faceArt = useFaceArt()
  const card = cards[face.id!]
  const name = title(face)
  const art = faceArt(face)
  return <div className={'identitySignature ' + card.side} data-identity-signature={card.id}>
    <div className="signatureCrop" aria-hidden="true">
      {art && <img src={art} alt="" />}
    </div>
    <div className="signatureCopy">
      <button className="bare signatureInspect" data-preview={art} data-limit-note={abilityLimitNote(face)}
        aria-label={t('Inspect') + ' ' + name} aria-haspopup="dialog" onClick={inspect}>
        {identityName(name)} <Glyph name="info" />
      </button>
      {children}
    </div>
  </div>
}
