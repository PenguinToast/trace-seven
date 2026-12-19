import { catalogKey } from '../i18n/messages.ts'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from './artwork.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import type { Action, Face } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { inspectMenu } from './inspectMenu.ts'
import { pickMotion } from './pickMotion.ts'
import { dragHint, useOrderDrag } from './useOrderDrag.ts'

type Row = { a: Action; face: Face }

function cardAt(list: HTMLOListElement, x: number, y: number) {
  return [...list.querySelectorAll('li')].findIndex(row => {
    const box = row.getBoundingClientRect()
    return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom
  })
}

// Two taps swap positions. Dragging the numbered handle inserts instead.
// Leave the card itself free for long-press and the list free to scroll.
export function DeckOrder({ rows, offset, edit, inspect, disabled }: {
  rows: Row[]; offset: number; edit: (keys: string[]) => void
  inspect: (f: Face) => void; disabled: NativeDisabled
}) {
  const { label, t } = useLanguage()
  const cardArt = useCardArt()
  const [armed, arm] = useState<string>()
  const positions = useRef(new Map<HTMLElement, [number, number]>())
  const keys = rows.map(({ a }) => a.key)
  const { list, drag, grab, guards } = useOrderDrag(cardAt, (from, to) => move(keys[from], to), disabled)
  const shown = rows.slice()
  if (drag && drag.to >= 0) shown.splice(drag.to, 0, ...shown.splice(drag.from, 1))
  function move(key: string, to: number) {
    if (disabled || to < 0 || to >= keys.length || keys[to] === key) return
    arm(undefined)
    const next = keys.filter(k => k !== key)
    next.splice(to, 0, key)
    edit(next)
  }
  function swap(key: string) {
    if (!armed) return arm(key)
    if (key !== armed) edit(keys.map(k => k === key ? armed : k === armed ? key : k))
    arm(undefined)
  }
  useLayoutEffect(() => {
    const parent = list.current!
    for (const row of parent.querySelectorAll('li')) {
      const x = row.offsetLeft, y = row.offsetTop, previous = positions.current.get(row)
      positions.current.set(row, [x, y])
      if (!previous || x === previous[0] && y === previous[1] || !pickMotion(parent)) continue
      // Buttons stay put for fast edits. Retarget only the moving face.
      const el = row.querySelector('img')!
      const start = el.getBoundingClientRect()
      el.getAnimations().forEach(a => a.cancel())
      const end = el.getBoundingClientRect()
      const dx = previous[0] - x + start.left - end.left
      const dy = previous[1] - y + start.top - end.top
      el.animate([
        { translate: dx + 'px ' + dy + 'px', zIndex: 1 },
        { translate: dx / 2 + 'px ' + (dy / 2 - Math.sign(dx) * 7) + 'px', rotate: Math.sign(dx) * 3 + 'deg', zIndex: 1 },
        { translate: '0 0', zIndex: 1 },
      ], { duration: drag ? 135 : 240, easing: 'ease-out' }).id = 'boardMotion'
    }
  })
  return <>
    <div className="orderHint pickHint" role="status">
      <span aria-hidden={!!armed || !!drag}>{t('Tap two cards to swap. Drag a number to move.')}</span>
      <span aria-hidden={!drag}>{t(dragHint)}</span>
      {armed && <span>{t('Choose a card to swap with #')}{keys.indexOf(armed) + offset + 1}.</span>}
    </div>
    <ol className="deckOrder pickList" ref={list} {...guards} aria-label={t('New order from top')}>
      {shown.map(({ a, face }, i) => {
        const n = offset + i + 1
        const card = cards[face.id!]
        const name = label(a)
        return <li key={a.key} data-armed={a.key === armed || undefined}
          data-top={n === 1 || undefined} data-drag={i === drag?.to || undefined}>
          <button className="bare orderFace" data-preview={cardArt(card.art)} disabled={disabled}
            aria-pressed={a.key === armed} aria-label={t('Swap') + ' ' + name + ' · #' + n}
            onContextMenu={e => inspectMenu(e, () => inspect(face))}
            onClick={e => {
              const button = e.currentTarget
              if (e.ctrlKey || e.shiftKey) return inspect(face)
              swap(a.key)
              if (!e.detail) requestAnimationFrame(() => button.focus())
            }}>
            <img src={cardArt(card.art)} alt="" draggable={false} />
            <span>{name}<small>{a.deckPosition && a.deckPosition !== n ? t('was #') + a.deckPosition : t(catalogKey(card.type))}</small></span>
          </button>
          <span className="orderNumber" onPointerDown={e => {
            if (!e.isPrimary || e.button !== 0 || disabled || drag) return
            arm(undefined)
            grab(e, i)
          }}>{n === 1 ? t('Top') : n}<Glyph name="handle" /></span>
          <button className="bare pickInfo" aria-label={t('Inspect') + ' ' + name + ' · #' + n}
            onContextMenu={e => inspectMenu(e, () => inspect(face))}
            onClick={() => inspect(face)}><Glyph name="info" /></button>
          <div className="orderArrows">
            {(['up', 'down'] as const).map((direction, j) => {
              const to = i + (j ? 1 : -1)
              const atEdge = visibleLimit(to < 0 || to >= rows.length, 'position')
              return <button key={direction} className="bare" disabled={disabled}
                aria-disabled={atEdge}
                aria-label={t('Move') + ' ' + name + ' · #' + n + ' → #' + (to + offset + 1)}
                onClick={atEdge ? undefined : e => {
                  const button = e.currentTarget
                  move(a.key, to)
                  if (!e.detail) requestAnimationFrame(() => button.focus())
                }}><Glyph name={direction} /></button>
            })}
          </div>
        </li>
      })}
    </ol>
  </>
}
