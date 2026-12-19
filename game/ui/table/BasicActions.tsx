import { visibleLimit } from '../disabled.ts'
import { useRef, type MouseEvent, type PointerEvent, type ReactNode } from 'react'
import type { Action } from '../../types.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Icon } from '../icons.tsx'
import type { basicOffers } from './basicOffers.ts'
import { here } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'

type Props = {
  board: BoardControls
  keyboard: TableShortcuts
  offers: ReturnType<typeof basicOffers>
  labels: (action: Action) => { label: string; spoken: string }
}

// On a hybrid device the mouse can resume over the same button after a tap.
function showHover(e: PointerEvent) {
  e.currentTarget.toggleAttribute('data-mouse', e.pointerType === 'mouse')
}

export function BasicActions({ board, keyboard, offers, labels }: Props) {
  const { t, quantity, text } = useLanguage()
  const { v, disabled, control, pressed } = board
  const { credit, draw, third, count, showThird } = offers
  const runner = v.side === 'runner'
  const own = v[v.side]
  const run = !!v.run
  const totalsOnly = run || (!credit && !draw && !third)
  const bonus = runner ? v.run?.credits ?? 0 : 0
  const thirdTap = useRef<{ x: number; y: number; at: number } | undefined>(undefined)
  function activate(e: MouseEvent, a: Action) {
    const previous = thirdTap.current
    // Closing the third column can move Draw under the pointer. Some
    // browsers restart the click count when the target changes.
    if (e.detail && previous && !showThird && a === draw && e.timeStamp - previous.at < 350 &&
        Math.hypot(e.clientX - previous.x, e.clientY - previous.y) < 12) return
    thirdTap.current = e.detail && a === third ? { x: e.clientX, y: e.clientY, at: e.timeStamp } : undefined
    pressed(a.key)
  }
  function cell(kind: 'credit' | 'draw' | 'remove-tag' | 'purge', a: Action | undefined,
    value: ReactNode, description: string, label: ReactNode, over = false) {
    // Explain missing offers in the caption, without dimming the total.
    // A pending command only disables the button temporarily.
    if (!a && !totalsOnly) {
      if (kind === 'draw' && !own.deck) {
        label = t(runner ? 'Stack' : 'R&D') + ' · 0'
        description += ' · ' + t('Draw') + ' · ' + label
      } else if (kind === 'remove-tag' && own.credits < (own.tagPrice ?? 2)) {
        label = t('Needs') + ' ' + (own.tagPrice ?? 2) + '₡'
        description += ' · ' + t('Remove a tag') + ' · ' + t('Needs') + ' ' + text('2₡')
      } else if (kind === 'purge' && own.clicks < 3) {
        label = <>{t('Needs')} 3<Icon name="click" /></>
        description += ' · ' + t('Purge') + ' · ' + t('Needs') + ' ' + quantity(3, 'click')
      }
    }
    return (
      <button className="basicCell" data-kind={run ? undefined : kind} disabled={visibleLimit(!a, 'status') || (board.repeatOffer !== a && disabled)}
        {...control(a)} {...here(!!a && board.guide?.action === a.key)}
        {...keyboard.button(a && (kind === 'remove-tag' ? 'removeTag' : kind))}
        title={description} aria-label={a ? text(labels(a).spoken) : description} aria-description={a ? description : undefined}
        onClick={a ? e => activate(e, a) : undefined}>
        <span className="basicValue" data-over={over || undefined}>{value}</span>
        {!totalsOnly && <span className="basicLabel">{label}</span>}
      </button>
    )
  }
  const pool = text(own.credits + '₡') + (bonus ? ' + ' + t('Run credits') + ' ' + bonus : '')
  const hand = t(runner ? 'Grip' : 'HQ') + ' · ' + quantity(own.hand.length, 'card') + ' · ' + t('Limit') + ' ' + own.handSize
  const drawCaption = draw ?? (board.taught && v.actions.find(a => a.kind === 'draw'))
  return (
    <div className={run ? 'basicActions runTotals' : 'basicActions'} data-side={v.side} data-totals={totalsOnly || undefined}
      onPointerOver={showHover} onPointerMove={showHover}>
      <div className="basicPair" data-resource="credits">
        {cell('credit', credit, <>
          <span className="creditPool">{own.credits}₡</span>
          {runner && <span className="runSlot">
            {!!bonus && <span className="runPass" data-resource="runCredits"><b>{bonus}₡</b></span>}
          </span>}
        </>, pool, t('Gain {0}', { 0: 1 }))}
      </div>
      <div className="basicPair" data-resource="hand">
        {cell('draw', draw, <>
          <Icon name="hand" />{own.hand.length}<small>/<span className="handLimit"><span>{own.handSize}</span></span></small>
        </>, hand, drawCaption ? labels(drawCaption).label : t('Draw'), own.hand.length > own.handSize)}
      </div>
      <div className="basicPair" data-resource={runner ? 'tags' : 'virus'} data-collapsed={!showThird || undefined} inert={!showThird}>
        {showThird && (runner
          ? cell('remove-tag', third, <><Icon name="tags" />{count}</>, t('Tags') + ' · ' + count,
            t('−1 tag') + ' · ' + (third?.creditCost ?? own.tagPrice ?? 2) + '₡')
          : cell('purge', third, <><StatGlyph kind="virus" />{count}</>, t('Virus counters') + ' · ' + count,
            <>{t('Purge')} · {third?.clickCost ?? 3}<Icon name="click" /></>))}
      </div>
    </div>
  )
}
