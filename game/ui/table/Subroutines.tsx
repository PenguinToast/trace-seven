import { useState } from 'react'
import { cards } from '../../catalog.ts'
import { breakCost, canBreak } from '../../engine/breakPlan.ts'
import type { Action, BreakQuote, Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { creditWords } from '../symbols.ts'
import { text } from '../shared.tsx'
import type { BoardControls } from './useTableControls.ts'
import './subroutines.css'

type Offer = Action & { breakQuote: BreakQuote }
const none: number[] = []

// A selection is local to this decision. The board and the sidebar always
// quote the same targets, including when only part of the ice is affordable.
export function useBreakSelection(actions: Action[], chosen?: Face) {
  const [picked, pick] = useState(none)
  const offers = actions.filter((a): a is Offer => !!a.breakQuote && (!chosen || a.card === chosen.uid))
  const sources = picked.length ? offers.filter(a => canBreak(a.breakQuote, picked)) : []
  const toggle = (index: number) => pick(
    picked.includes(index) ? picked.filter(i => i !== index) : [...picked, index].sort((a, b) => a - b)
  )
  return { picked, sources, offers, pick, toggle, clear: () => pick(none) }
}

export function breakPrice(q: BreakQuote, n: number) {
  if (q.otherCost) return q.otherCost.replace(/^trash .+/i, 'Trash').replace(/ counter$/, '')
  const { credits, clicks } = breakCost(q, n)
  return clicks ? clicks + (clicks === 1 ? ' click' : ' clicks') : credits + '₡'
}

function SubLabel({ mark, label }: { mark: 'close' | 'check' | number; label: string }) {
  return <>
    <span aria-hidden="true" className="subSheen" />
    <span aria-hidden="true" className="subNumber">{typeof mark === 'number' ? mark : <Glyph name={mark} />}</span>
    <span className="subText">{label}</span>
  </>
}

export function SubStatus({ sub, index }: {
  sub: NonNullable<Face['subs']>[number]
  index: number
}) {
  const status = sub.broken ? 'Broken' : sub.fired ? 'Fired' : 'Unbroken'
  return (
    <div className={'subRow ' + (sub.broken ? 'wasBroken' : sub.fired ? 'wasFired' : 'sub')} data-sub={index}>
      <span className="sr-only">{status} subroutine {index + 1}. </span>
      <SubLabel mark={sub.broken ? 'close' : sub.fired ? 'check' : index + 1} label={text(sub.label)} />
    </div>
  )
}

export function Subroutines({ controls, ice, manual, disabled }: {
  controls: BoardControls
  ice: Face
  manual: Action[]
  disabled: boolean
}) {
  const { breaks, pressed, control, setHighlight } = controls
  const { picked, offers, sources, toggle, clear } = breaks
  const n = picked.length
  const multi = sources.length > 1
  const max = Math.max(0, ...offers.map(a => a.breakQuote.max))
  const remaining = ice.subs!.flatMap((s, i) => s.broken || s.fired ? [] : [i])
  const live = remaining.length
  const markAll = live > 3 && offers.some(a => canBreak(a.breakQuote, remaining))
  const heading = multi ? 'Break ' + n + ' with…'
    : n ? n + ' selected' + (n < live ? ' · Leave ' + (live - n) : '')
    : max < live ? 'Select up to ' + max + ' to break'
    : markAll ? 'Select breaks' : 'Select subroutines to break'
  return (
    <fieldset className="breakPicker" disabled={disabled} aria-label="Ice subroutines">
      {!manual.length && (
        <div className="breakHeading">
          <span>{heading}</span>
          {n ? <button className="bare" onClick={clear}>Clear</button>
            : markAll && <button className="bare" onClick={() => breaks.pick(remaining)}>Select all</button>}
        </div>
      )}
      {ice.subs!.map((sub, i) => {
        const action = manual.find(a => a.subIndex === i)
        const selected = picked.includes(i)
        const available = manual.length
          ? !!action
          : selected || offers.some(a => canBreak(a.breakQuote, max === 1 ? [i] : [...picked, i]))
        const label = text(sub.label)
        if (sub.broken || sub.fired) return <SubStatus sub={sub} index={i} key={i} />
        return (
          <button
            key={i}
            className="subRow"
            data-sub={i}
            {...control(action)}
            aria-label={(action ? 'Break' : 'Select') + ' subroutine ' + (i + 1) + ' · ' + label}
            aria-pressed={manual.length ? undefined : selected}
            disabled={!available}
            title={available ? undefined : n ? 'No single ability can break these together' : 'Cannot break with this ability'}
            onClick={() => {
              if (action) pressed(action.key)
              else if (max === 1 && !selected) breaks.pick([i])
              else toggle(i)
            }}
          >
            <SubLabel mark={selected ? 'check' : i + 1} label={label} />
          </button>
        )
      })}
      {!!n && (
        <div className={'breakOffers' + (multi ? ' multi' : '')} aria-live="polite">
          {sources.map(a => {
            const q = a.breakQuote
            const copies = controls.v.rig.filter(f => f.id === a.id)
            const suffix = copies.length > 1 ? ' #' + (copies.findIndex(f => f.uid === a.card) + 1) : ''
            const name = cards[a.id!].title + suffix
            const price = breakPrice(q, n)
            const math = q.boost ? q.boost + '₡ boost + ' + (breakCost(q, n).credits - q.boost) + '₡ break' : undefined
            return (
              <button
                key={a.key}
                className="breakConfirm"
                data-trash={price === 'Trash' || undefined}
                aria-label={'Break ' + n + ' with ' + name + ' · ' + creditWords(price)}
                title={math && creditWords(math)}
                aria-description={math && creditWords(math)}
                onPointerEnter={() => setHighlight(a.card!)}
                onFocus={() => setHighlight(a.card!)}
                onPointerLeave={() => setHighlight('')}
                onBlur={() => setHighlight('')}
                onClick={e => { if (e.detail < 2) controls.breakSelected(a) }}
              >
                <span>{!multi && 'Break ' + n + ' · '}{name}</span><strong>{price}</strong>
                {math && !multi && <span className="breakMath">{math}</span>}
              </button>
            )
          })}
        </div>
      )}
    </fieldset>
  )
}
