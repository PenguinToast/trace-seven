import type { NativeControl } from '../disabled.ts'
import type { ComponentProps } from 'react'
import { Readout } from './Readout.tsx'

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
