import type { ComponentProps, ReactNode } from 'react'
import type { Face, UnavailableAction } from '../../types.ts'
import { UnavailableButton } from '../cards/Unavailable.tsx'
import { titleMessage } from '../cards/names.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './abilities.css'

// Inspection must not select a board action or clear a subroutine selection.
export function readSource(board: BoardControls, face: Face) {
  board.inspect({ title: titleMessage(face), faces: [face], detail: face, standalone: true })
}

export function AbilityButton({ controls, face, name, verb, price, detail, blocked, className = '', ...button }:
  ComponentProps<'button'> & {
    controls: BoardControls; face: Face; name?: string; verb: ReactNode; price?: ReactNode; detail?: ReactNode
    blocked?: UnavailableAction
  }) {
  const { title, t } = useLanguage()
  const label = name ?? title(face)
  const art = useFaceArt()(face)
  const body = <>
    <span className="abilityLabel"><b>{label}</b><span>{verb}</span></span>
    {price != null && <span className="abilityPrice">{price}</span>}
    {detail && <span className="abilityNote">{detail}</span>}
  </>
  return <div className="abilityOffer">
    {blocked ? <UnavailableButton action={blocked} className="abilityUse">{() => body}</UnavailableButton>
      : <button {...button} className={'abilityUse ' + className} data-preview={art}
        data-action-note={button['aria-description']} {...controls.preview.link(undefined, face.uid)}>{body}</button>}
    <button className="abilityInspect bare" aria-label={t('Inspect') + ' ' + label}
      data-preview={art} aria-haspopup="dialog" {...controls.preview.link(undefined, face.uid)}
      onClick={() => readSource(controls, face)}>
      {art && <img alt="" src={art} draggable={false} />}<Glyph name="search" />
    </button>
  </div>
}
