import { useLayoutEffect, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import type { Face, View } from '../../types.ts'
import { pickMotion } from '../cards/pickMotion.ts'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText } from '../shared.tsx'
import { useFaceArt } from './presentation.ts'
import type { TriggerEntry } from './TriggerQueue.tsx'
import type { BoardControls } from './useTableControls.ts'
import './turnOrder.css'

type Order = NonNullable<NonNullable<View['reaction']>['order']>
const label = (e: TriggerEntry) => [e.name, e.place].filter(Boolean).join(' · ')

export function TurnOrder({ board, entries, order }: {
  board: BoardControls; entries: TriggerEntry[]; order: Order
}) {
  const faceArt = useFaceArt()
  const [editing, edit] = useState(false)
  const sources = new Map(entries.map(e => [e.face.uid, e]))
  const rows = order.cards.map(uid => sources.get(uid)!)
  if (rows.length !== entries.length || rows.some(row => !row)) return null
  const changes = order.previous ? [
    order.added.length && order.added.length + ' new',
    order.changed.length && order.changed.length + ' changed',
    order.missing && order.missing + ' no longer pending',
  ].filter(Boolean).join(' · ') : ''
  const repeat = order.previous && !changes
  function resolve(order: TriggerEntry[]) {
    const orderKeys = order.map(e => e.a.key)
    edit(false)
    board.pressed(orderKeys[0], false, { orderKeys })
  }
  return <section className="turnOrder" aria-label="Turn start order">
    <div>
      {repeat && <button className="primary" onClick={() => resolve(rows)}>
        <Glyph name="retry" /> Repeat last order
      </button>}
      <button aria-haspopup="dialog" onClick={() => edit(true)}>
        <Glyph name="edit" /> {changes ? 'Review order' : 'Edit order'}
      </button>
    </div>
    {changes && <span>{changes}</span>}
    {repeat && <div className="orderPreview">
      {rows.slice(0, 3).map((row, i) => <span key={row.face.uid} data-preview={faceArt(row.face)}
        {...board.preview.link(undefined, row.face.uid)}>
        {!!i && <Glyph name="chevron" />}
        {rows.some(e => e !== row && e.name === row.name) ? label(row) : row.name}
      </span>)}
      {rows.length > 3 && <span>+{rows.length - 3} more</span>}
    </div>}
    {editing && <OrderEditor initial={rows} order={order} changes={changes}
      resolve={resolve} close={() => edit(false)} />}
  </section>
}

