import { useLayoutEffect, useRef, useState } from 'react'
import type { Action, Face } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'

type Row = { a: Action; face: Face }
type Drag = { key: string; start: string[] }

// A drag handle leaves the art free for long-press and the list free to
// scroll. Arrow buttons make the same edits on touch or from the keyboard.
export function DeckOrder({ rows, offset, edit, inspect, disabled }: {
  rows: Row[]; offset: number; edit: (keys: string[]) => void
  inspect: (f: Face) => void; disabled: boolean
}) {
  const list = useRef<HTMLOListElement>(null)
  const [drag, setDrag] = useState<Drag>()
  const positions = useRef(new Map<Element, number>())
  const keys = rows.map(({ a }) => a.key)
  function move(key: string, to: number) {
    if (disabled || to < 0 || to >= keys.length || keys[to] === key) return
    const next = keys.filter(k => k !== key)
    next.splice(to, 0, key)
    edit(next)
  }
  useLayoutEffect(() => {
    const parent = list.current!
    const still = parent.closest('.still')
    for (const el of parent.querySelectorAll('li')) {
      const top = el.offsetTop, previous = positions.current.get(el)
      positions.current.set(el, top)
      if (still || previous === undefined || previous === top) continue
      el.animate([{ translate: '0 ' + (previous - top) + 'px' }, { translate: '0 0' }],
        { duration: 150, easing: 'ease-out' }).id = 'boardMotion'
    }
  })
  return <ol className="deckOrder pickList" ref={list} aria-label="New order from top"
    onPointerMove={e => {
      if (!drag || !e.currentTarget.hasPointerCapture(e.pointerId)) return
      const el = e.currentTarget
      const y = e.clientY - el.getBoundingClientRect().top
      if (y < 24 || y > el.clientHeight - 24) el.scrollTop += y < 24 ? -16 : 16
      const i = [...el.querySelectorAll('li')].findIndex(row => y + el.scrollTop < row.offsetTop + row.offsetHeight)
      move(drag.key, i < 0 ? rows.length - 1 : i)
    }}
    onLostPointerCapture={() => setDrag(undefined)}
    onPointerCancel={() => drag && edit(drag.start)}>
    {rows.map(({ a, face }, i) => {
      const n = offset + i + 1
      const card = cards[face.id!]
      return <li key={a.key} data-top={n === 1 || undefined} data-drag={a.key === drag?.key || undefined}>
        <span className="orderNumber" onPointerDown={e => {
          if (!e.isPrimary || e.button !== 0 || disabled) return
          list.current!.setPointerCapture(e.pointerId)
          setDrag({ key: a.key, start: keys })
        }}>{n === 1 ? 'Top' : n}<Glyph name="handle" /></span>
        <button className="bare orderFace" data-preview={card?.art} aria-label={'Inspect ' + a.label}
          onClick={() => inspect(face)}>
          <img src={card?.art} alt="" draggable={false} />
          <span>{a.label}<small>{card?.type}{a.deckPosition !== n && ' · was #' + a.deckPosition}</small></span>
        </button>
        <div className="orderArrows">
          {(['up', 'down'] as const).map((direction, j) => {
            const to = i + (j ? 1 : -1)
            return <button key={direction} className="bare" disabled={disabled}
              aria-disabled={to < 0 || to >= rows.length}
              aria-label={'Move ' + a.label + ' ' + direction + ' from position ' + n}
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
}
