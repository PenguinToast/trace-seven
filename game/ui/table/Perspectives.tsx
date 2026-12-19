import type { NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Tape } from '../../protocol.ts'
import { sideName } from '../playerName.ts'

// A one-sided grant allows switching seats without revealing deck order.
export function Perspectives({ value, choose, disabled, bothSides = true }: {
  value: Tape['perspective']
  choose: (view: Tape['perspective']) => void
  disabled: NativeDisabled
  bothSides?: boolean
}) {
  const { t } = useLanguage()
  return <div className="perspectives" role="group" aria-label={t('Perspective')}>
    {(['corp', 'runner', 'omni'] as const).map(view => {
      const both = view === 'omni'
      if (both && !bothSides) return null
      const name = t(both ? 'Both' : sideName(view))
      return <button key={view} className={view} disabled={disabled} aria-pressed={value === view}
        aria-label={both ? t('Both sides') : t('{0} view', { 0: name })}
        title={both ? t('Show both hands and deck order') : t('See what the {0} can see', { 0: name })}
        onClick={() => { if (view !== value) choose(view) }}>{name}</button>
    })}
  </div>
}
