import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { clickCostLabel } from './logReceipts.ts'

export function LogClickCost({ cost }: { cost: number }) {
  const { translate } = useLanguage()
  const label = translate(clickCostLabel(cost))
  return <span className="eventClickCost" data-type="clicks" role="img" aria-label={label} title={label}>
    {cost > 1 && cost}<Glyph name="click" />
  </span>
}
