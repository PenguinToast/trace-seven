import type { Message } from '../../engine/messages.ts'
import type { LocalizedTitle } from '../i18n/slots.ts'
import type { NativeControl } from '../disabled.ts'
import type { ComponentProps, ReactNode } from 'react'
import type { Face, UnavailableAction } from '../../types.ts'
import { UnavailableButton } from '../cards/Unavailable.tsx'
import { CopyBadge } from '../cards/CopyBadge.tsx'
import { compactName, titleMessage } from '../cards/names.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import type { ActionTerms } from '../../engine/actionTerms.ts'
import { buttonTerms } from './buttonTerms.ts'
import { useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './abilities.css'

// Inspection must not select a board action or clear a subroutine selection.
export function readSource(board: BoardControls, face: Face) {
  board.inspect({ title: titleMessage(face), faces: [face], detail: face, standalone: true })
}

export { CopyBadge }

export function AbilityButton({ controls, face, copy, shared, name, context, count, place, verb, price, detail, terms, blocked, className, ...button }:
  Omit<NativeControl<ComponentProps<'button'>>, 'className' | 'style' | 'name'> & {
    className?: 'breakConfirm' | 'runAbility' | 'resolveTrigger'
    controls: BoardControls; face: Face; name?: LocalizedTitle; price?: ReactNode; detail?: ReactNode
    context?: Message; count?: number; place?: string
    blocked?: UnavailableAction; copy?: number; shared?: boolean
  } & ({ terms: ActionTerms; verb?: ReactNode } | { terms?: ActionTerms; verb: ReactNode })) {
  const { title, t, translate } = useLanguage()
  if (terms) {
    const short = buttonTerms(terms)
    verb ??= richText(translate(short.effect))
    if (short.cost) price ??= <strong>{richText(translate(short.cost))}</strong>
    if (short.prevention?.gain) price ??= <strong data-gain>{richText(translate(short.prevention.gain))}</strong>
    if (short.detail) detail ??= richText(translate(short.detail))
  }
  const full = title(face)
  const suffix = (count ? ' ×' + count : '') + (place ? ' · ' + place : '')
  const primary = context ? translate(context) : name ?? full
  const label = (primary === full && !suffix ? compactName(face, full) : primary) + suffix
  const source = primary + suffix + (copy ? ' #' + copy : '')
  const art = useFaceArt()(face)
  const body = <>
    <span className="abilityLabel">
      <b className={shared ? 'srOnly' : undefined}>{label}{copy && <span className="srOnly"> #{copy}</span>}</b>
      <span>{verb}</span>
    </span>
    {price != null && <span className="abilityPrice">{price}</span>}
    {detail && <span className="abilityNote">{detail}</span>}
  </>
  const buttonClass = className ? 'abilityUse ' + className : 'abilityUse'
  // Replace the inspection target with its sibling when a disabled
  // popover becomes a button. Chromium can otherwise keep its old
  // empty layout box and hide the artwork and magnifier.
  return <div key={blocked ? 'blocked' : 'ready'} className="abilityOffer" data-shared={shared || undefined}>
    {blocked ? <UnavailableButton action={blocked} source={source} className={buttonClass}>{() => body}</UnavailableButton>
      : <button {...button} className={buttonClass} data-preview={art}
        data-action-note={button['aria-description']} {...controls.preview.link(undefined, face.uid)}>{body}</button>}
    {!shared && <button className="abilityInspect bare" aria-label={t('Inspect') + ' ' + source}
      data-preview={art} aria-haspopup="dialog" {...controls.preview.link(undefined, face.uid)}
      onClick={() => readSource(controls, face)}>
      {art && <img alt="" src={art} draggable={false} />}<Glyph name="search" /><CopyBadge copy={copy} />
    </button>}
  </div>
}
