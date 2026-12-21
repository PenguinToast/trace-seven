import type { NativeControl } from '../disabled.ts'
import type { ComponentProps } from 'react'
import { Readout } from './Readout.tsx'
import { DisabledButton } from '../DisabledButton.tsx'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'

type Command = Omit<NativeControl<ComponentProps<'button'>>, 'className' | 'style'> & {
  tone?: 'primary' | 'warn'
  layout?: 'leaveDamage' | 'splitGroup'
  shortcut?: never
}
type Shortcut = Omit<ComponentProps<typeof Readout>, 'className' | 'passive' | 'aria-disabled'> & {
  shortcut: 'keep' | 'plan' | 'approach'
  open: () => void
}

// Help changes how the player can read a command, not its visual emphasis.
export function PanelCommand(props: Command | Shortcut) {
  if (props.shortcut) {
    const { shortcut, ...help } = props
    return <Readout {...help} data-shortcut-command={shortcut}
      className={shortcut === 'approach' ? 'panelCommand passOnApproach' : 'panelCommand'} />
  }
  const { tone, layout, ...button } = props
  return <button {...button} className={['panelCommand', tone, layout].filter(Boolean).join(' ')} />
}

// Reserve the ordinary target even while the player must choose elsewhere.
// DisabledButton exposes the reason on hover, focus or tap without a key.
export function UnavailableProgress({ why, forced }: {
  why: 'card' | 'waiting' | 'fire' | 'choice'
  forced: boolean
}) {
  const { t } = useLanguage()
  const label = why === 'fire' ? forced ? t('Finish encounter') : t('Continue past ice') : t('Continue run')
  const reason = why === 'card' ? t('Close the card to return to the run.')
    : why === 'waiting' ? t('Waiting for your opponent')
    : why === 'fire' ? t('Break the remaining subroutines or let them fire.')
    : t('Resolve the current choice first.')
  return <DisabledButton className="panelCommand" label={label} reason={reason}>
    <span>{label}</span><Glyph name="info" />
  </DisabledButton>
}
