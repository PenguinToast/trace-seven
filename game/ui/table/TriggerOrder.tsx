import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import { useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { View } from '../../types.ts'
import { pickMotion } from '../cards/pickMotion.ts'
import { dragHint, useOrderDrag } from '../cards/useOrderDrag.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { AbilityButton } from './AbilityButton.tsx'
import type { TriggerEntry } from './TriggerQueue.tsx'
import type { BoardControls } from './useTableControls.ts'
import './triggerOrder.css'

type Order = NonNullable<NonNullable<View['reaction']>['order']>
const label = (e: TriggerEntry) => [e.name + (e.count ? ' ×' + e.count : '') + (e.copy ? ' #' + e.copy : ''), e.place].filter(Boolean).join(' · ')

export function TriggerAbility({ board, entry, badge, shared }: {
  board: BoardControls; entry: TriggerEntry; badge?: string; shared?: boolean
}) {
  const { t, text, translate } = useLanguage()
  const source = label(entry)
  const { a, face, detail } = entry
  // Highlight only the self-trash clause, never the credit or bonus.
  const parts = a.triggerMessage?.key === '@join' && a.triggerMessage.args
  const clauses = parts && Object.values(parts).filter(p => typeof p === 'object')
  const effect = parts && clauses && clauses.some(p => p.key === 'Trash this card')
    ? clauses.map((p, i) => <span key={i}>
        {i > 0 && String(parts.separator)}
        <span data-self-trash={p.key === 'Trash this card' || undefined}>{richText(translate(p))}</span>
      </span>)
    : richText(detail)
  return <AbilityButton controls={board} face={face} name={entry.name} count={entry.count} place={entry.place} copy={entry.copy}
    {...board.control(a)} data-kind={a.kind} className="resolveTrigger"
    data-income={a.triggerIncome || undefined}
    data-printed-rule={!shared && !a.triggerIncome && !a.triggerMessage && !a.triggerText || undefined}
    aria-label={text(t('Resolve') + ' ' + source)} aria-description={text(detail)}
    verb={shared ? t('Resolve') : effect}
    detail={badge && <mark>{t(catalogKey(badge))}</mark>} onClick={() => board.pressed(a.key)} />
}

function rowAt(list: HTMLOListElement, _x: number, y: number) {
  const rows = list.children
  for (let i = 0; i < rows.length; i++) {
    if (y <= rows[i].getBoundingClientRect().bottom) return i
  }
  return rows.length - 1
}

export function TriggerOrder({ board, entries, initial, order, children }: {
  board: BoardControls; entries: TriggerEntry[]; initial: string[]; order: Order; children: (rows: TriggerEntry[]) => ReactNode
}) {
  const { t } = useLanguage()
  const hint = useId()
  // A new decision or a changed menu resets this draft.
  const [sequence, setSequence] = useState(initial)
  const [picked, pick] = useState<number>()
  const moved = useRef<HTMLButtonElement>(undefined)
  const { list, drag, grab, guards } = useOrderDrag(rowAt, move, board.disabled, tap)
  const sources = new Map(entries.map(e => [e.a.key, e]))
  const rows = sequence.map(key => sources.get(key)!)
  const changes = order.previous ? [
    order.added.length && t('{0} new', { 0: order.added.length }),
    order.changed.length && t('{0} changed', { 0: order.changed.length }),
    order.missing && t('{0} no longer pending', { 0: order.missing }),
  ].filter(Boolean).join(' · ') : ''
  const repeat = order.previous && !changes && sequence.every((key, i) => initial[i] === key)

  function move(from: number, to: number) {
    pick(undefined)
    if (from === to || to < 0 || to >= rows.length) return
    moved.current = list.current!.children[from].querySelector('button')!
    const next = [...sequence]
    next.splice(to, 0, ...next.splice(from, 1))
    setSequence(next)
  }
  function tap(index: number) {
    if (rows.length === 2) move(index, 1 - index)
    else if (picked === undefined) pick(index)
    else move(picked, index)
  }
  useLayoutEffect(() => {
    const handle = moved.current
    if (!handle) return
    moved.current = undefined
    handle.focus({ preventScroll: true })
    handle.scrollIntoView({ block: 'nearest' })
    if (pickMotion(handle))
      handle.parentElement!.animate([{ opacity: .5 }, {}], { duration: 170 }).id = 'boardMotion'
  }, [sequence])

  return <section className="triggerOrder" aria-label={t('Simultaneous abilities')}>
    {changes && <span>{changes}</span>}
    <button className="primary" title={t(repeat ? 'Only the order carries over. You’ll still make each choice.' : 'Resolve from top to bottom')}
      onClick={() => board.pressed(sequence[0], false, { orderKeys: sequence })}>
      {repeat && <Glyph name="retry" />} {t(repeat ? 'Repeat last order' : 'Use shown order')}
    </button>
    {children(rows)}
    <small id={hint} role="status" hidden={picked === undefined}>{picked === undefined
      ? t('Drag or tap numbers to reorder.')
      : t('Choose a position for {0}.', { 0: display(label(rows[picked])) })}</small>
    <ol ref={list} {...guards} aria-label={t('Resolve from top to bottom')} onKeyDown={e => {
      if (e.key === 'Escape' && picked !== undefined) {
        e.stopPropagation()
        pick(undefined)
      }
    }}>
      {rows.map((entry, i) => {
        const { face } = entry
        const badge = order.added.includes(face.uid) ? 'New' : order.changed.includes(face.uid) ? 'Changed' : ''
        const source = label(entry)
        return <li key={entry.a.key} data-drag={i === drag?.from || undefined}
          data-drop={i !== drag?.to || i === drag.from ? undefined : i < drag.from ? 'before' : 'after'}>
          <button className="triggerNumber" title={t(dragHint)} aria-describedby={hint}
            aria-label={picked !== undefined ? t('Move to {0}', { 0: display('#' + (i + 1)) })
              : t('Move') + ' ' + source + ' · #' + (i + 1)}
            aria-keyshortcuts="ArrowUp ArrowDown Home End" aria-pressed={rows.length > 2 ? i === picked : undefined}
            onPointerDown={e => grab(e, i)} onClick={() => tap(i)}
            onKeyDown={e => {
              const to = { ArrowUp: i - 1, ArrowDown: i + 1, Home: 0, End: rows.length - 1 }[e.key]
              if (to === undefined) return
              e.stopPropagation()
              e.preventDefault()
              move(i, to)
            }}>
            <Glyph name="handle" />{i + 1}
          </button>
          <TriggerAbility board={board} entry={entry} badge={badge} />
        </li>
      })}
    </ol>
  </section>
}
