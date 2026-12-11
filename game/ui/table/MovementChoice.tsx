import { msg, serverName } from '../../engine/messages.ts'
import type { View } from '../../types.ts'
import { identityName } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'

export const movementHelp = 'Use your identity button or a highlighted card before you decide. Your choice stays private until the Corp passes. If the Corp acts, you can choose again.'

// Keep this on the Runner's board through nested decisions and reconnects.
// Only ask for a new choice once the movement buttons are available again.
export function MovementNotice({ view, deciding }: { view: View; deciding: boolean }) {
  const { t, translate, title } = useLanguage()
  const movement = view.movementChoice
  if (!movement || movement.state === 'open') return null
  const queued = movement.state === 'queued'
  const jackOut = movement.choice === 'jack-out'
  const server = view.servers.find(s => s.id === view.run?.server)?.label
  const heading = !queued ? t(jackOut ? 'Jack out' : 'Approach') + ' · ' + t('Canceled')
    : jackOut ? t('Waiting for the Corp to pass before jacking out')
    : (view.run?.position ?? 0) > 1 ? t('Waiting for the Corp to pass before approaching the next ice')
    : translate(msg('Waiting for the Corp to pass before approaching {0}', serverName(server ?? 'Former remote')))
  return (
    <div className="movementNotice" role="status" aria-atomic="true" data-interrupted={!queued || undefined}>
      <Glyph name={queued ? 'lock' : 'undo'} />
      <div>
        <strong>{heading}</strong>
        {!queued && <span>
          {movement.id ? t('The Corp used {0}.', { 0: identityName(title({ id: movement.id })) }) : t('The Corp acted.')}
          {deciding && ' ' + t('Choose again.')}
        </span>}
      </div>
    </div>
  )
}
