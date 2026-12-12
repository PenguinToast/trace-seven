import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import type { GameTipId } from '../../gameTips.ts'
import type { useGameTip } from './useGameTip.ts'

export function TableTip({ tip, open, compact }: { tip: NonNullable<ReturnType<typeof useGameTip>>; open?: (id: GameTipId) => void; compact?: boolean }) {
  const { t } = useLanguage()
  return <aside className="tableTip" data-tip={tip.id} role="status" aria-label={t(tip.title)}>
    <span>{t(tip.message, { key: tip.key ?? '' })} {!compact && tip.instruction && t(tip.instruction)} {open && (
      <button className="bare" onClick={() => open(tip.id)}>{t('Field guide')} · {t('Tips')}</button>
    )}</span>
    <button className="bare" data-dismiss-tip aria-label={t('Dismiss')} onClick={tip.dismiss}><Glyph name="close" /></button>
  </aside>
}
