import { useId, useLayoutEffect, useRef, useState } from 'react'
import { visibleLimit } from '../disabled.ts'
import { pickMotion } from '../cards/pickMotion.ts'
import { useLanguage } from '../i18n/language.tsx'
import { display } from '../i18n/slots.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { PanelCommand } from './PanelCommand.tsx'
import { trackFlight } from './motionLifecycle.ts'
import type { BoardControls } from './useTableControls.ts'
import type { splitOffers } from './splitOffers.ts'
import './effectSplit.css'

// Read each batch together, relative to the headings. A short phone's
// bottom panel can change height or scroll when the groups change size.
function tileBoxes(root: HTMLElement) {
  const top = root.querySelector('.splitGroup > strong')!.getBoundingClientRect().bottom
  return Array.from(root.querySelectorAll<HTMLElement>('.splitTile'), tile => {
    const box = tile.getBoundingClientRect()
    return { tile, effect: tile.parentElement!.dataset.effect!, x: box.x, y: box.y - top }
  })
}

export function EffectSplit({ menu, board }: {
  menu: NonNullable<ReturnType<typeof splitOffers>>
  board: BoardControls
}) {
  const { t, text, translate } = useLanguage()
  const id = useId()
  const [draft, setDraft] = useState(menu.initial)
  const first = menu.groups ? menu.initial : draft
  const root = useRef<HTMLDivElement>(null)
  const moved = useRef<{ index: number; from?: Map<string, { x: number; y: number }> } | undefined>(undefined)
  const choice = menu.choice?.(first)
  function move(index: number) {
    const panel = root.current!
    const from = pickMotion(panel) ? new Map(tileBoxes(panel).map(pos => [pos.effect, pos])) : undefined
    moved.current = { index, from }
    setDraft(n => n ^ (1 << index))
  }
  // Moving a button between groups remounts it. Keep keyboard focus on
  // the same effect, including when the destination is below the fold.
  useLayoutEffect(() => {
    const transfer = moved.current
    if (!transfer) return
    moved.current = undefined
    const panel = root.current!
    const button = panel.querySelector<HTMLButtonElement>('[data-effect="' + transfer.index + '"]')
    button?.focus({ preventScroll: true })
    button?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    if (!transfer.from) return
    const moves: Animation[] = []
    for (const { tile, effect, x, y } of tileBoxes(panel)) {
      const start = transfer.from.get(effect)!
      const dx = start.x - x, dy = start.y - y
      if (Math.abs(dx) + Math.abs(dy) < 1) continue
      moves.push(tile.animate([{ transform: 'translate(' + dx + 'px,' + dy + 'px)' }, { transform: 'translate(0)' }],
        { duration: 210, easing: 'cubic-bezier(.22,.66,.24,1)' }))
    }
    // The target already offers the return trip. Keep its painted
    // arrow pointing forward until landing or interrupted input.
    button?.setAttribute('data-travelling', '')
    return trackFlight(moves, () => button?.removeAttribute('data-travelling'), [panel])
  }, [first])
  return <div className="effectSplit" data-count={menu.effects.length} ref={root}>
    {!menu.groups && <div className="splitHelp" id={id} role="status" data-empty={!choice || undefined}>
      {choice ? t('Select an effect to move it.') : t('Each group needs an effect.')}
    </div>}
    {(['A', 'B'] as const).map(group => {
      const action = menu.groups?.[group]
      const other = group === 'A' ? 'B' : 'A'
      const content = <>
        <strong id={id + group}>{t('Group {group}', { group: display(group) })}</strong>
        {menu.effects.map((effect, i) => {
          const bit = 1 << i
          if ((first & bit ? 'A' : 'B') !== group) return null
          const label = translate(effect)
          if (action) return <span data-effect={i} key={i}>{richText(label)}</span>
          return <button type="button" data-effect={i} key={i}
            aria-label={t('Move {effect} to group {group}', { effect: display(text(label)), group: display(other) })}
            onClick={e => { if (e.detail < 2) move(i) }}>
            <span className="splitTile"><span>{richText(label)}</span><Glyph name="chevron" /></span>
          </button>
        })}
      </>
      return action ?
        <PanelCommand type="button" layout="splitGroup" data-group={group} key={group} {...board.control(action)}
          onClick={e => { if (e.detail < 2) board.pressed(action.key) }}>
          <span className="splitRows">{content}</span>
        </PanelCommand> :
        <div className="splitGroup" data-group={group} key={group} role="group" aria-labelledby={id + group}>{content}</div>
    })}
    {!menu.groups && <div className="splitConfirm">
      <PanelCommand type="button" tone="primary" {...board.control(choice?.action)}
        disabled={visibleLimit(!choice, 'selection')} aria-describedby={!choice ? id : undefined}
        onClick={e => {
          if (choice && e.detail < 2)
            board.pressed(choice.action.key, false, choice.reversed ? { reverseGroups: true } : {})
        }}>{t('Confirm split')}</PanelCommand>
    </div>}
  </div>
}