function OrderEditor({ initial, order, changes, resolve, close }: {
  initial: TriggerEntry[]; order: Order; changes: string
  resolve: (rows: TriggerEntry[]) => void; close: () => void
}) {
  const faceArt = useFaceArt()
  const [rows, setRows] = useState(initial)
  const [inspect, setInspect] = useState<Face>()
  const [drag, setDrag] = useState<number>()
  const [gap, setGap] = useState(0)
  const list = useRef<HTMLOListElement>(null)
  const y = useRef(0)
  const scrolling = useRef(0)
  const moved = useRef<{ row: HTMLElement; focus?: HTMLButtonElement }>(undefined)
  const tops = useRef(new Map<HTMLElement, number>())
  function move(i: number, to: number, focus?: HTMLButtonElement) {
    if (to < 0 || to >= rows.length || i === to) return
    const nodes = list.current!.querySelectorAll('li')
    moved.current = { row: nodes[i], focus }
    for (const row of nodes) tops.current.set(row, row.offsetTop)
    const next = [...rows]
    next.splice(to, 0, ...next.splice(i, 1))
    setRows(next)
  }
  useLayoutEffect(() => {
    const target = moved.current
    if (!target) return
    target.focus?.focus({ preventScroll: true })
    target.row.scrollIntoView({ block: 'nearest' })
    if (!pickMotion(target.row)) return
    // Slide the labels without moving the hit targets for rapid taps.
    for (const [row, start] of tops.current) {
      const delta = start - row.offsetTop
      if (!delta) continue
      const el = row.querySelector('.reactionOption')!
      el.getAnimations().forEach(a => a.cancel())
      el.animate([{ translate: '0 ' + Math.sign(delta) * 16 + 'px', opacity: .4 }, {}],
        { duration: 170, easing: 'ease-out' }).id = 'boardMotion'
    }
  }, [rows])
  function insertAt(clientY: number) {
    const nodes = list.current!.querySelectorAll('li')
    for (let i = 0; i < nodes.length; i++) {
      const box = nodes[i].getBoundingClientRect()
      if (clientY < box.top + box.height / 2) return i
    }
    return nodes.length
  }
  function trackDrop() {
    scrolling.current = 0
    const el = list.current!
    const box = el.getBoundingClientRect()
    const step = y.current < box.top + 22 ? -7 : y.current > box.bottom - 22 ? 7 : 0
    if (step) {
      const before = el.scrollTop
      el.scrollTop += step
      if (el.scrollTop !== before) scrolling.current = requestAnimationFrame(trackDrop)
    }
    setGap(insertAt(y.current))
  }
  useLayoutEffect(() => () => {
    cancelAnimationFrame(scrolling.current)
    scrolling.current = 0
  }, [drag])

  return <Modal close={close} label="Turn start order">
    <div className="orderEditor">
      <h2>Turn start order</h2>
      <div>Drag numbers or use arrows. Earlier effects can change later ones.
        {changes && <strong> {changes}</strong>}
      </div>
      <ol ref={list} aria-label="Resolve from top to bottom"
        onPointerMove={e => {
          if (!e.currentTarget.hasPointerCapture(e.pointerId)) return
          y.current = e.clientY
          if (!scrolling.current) scrolling.current = requestAnimationFrame(trackDrop)
        }}
        onPointerUp={e => {
          if (drag === undefined || !e.currentTarget.hasPointerCapture(e.pointerId)) return
          const next = insertAt(e.clientY)
          move(drag, next > drag ? next - 1 : next)
        }}
        onLostPointerCapture={() => setDrag(undefined)}>
        {rows.map((entry, i) => {
          const { face, name, detail, place } = entry
          const badge = !changes ? '' : order.added.includes(face.uid) ? 'New' :
            order.changed.includes(face.uid) ? 'Changed' : ''
          return <li key={face.uid} data-drag={i === drag || undefined}
            data-drop={drag === undefined ? undefined : i === gap ? 'before' :
              gap === rows.length && i === gap - 1 ? 'after' : undefined}>
            <span className="triggerNumber" aria-hidden onPointerDown={e => {
              if (!e.isPrimary || e.button !== 0 || drag !== undefined) return
              list.current!.setPointerCapture(e.pointerId)
              y.current = e.clientY
              setDrag(i)
              setGap(i)
            }}>{i + 1}<Glyph name="handle" /></span>
            <button className="bare" data-preview={faceArt(face)}
              aria-label={'Inspect ' + label(entry)} aria-description={detail}
              onClick={() => setInspect(face)}>
              <span className="reactionOption">
                <strong>{name} {place && <em>· {place} </em>}
                  {badge && <mark>{badge}</mark>} <Glyph name="info" /></strong>
                <span>{richText(detail)}</span>
              </span>
            </button>
            {(['up', 'down'] as const).map(direction => {
              const to = direction === 'up' ? i - 1 : i + 1
              return <button className="bare" key={direction} aria-disabled={to < 0 || to >= rows.length}
                aria-label={'Move ' + label(entry) + ' ' + direction + ' from position ' + (i + 1)}
                onClick={e => move(i, to, e.detail ? undefined : e.currentTarget)}
                onKeyDown={e => {
                  const to = { ArrowUp: i - 1, ArrowDown: i + 1, Home: 0, End: rows.length - 1 }[e.key]
                  if (to === undefined) return
                  e.preventDefault()
                  move(i, to, e.currentTarget)
                }}><Glyph name={direction} /></button>
            })}
          </li>
        })}
      </ol>
      <div className="orderActions">
        <span>Only the order carries over. You’ll still make each choice.</span>
        <button className="primary" onClick={() => resolve(rows)}>Resolve {rows.length} in order</button>
      </div>
    </div>
    {inspect && <Modal close={() => setInspect(undefined)} wide>
      <Details card={cards[inspect.id!]} face={inspect} />
    </Modal>}
  </Modal>
}
