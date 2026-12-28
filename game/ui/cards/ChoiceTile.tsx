import type { LocalizedTitle } from '../i18n/slots.ts'
import type { NativeDisabled } from '../disabled.ts'
import { useCallback, useLayoutEffect, useRef, type ComponentProps, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { richText } from '../richText.tsx'
import type { Action, Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { CopyBadge } from './CopyBadge.tsx'
import { inspectMenu } from './inspectMenu.ts'
import { readingFace, seenStatus } from './cardStats.ts'
import { StatGlyph } from './CardTokens.tsx'
import './choiceTile.css'

// The two grids have different height budgets. Try the full printing in
// the actual scrollport, including its captions and translated controls.
export function useFullArt(count: number, dealing = false) {
  const { locale } = useLanguage()
  const onOpen = useRef<() => void>(undefined)
  // Modal opens after the grid ref mounts. Fit its final dimensions
  // before the table measures any flights into the chooser.
  useLayoutEffect(() => { onOpen.current?.() })
  return useCallback((grid: HTMLDivElement | null) => {
    if (!grid || !count) return
    const port = grid.closest<HTMLElement>('.discardScroll') ?? grid
    let width = -1, height = -1
    const fit = () => {
      if (!grid.offsetWidth) return
      onOpen.current = undefined
      const { scrollLeft, scrollTop } = port
      grid.setAttribute('data-full-art', '')
      if (port.scrollHeight > port.clientHeight + 1 || port.scrollWidth > port.clientWidth + 1)
        grid.removeAttribute('data-full-art')
      port.scrollLeft = scrollLeft
      port.scrollTop = scrollTop
      width = port.clientWidth
      height = port.clientHeight
    }
    let frame = 0
    const resize = () => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(fit)
    }
    // Mount and the first observer delivery often see the same space.
    // Trying full art again would lay out every choice twice on overflow.
    const observer = new ResizeObserver(() => {
      if (port.clientWidth !== width || port.clientHeight !== height) resize()
    })
    observer.observe(port)
    window.addEventListener('resize', resize)
    if (grid.offsetWidth) fit()
    else if (dealing) onOpen.current = () => {
      if (grid.offsetWidth) fit()
      else resize()
    }
    else resize()
    return () => {
      onOpen.current = undefined
      observer.disconnect()
      window.removeEventListener('resize', resize)
      cancelAnimationFrame(frame)
      grid.removeAttribute('data-full-art')
    }
  }, [count, locale, dealing])
}

type Props = ({ title: LocalizedTitle; action?: never } | { title?: never; action: Action }) & {
  face: Face
  art?: string
  reveal?: ReactNode
  copies?: number
  copy?: number
  marked?: ReactNode
  destructive?: boolean
  discard?: boolean
  row?: boolean
  compact?: boolean
  matches?: boolean
  button: Pick<ComponentProps<'button'>, 'onClick' | 'aria-label' | 'aria-description' | 'aria-pressed' | 'aria-keyshortcuts' | 'aria-haspopup'> & {
    disabled?: NativeDisabled
    'aria-disabled'?: NativeDisabled
    [key: `data-${string}`]: string | boolean | undefined
  }
  inspect: () => void
  children?: ReactNode
}

// The owner decides what a tap does. Inspection must never pay a cost or
// change a selection, even on a disabled or already committed card.
export function ChoiceTile({ face, art, reveal, title, action, copies, copy: slot, marked, destructive, discard, row, compact,
  matches, button, inspect, children }: Props) {
  const language = useLanguage()
  // The first signed action represents the group. Its slot number would
  // make both the offer and the inspection control sound like one copy.
  const grouped = copies != null && copies > 1
  const copy = grouped ? undefined : slot
  const number = copy ? ' #' + copy : ''
  const seen = seenStatus(face, language)
  const print = readingFace(face)
  const archived = action?.pickPurpose === 'access' && action.pickByTitle
  const image = reveal ?? (art
    ? <img src={art} alt="" draggable={false} loading="lazy" width="58" height="81" />
    : seen ? <span className="tokenSummaryItem" data-stat="seen"><StatGlyph kind="seen" /></span> : <Glyph name="outlineDiamond" />)
  return (
    <div className={'choiceTile ' + (compact ? 'offerCard' : discard ? 'discardSlot' : 'pickTile')} data-uid={discard ? face.uid : undefined}
      data-preview={seen ? cards[print.id!].art : discard ? art : undefined} data-seen={seen}
      data-ice-match={matches || undefined}
      data-ice-art={cards[face.id ?? '']?.type === 'ice' || undefined}
      data-destructive={destructive || undefined} onContextMenu={e => inspectMenu(e, inspect)}>
      <button {...button} className={compact ? 'offerFace' : (discard ? 'markDiscard' : 'pickCard') + (row ? '' : ' choiceFace')}
        data-preview={discard ? undefined : art}
        onClick={e => {
          if (e.shiftKey || e.ctrlKey) inspect()
          else if (!button['aria-disabled']) button.onClick?.(e)
        }}>
        {row && !copy && !archived ? image : <span className={row ? 'choiceRowArt' : 'choiceArt'}
          data-archive-uid={archived ? action.card : undefined}>
          {image}<CopyBadge copy={copy} />
        </span>}
        {marked && <span className="choiceMark" data-binding={button['data-keycap']}>
          {marked === true ? <Glyph name="check" /> : marked}
        </span>}
        <span className="choiceCaption">
          <strong>{action ? richText(language.label(action)) : title}
            {grouped && <span className="pickCopies" role="img" aria-label={copies + ' ' + language.t('copies')}>×{copies}</span>}
            {copy && <span className="srOnly">{number}</span>}
          </strong>
          {children}
        </span>
      </button>
      {(art || seen) && <button className={'bare choiceInspect ' + (discard ? 'inspectDiscard' : 'pickInfo')}
        aria-label={language.t('Inspect') + ' ' + language.title(print) + (grouped ? ' ×' + copies : number)} aria-description={seen} aria-haspopup="dialog"
        onClick={inspect}><Glyph name="info" /></button>}
    </div>
  )
}
