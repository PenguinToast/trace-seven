import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Action, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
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
    {limit === undefined ? t('First effect')
      : limit === 1 ? t('Your decision')
      : t('Effect {0} of {1}', { 0: step, 1: optional ? t('up to {0}', { 0: limit }) : limit })}
  </span>
}

export function effectHint(row: Row | undefined, { t, translate }: Language) {
  if (row?.warningMessage) return translate(row.warningMessage)
  if (row?.warning) return row.warning
  if (row?.taken) return row.taken === 1 ? t('Already chosen 1 time') : t('Already chosen {0} times', { 0: row.taken })
}

export function EffectLabel({ row, children }: { row: Row; children: React.ReactNode }) {
  const { t, translate } = useLanguage()
  return <span className="modeLabel">
    {children}
    {row.taken > 0 && <b className="modeTaken" key={row.taken}>
      <Glyph name="check" />{row.taken > 1 && t('{0} times', { 0: row.taken })}
    </b>}
    {row.warning && <span className="modeWarning">{row.warningMessage ? translate(row.warningMessage) : row.warning}</span>}
  </span>
}

export function WarnedPlay({ action, install }: { action: Action; install: boolean }) {
  const clicks = action.clickCost ?? 1
  const { t, translate } = useLanguage()
  const price = (action.creditCost ?? 'X') + '₡ · ' + t(clicks === 1 ? '{n} click' : '{n} clicks', { n: clicks })
  return <span className="modeLabel">
    <strong>{action.playWarningMessage ? translate(action.playWarningMessage) : action.playWarning}</strong>
    <span>{install ? t('Install') : t('Play')} {t('anyway ·')} {richText(price)}</span>
    {action.poolAfter !== undefined && <span>{richText(t('{0}₡ after payment', { 0: action.poolAfter }))}</span>}
  </span>
}

export function ResolvedEffect({ row }: { row: Row }) {
  const { t, text, label } = useLanguage()
  return <button type="button" className="modeResolved" disabled aria-label={text(label(row)) + ' · ' + t('Resolved')}>
    <EffectLabel row={row}>{richText(label(row))}</EffectLabel>
  </button>
}
