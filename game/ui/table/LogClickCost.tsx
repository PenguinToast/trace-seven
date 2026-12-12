import { LogAmount } from './LogTextParts.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { clickCostLabel } from './logReceipts.ts'

export function LogClickCost({ cost }: { cost: number }) {
  const { translate } = useLanguage()
  const label = translate(clickCostLabel(cost))
  return <LogAmount unit="click" icon="click" words={label} amount={cost > 1 ? String(cost) : ''} prefix />
}
