import { useCardArt } from './artwork.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import type { Action, Face } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { pickMotion } from './pickMotion.ts'

type Row = { a: Action; face: Face }
type Drag = { key: string; start: string[] }

// Two taps swap positions. Dragging the numbered handle inserts instead.
// Leave the card itself free for long-press and the list free to scroll.
export function DeckOrder({ rows, offset, edit, inspect, disabled }: {
  rows: Row[]; offset: number; edit: (keys: string[]) => void
  inspect: (f: Face) => void; disabled: boolean
}) {
  const cardArt = useCardArt()
  const list = useRef<HTMLOListElement>(null)
  const [drag, setDrag] = useState<Drag>()
  const [armed, arm] = useState<string>()
  const positions = useRef(new Map<HTMLElement, [number, number]>())
  const keys = rows.map(({ a }) => a.key)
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
      <span aria-hidden={!!armed}>Tap two cards to swap. Drag a number to move.</span>
      {armed && <span>Choose a card to swap with #{keys.indexOf(armed) + offset + 1}.</span>}
    </div>
    <ol className="deckOrder pickList" ref={list} aria-label="New order from top"
      onPointerMove={e => {
        if (!drag || !e.currentTarget.hasPointerCapture(e.pointerId)) return
        const el = e.currentTarget, y = e.clientY - el.getBoundingClientRect().top
        if (y < 20 || y > el.clientHeight - 20) el.scrollTop += y < 20 ? -14 : 14
        const to = [...el.querySelectorAll('li')].findIndex(row => {
          const r = row.getBoundingClientRect()
          return e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom
        })
        move(drag.key, to)
      }}
      onLostPointerCapture={() => setDrag(undefined)}
      onPointerCancel={() => drag && edit(drag.start)}>
      {rows.map(({ a, face }, i) => {
        const n = offset + i + 1
        const card = cards[face.id!]
        return <li key={a.key} data-armed={a.key === armed || undefined}
          data-top={n === 1 || undefined} data-drag={a.key === drag?.key || undefined}>
          <button className="bare orderFace" data-preview={cardArt(card.art)} disabled={disabled}
            aria-pressed={a.key === armed} aria-label={'Swap ' + a.label + ' at position ' + n}
            onContextMenu={e => { e.preventDefault(); inspect(face) }}
            onClick={e => {
              const button = e.currentTarget
              if (e.ctrlKey || e.shiftKey) return inspect(face)
              swap(a.key)
              if (!e.detail) requestAnimationFrame(() => button.focus())
            }}>
            <img src={cardArt(card.art)} alt="" draggable={false} />
            <span>{a.label}<small>{a.deckPosition && a.deckPosition !== n ? 'was #' + a.deckPosition : card.type}</small></span>
          </button>
          <span className="orderNumber" onPointerDown={e => {
            if (!e.isPrimary || e.button !== 0 || disabled) return
            list.current!.setPointerCapture(e.pointerId)
            arm(undefined)
            setDrag({ key: a.key, start: keys })
          }}>{n === 1 ? 'Top' : n}<Glyph name="handle" /></span>
          <button className="bare pickInfo" aria-label={'Inspect ' + a.label + ' at position ' + n}
            onClick={() => inspect(face)}><Glyph name="info" /></button>
          <div className="orderArrows">
            {(['up', 'down'] as const).map((direction, j) => {
              const to = i + (j ? 1 : -1)
              return <button key={direction} className="bare" disabled={disabled}
                aria-disabled={to < 0 || to >= rows.length}
                aria-label={'Move ' + a.label + (j ? ' later' : ' earlier') + ' from position ' + n}
                onClick={e => {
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
