import { useLanguage } from '../i18n/language.tsx'
import type { Action, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { richText, text } from '../shared.tsx'
import './effectChoices.css'

type Progress = NonNullable<View['effectChoices']>
type Row = Progress['rows'][number]

// Retire a chosen effect in place. Removing it would move another action
// under the pointer just as a draw or credit animation starts.
export function effectSlots(progress: Progress | undefined, actions: Action[]): (Action | Row)[] {
  if (!progress || !actions.length) return actions
  const rest = new Set(actions)
  const slots: (Action | Row)[] = []
  for (const row of progress.rows) {
    const action = actions.find(a => a.mode === row.mode)
    if (action) {
      rest.delete(action)
      slots.push(action)
    } else if (row.taken) slots.push(row)
  }
  return [...slots, ...rest]
}

export function EffectStep({ progress, optional }: { progress: Progress; optional: boolean }) {
  const { t } = useLanguage()
  const { step, limit } = progress
  return <span role="status">
    {t(limit === undefined ? 'First effect'
      : limit === 1 ? 'Your decision'
      : 'Effect ' + step + ' of ' + (optional ? 'up to ' : '') + limit)}
  </span>
}

export function effectHint(row?: Row) {
  if (row?.warning) return row.warning
  if (row?.taken) return 'Already chosen ' + row.taken + (row.taken === 1 ? ' time' : ' times')
}

export function EffectLabel({ row, label }: { row: Row; label: string }) {
  const { t } = useLanguage()
  return <span className="modeLabel">
    {richText(t(label))}
    {row.taken > 0 && <b className="modeTaken" key={row.taken}>
      <Glyph name="check" />{row.taken > 1 && row.taken + ' times'}
    </b>}
    {row.warning && <span className="modeWarning">{t(row.warning)}</span>}
  </span>
}

export function WarnedPlay({ action, install }: { action: Action; install: boolean }) {
  const clicks = action.clickCost ?? 1
  const price = (action.creditCost ?? 'X') + '₡ · ' + clicks + (clicks === 1 ? ' click' : ' clicks')
  const { t } = useLanguage()
  return <span className="modeLabel">
    <strong>{action.playWarning && t(action.playWarning)}</strong>
    <span>{install ? t('Install') : t('Play')} {t('anyway ·')} {richText(t(price))}</span>
    {action.poolAfter !== undefined && <span>{richText(t(action.poolAfter + '₡ after payment'))}</span>}
  </span>
}

export function ResolvedEffect({ row }: { row: Row }) {
  const { t } = useLanguage()
  return <button type="button" className="modeResolved" disabled aria-label={text(t(row.label)) + ' · ' + t('Resolved')}>
    <EffectLabel row={row} label={t(row.label)} />
  </button>
}
