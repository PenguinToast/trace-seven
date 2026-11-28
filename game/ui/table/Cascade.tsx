import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import type { Cascade, CascadeEffect, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { SubroutineNumber } from './Subroutines.tsx'
import { keywordText } from './keywordText.tsx'
import { Glyph } from '../icons.tsx'
import './cascade.css'

function outcome(effect: CascadeEffect) {
  if (effect.kind === 'endRun') return 'Run ended'
  if (effect.kind === 'damage') return effect.amount + ' ' + effect.type + ' damage'
  const side = effect.side === 'corp' ? 'Corp ' : ''
  if (effect.kind === 'credits') return side + effect.before + ' → ' + effect.after + '₡'
  const delta = effect.after - effect.before
  return (delta > 0 ? '+' : '−') + Math.abs(delta) + (Math.abs(delta) === 1 ? ' tag' : ' tags')
}

const statuses = { broken: 'Broken', skipped: 'Skipped', fired: 'Fired', resolving: 'Resolving', live: 'Pending' }

export function IceCascade({ cascade: c, inspect }: { cascade: Cascade; inspect?: () => void }) {
  const card = cards[c.ice.id]
  const fired = c.rows.flatMap((r, i) => r.status === 'fired' ? ['#' + (i + 1)] : [])
  const recap = c.complete && !c.standalone && fired.length ? 'Fired ' + fired.join(' → ') : ''
  return <section className="cascade" aria-label={card.title + ' subroutines'} data-cascade={c.seq}>
    <header>
      {inspect
        ? <button className="bare" data-preview={card.art} onClick={inspect}>{card.title} <Glyph name="launch" /></button>
        : <span data-preview={card.art}>{card.title}</span>}
      <small>{recap || (c.complete ? 'Resolved' : 'Resolving')}</small>
    </header>
    {c.rows.map(({ status, label, effects }, i) => (
      <div key={i} data-status={status}>
        <i aria-hidden="true" />
        <SubroutineNumber index={c.standalone ? undefined : i} status={statuses[status]} />
        <span className="subText">{keywordText(label)}</span>
        <strong>{effects?.length ? keywordText(effects.map(outcome).join(' · ')) : statuses[status]}</strong>
      </div>
    ))}
  </section>
}

// Only newly resolved rows sweep. All outcomes and the next decision
// are readable from the first frame, even if input interrupts the glow.
export function useIceCascade(view: View, timeline: string, review: boolean) {
  const desk = useRef<HTMLElement>(null)
  const previous = useRef<{ timeline: string; view: View } | undefined>(undefined)
  useLayoutEffect(() => {
    const before = previous.current
    previous.current = { timeline, view }
    if (review || before?.timeline !== timeline || document.documentElement.classList.contains('still')) return
    let step = 0
    for (const c of view.cascades ?? []) {
      const old = before.view.cascades?.find(x => x.seq === c.seq)
      const rows = desk.current?.querySelectorAll('[data-cascade="' + c.seq + '"] [data-status] > i')
      rows?.forEach((light, i) => {
        const status = c.rows[i].status
        if (status !== 'fired' || status === old?.rows[i]?.status) return
        light.animate([
          { opacity: 0, transform: 'translateX(-100%)' },
          { opacity: 1, offset: .26 },
          { opacity: .7, offset: .68 },
          { opacity: 0, transform: 'translateX(100%)' },
        ], { duration: duration(330), delay: duration(Math.min(480, step++ * 155)), easing: 'ease-out' }).id = 'boardMotion'
      })
    }
  }, [timeline, view, review])
  return desk
}
