import type { Message } from '../../engine/messages.ts'
import type { BoardPrice } from '../../engine/actionTerms.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'

function ChipPrice({ clicks, credits, counter, trash, remove, forfeit, grip }: BoardPrice) {
  return <span className="chipPrice">
    {!!clicks && <span data-cost="clicks">{clicks > 1 && clicks}<Glyph name="click" /></span>}
    {credits !== undefined && <span data-cost="credits">{credits}<Glyph name="credits" /></span>}
    {counter && <span data-cost="counter">−{counter.count}<StatGlyph kind={counter.type} /></span>}
    {trash && <span data-cost="trash"><Glyph name="trash" /></span>}
    {remove && <span data-cost="remove"><Glyph name="removed" />{remove === 'program' && <Glyph name="memory" />}</span>}
    {forfeit && <span data-cost="forfeit">−<StatGlyph kind="agenda" /></span>}
    {!!grip && <span data-cost="grip">−{grip}<Glyph name="hand" /></span>}
  </span>
}

// Compact numeric captions use the original message slots, before the
// localized verb can push the amount off the edge of the card.
function chipGain(badge: Message) {
  if (badge.key === '+1 power') return <>+1<StatGlyph kind="power" /></>
  if (badge.key === 'Place 1 virus counter here.') return <>+1<StatGlyph kind="virus" /></>
  if (badge.key === '{n} agenda point' && typeof badge.args?.n === 'number')
    return <>+{badge.args.n}<StatGlyph kind="agenda" /></>
  const amount = badge.args?.[0]
  if (typeof amount !== 'number') return
  if (badge.key === 'Gain {0}₡' || badge.key === 'Take {0}₡' || badge.key === 'Gain {0} credits')
    return <>+{amount}<Glyph name="credits" /></>
  // The miniature token matches credits placed on the card itself.
  if (badge.key === 'Place {0}₡')
    return <>+{amount}<span className="chipStored" data-stat="credit"><StatGlyph kind="credit" /></span></>
  if (badge.key === 'Gain {0} clicks') return <>+{amount}<Glyph name="click" /></>
  if (badge.key === 'Gain {0}₡, then draw {1} cards' && typeof badge.args?.[1] === 'number')
    return <>+{amount}<Glyph name="credits" />+{badge.args[1]}<Glyph name="hand" /></>
}

// Read the untransformed widths the browser already calculated. Neither the
// orientation nor the fit changes these intrinsic sizes. Font loading, new
// quotes, translations and resizing all take the same path before paint.
function fitBadge(chip: HTMLSpanElement | null) {
  if (!chip) return
  const face = chip.parentElement!
  const cost = chip.querySelector<HTMLElement>('.chipPrice')!
  const effect = chip.querySelector<HTMLElement>('.chipEffect')!
  const sizes = new Map<Element, number>()
  const observer = new ResizeObserver(entries => {
    for (const { target, contentRect } of entries) {
      // Covered rig copies reveal a full card on lift. Corp roots, in
      // contrast, always show a label within their own exposed strip.
      const lifted = target === face && face.parentElement?.dataset.rigStack === 'strip'
      sizes.set(target, lifted ? .715 * contentRect.height : contentRect.width)
    }
    const width = sizes.get(face), pay = sizes.get(cost), result = sizes.get(effect)
    if (!width || !pay || !result) return
    // The border, two insets and chevron occupy 15px inline, 4px stacked.
    const fit = Math.min(1, width / (pay + result + 15))
    const inline = fit >= .9
    chip.toggleAttribute('data-inline', inline)
    chip.style.scale = inline ? fit + ' 1' : ''
    cost.style.scale = inline ? '' : Math.min(1, (width - 4) / pay) + ' 1'
    effect.style.scale = inline ? '' : Math.min(1, (width - 4) / result) + ' 1'
  })
  for (const element of [face, cost, effect]) observer.observe(element)
  return () => observer.disconnect()
}

export function AbilityBadge({ price, effect, review }: { price: BoardPrice; effect: Message; review?: boolean }) {
  const { translate, t } = useLanguage()
  const sacrifice = price.trash || price.remove || price.forfeit || price.grip
  const gain = chipGain(effect)
  // Keep the target visible alongside the verb, using the server's board icon.
  const server = effect.key === 'Run HQ' ? 'hq' : effect.key === 'Run Archives' ? 'archives'
    : effect.key === 'Run R&D' || effect.key === 'Breach R&D' ? 'rd' : undefined
  const caption = server
    ? <>{effect.key === 'Breach R&D' ? t('Breach') : t('Run')}<Glyph name={server} /></>
    : gain ?? translate(effect)
  return (
    <span ref={fitBadge} className="cardChip activation" aria-hidden="true" data-priced
      data-menu={review || undefined} data-trash={!!sacrifice || undefined}>
      <span className="badgeCost"><ChipPrice {...price} /></span>
      <span className="badgeResult">
        <span className="chipEffect" data-gain={!!gain || undefined}>{caption}</span>
      </span>
    </span>
  )
}
