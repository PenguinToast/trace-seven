import { Children, isValidElement, useLayoutEffect, useRef, useState, type ReactElement, type ReactNode } from 'react'
import { flushSync } from 'react-dom'
import { AbilityButton } from './AbilityButton.tsx'
import { ActionWithTip } from './ActionReason.tsx'
import { ResolvedEffect } from './EffectChoices.tsx'
import { observeResize, retainPanelScroll } from './observeLayout.ts'

// Basic commands, copy groups and Skip separate independent menus.
function ability(node: ReactNode): boolean {
  if (!isValidElement<{ children?: ReactNode; 'data-skip'?: boolean }>(node)) return false
  if (node.type === ActionWithTip) return ability(node.props.children)
  return node.type === ResolvedEffect || (node.type === AbilityButton && !node.props['data-skip'])
}

export function abilityGroups(commands: ReactNode[], fixed = false) {
  const groups: ReactNode[] = []
  for (let i = 0; i < commands.length;) {
    let end = i
    while (end < commands.length && ability(commands[end])) end++
    if (end - i < 3) groups.push(commands[i++])
    else {
      groups.push(<AbilityGrid key={'offers:' + i} fixed={fixed}>{commands.slice(i, end)}</AbilityGrid>)
      i = end
    }
  }
  return groups
}

// Measure every offer at the same single-column width, irrespective of
// its last placement. Break quotes already include their full-price reserve.
function fits(slot: HTMLElement) {
  const use = slot.querySelector<HTMLElement>('.abilityUse, .modeResolved')
  if (!use) return false
  const style = getComputedStyle(use)
  const line = parseFloat(style.lineHeight) || 1.1 * parseFloat(style.fontSize)
  // A split name or formula is especially hard to scan across breakers.
  if (use.matches('.breakConfirm')) {
    const title = use.querySelector<HTMLElement>('.abilityLabel > b')
    const cost = use.querySelector<HTMLElement>('.quoteSlot')
    if ((title && title.offsetHeight > 1.6 * line) || (cost && cost.offsetHeight > 1.6 * line)) return false
  }
  const verb = use.querySelector<HTMLElement>('.abilityLabel > span, .modeLabel')
  const body = use.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)
  // Leave room for a name, a two-line effect and its price or warning.
  return (!verb || verb.offsetHeight <= 2.35 * line) && body <= 4.5 * line &&
    use.scrollWidth <= use.clientWidth + 1
}

type Grid = { className?: string; fixed?: boolean; reservedQuotes?: string; 'aria-live'?: 'polite' }

export function AbilityGrid({ children, fixed, reservedQuotes, className = '', ...props }: Grid & { children: ReactNode }) {
  const items = Children.toArray(children).filter(isValidElement)
  const attrs = { ...props, className: ('abilityOffers ' + className).trim() }
  return items.length > 2
    ? <MixedGrid items={items} fixed={fixed} reservedQuotes={reservedQuotes} {...attrs} />
    : <div {...attrs}>{items}</div>
}

function MixedGrid({ items, fixed, reservedQuotes, ...props }: Grid & { items: ReactElement[] }) {
  const ref = useRef<HTMLDivElement>(null)
  const [short, setShort] = useState('')
  const keys = reservedQuotes ?? JSON.stringify(items.map(item => item.key))
  useLayoutEffect(() => {
    const grid = ref.current!
    let width: number
    const measure = () => {
      const fit: number[] = []
      // Re-measuring at tile width can clamp a scrolled panel in WebKit.
      // Keep the scroll offset, then batch the reads of the offers.
      const initial = grid.hasAttribute('data-sizing')
      const restore = initial ? undefined : retainPanelScroll(grid)
      if (!initial) grid.setAttribute('data-sizing', '')
      width = grid.clientWidth
      if (width) {
        for (const slot of grid.children as HTMLCollectionOf<HTMLElement>) {
          fit[Number(slot.dataset.index)] = Number(fits(slot))
        }
      }
      if (!initial) grid.removeAttribute('data-sizing')
      restore?.()
      if (width) setShort(fit.join(''))
    }
    measure()
    const stop = observeResize(() => { if (width !== grid.clientWidth) measure() }, grid)
    // A reserved quote's dimensions follow its full price, even as the
    // selected amount changes. Other menus can gain new labels or warnings.
    const content = reservedQuotes ? undefined : new MutationObserver(records => {
      if (records.some(r => r.target !== grid)) measure()
    })
    content?.observe(grid, { subtree: true, childList: true, characterData: true,
      attributeFilter: ['data-shared', 'data-shared-break'] })
    // Commit the new tile pairs before fonts.ready records the panel edge.
    // Otherwise the first spend can replay a height change from font loading.
    const refit = () => flushSync(measure)
    document.fonts.addEventListener('loadingdone', refit)
    return () => {
      content?.disconnect()
      stop()
      document.fonts.removeEventListener('loadingdone', refit)
    }
  }, [keys, reservedQuotes])

  // Move a later compact choice next to its peer in the DOM too, so tab
  // order follows the grid. Preserve slots in a sequence of selected effects.
  const cells: ReactElement[] = []
  const cell = (i: number, tile = false) => (
    <div key={items[i].key} className="abilitySlot" data-index={i} data-tile={tile || undefined}>{items[i]}</div>
  )
  let paired = -1
  for (let i = 0; i < items.length; i++) {
    if (i === paired) continue
    const next = short[i] === '1' ? short.indexOf('1', i + 1) : -1
    if (next >= 0 && next < items.length && (!fixed || next === i + 1)) {
      paired = next
      cells.push(cell(i, true), cell(next, true))
    } else cells.push(cell(i))
  }
  return <div ref={ref} data-sizing={!short || undefined} {...props}>{cells}</div>
}
