import { english, type Message } from '../../engine/messages.ts'
import type { Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import type { ReceiptLink } from './ChangeFeedback.tsx'
import type { LogPrice } from './logPrice.ts'
import { LogText } from './LogTextParts.tsx'

function CostText({ message, link }: { message: Message; link?: ReceiptLink }) {
  const language = useLanguage()
  return <LogText parts={language.parts(message)} source={english(message)} link={link} />
}

export function LogCost({ cost }: { cost: Message }) {
  const { t } = useLanguage()
  return <div className="eventCost">
    <span className="receiptHeading">{t('Cost')}</span>{' '}<CostText message={cost} />
  </div>
}

export function CostBreakdown({ price, link }: { price: LogPrice; link: ReceiptLink }) {
  const { t } = useLanguage()
  return <>
    {price.total && <LogCost cost={price.total} />}
    {price.tables.map(({ heading, unit, shares }, i) => <table key={i} className="eventCostSources">
      <thead><tr>
        <th className="receiptHeading" scope="col"><CostText message={heading} /></th>
        <th className="receiptHeading" scope="col"><CostText message={unit} /></th>
      </tr></thead>
      <tbody>{shares.map(({ source, value }, j) => <tr key={j}>
        <th scope="row"><CostText message={source} link={link} /></th>
        <td><CostText message={value} /></td>
      </tr>)}</tbody>
    </table>)}
    {price.additional && <div className="eventCost">
      <span className="receiptHeading">{t('Additional cost')}</span>{' '}
      <CostText message={price.additional} link={link} />
    </div>}
  </>
}

export function PrivateCost({ heading, faces, link }: { heading: Message; faces: Face[]; link: ReceiptLink }) {
  const language = useLanguage()
  return <div className="eventPrivateCost">
    <div className="receiptHeading"><Glyph name="lock" /> <CostText message={heading} /></div>
    {faces.map(f => link({ kind: 'card', text: language.title(f), id: f.id, face: f.face }, f.uid))}
  </div>
}
