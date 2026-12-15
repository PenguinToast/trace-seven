import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { optionLabel, type OptionText } from './commandLabels.ts'
import './cardOption.css'

export function CardOption({ option }: { option: OptionText }) {
  const { icon, verb, gain, cost, detail, immediate, warning } = option
  if (warning) return <span className="modeLabel">
    <strong>{richText(warning)}</strong>
    <span>{richText(optionLabel({ verb, gain, cost }))}</span>
    {detail && <span>{richText(detail)}</span>}
  </span>
  return <span className="cardOption" data-immediate={immediate || undefined}>
    {icon && <Glyph name={icon} />}
    <strong data-gain={option.creditGain || undefined}>{richText(verb)}{gain && <span className="optionGain">{richText(gain)}</span>}</strong>
    {cost && <span className="optionCost">{richText(cost)}</span>}
    {detail && <span className="optionDetail">{richText(detail)}</span>}
  </span>
}
