import { useLanguage } from '../i18n/language.tsx'
import { winCondition } from '../../outcomes.ts'
import { deadline } from '../../heist/timing.ts'
import type { View } from '../../types.ts'
import './prepTimer.css'

// A round begins with the Corp. Keep the last segment lit until the
// Runner's turn actually ends, including any last-click breach.
export function PrepTimer({ view }: { view: View }) {
  const { t } = useLanguage()
  const { turn, active, winner } = view
  const h = view.heist!
  const due = deadline(h)
  if (due === undefined) return null
  const pushed = h.pushDeadline !== undefined
  const segments = pushed ? 2 : due
  const current = pushed ? turn - due + 2 : turn
  const locked = winCondition(view) === 'lockdown'
  const final = turn === due && !winner
  const playing = active === 'runner' && !winner
  const text = locked ? t('Lockdown') : final && playing ? t('Final turn') : pushed ? t('Push · turn') + ' ' + current + '/2' : t('Turn') + ' ' + turn + '/' + due
  const tooltip = t('Lockdown at the end of Runner turn {n}').replace('{n}', String(due))
  return <span className="prepTimer" data-final={final || undefined} data-playing={playing || undefined}
    aria-live="polite" aria-atomic="true" title={winner ? undefined : tooltip}>
    <svg viewBox="0 0 32 32" width="26" height="26" aria-hidden="true">
      {Array.from({ length: segments }, (_, i) => <circle key={i} cx="16" cy="16" r="13.5"
        pathLength={segments} strokeDasharray={'.86 ' + segments}
        transform={'rotate(' + ((i + .07) * 360 / segments - 90) + ' 16 16)'}
        data-spent={locked || i + 1 < current || undefined}
        data-current={!locked && i + 1 === current || undefined} />)}
      <path d={'M12.5 15v-2.5a3.5 3.5 0 0 1 7 0' + (locked ? 'V15' : '')} />
      <rect x="10.5" y="15" width="11" height="8" rx="1.5" />
      <path d="M16 18v2" />
    </svg>
    {text}
    {final && <span className="prepDeadline">{tooltip}.</span>}
  </span>
}
