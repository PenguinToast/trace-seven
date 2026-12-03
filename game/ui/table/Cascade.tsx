import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import type { Cascade, CascadeEffect, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { SubroutineNumber } from './Subroutines.tsx'
import { keywordText } from './keywordText.tsx'
import { Glyph } from '../icons.tsx'
import { boardFlash } from './motionElements.ts'
import { pileAnchor } from './pileAnchor.ts'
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

function rows(c: Cascade, named = false) {
  const card = cards[c.ice.id]
  return <div key={c.seq} data-cascade={c.seq}>
    {c.rows.map(({ status, label, effects }, i) => (
      <div key={i} data-status={status}>
        <i aria-hidden="true" />
        <SubroutineNumber index={c.standalone ? undefined : i} status={statuses[status]} />
        <span className="subText">
          {named && <b data-preview={card.art}>{card.title} · </b>}
          {keywordText(label)}
        </span>
        <strong>{effects?.length ? keywordText(effects.map(outcome).join(' · ')) : statuses[status]}</strong>
      </div>
    ))}
  </div>
}

export function IceCascade({ cascade: c, inspect, alsoFired }: {
  cascade: Cascade; inspect?: () => void; alsoFired?: Cascade[]
}) {
  const card = cards[c.ice.id]
  const fired = c.rows.flatMap((r, i) => r.status === 'fired' ? ['#' + (i + 1)] : [])
  const recap = c.complete && !c.standalone && fired.length ? 'Fired ' + fired.join(' → ') : ''
  return <section className="cascade" aria-label={card.title + ' subroutines'}>
    <header>
      {inspect
        ? <button className="bare" data-preview={card.art} onClick={inspect}>{card.title} <Glyph name="launch" /></button>
        : <span data-preview={card.art}>{card.title}</span>}
      <small>{recap || (c.complete ? 'Resolved' : 'Resolving')}</small>
    </header>
    {alsoFired?.map(other => rows(other, true))}
    {rows(c)}
  </section>
}

// Standalone instructions can fire on another server or from Archives.
// A piece just trashed by ZATO is already on its way there with Sever.
function firingSource(table: Element, ice: Cascade['ice'], previous: View) {
  const installed = table.querySelector('.icebank .face[data-uid="' + CSS.escape(ice.uid) + '"]')
  if (installed) return installed
  if (previous.corp.discard.some(f => f.uid === ice.uid && f.id === ice.id))
    return pileAnchor(table, 'corp', 'discard')?.el
}

// Only newly resolved rows sweep. All outcomes and the next decision
// are readable from the first frame, even if input interrupts the glow.
export function useIceCascade(view: View, timeline: string) {
  const desk = useRef<HTMLElement>(null)
  const previous = useRef<{ timeline: string; view: View } | undefined>(undefined)
  useLayoutEffect(() => {
    const before = previous.current
    previous.current = { timeline, view }
    if (before?.timeline !== timeline || document.documentElement.classList.contains('still')) return
    let step = 0
    const pulses: Animation[] = []
    for (const c of view.cascades ?? []) {
      const old = before.view.cascades?.find(x => x.seq === c.seq)
      const rows = desk.current?.querySelectorAll('[data-cascade="' + c.seq + '"] [data-status] > i')
      rows?.forEach((light, i) => {
        const { status, effects } = c.rows[i]
        if (status !== 'fired' || status === old?.rows[i]?.status) return
        const delay = Math.min(480, step++ * 155)
        if (c.standalone && !view.winner) {
          const source = firingSource(light.closest('.table')!, c.ice, before.view)
          // Damage and run stops already point back to installed ice.
          const traced = effects?.some(e => e.kind === 'endRun' || e.kind === 'damage')
          if (source && !(traced && source.closest('.icebank')))
            pulses.push(boardFlash(source, { color: '#ffc185', ms: 330, delay, style: 'rim', peak: .22 }))
        }
        light.animate([
          { opacity: 0, transform: 'translateX(-100%)' },
          { opacity: 1, offset: .26 },
          { opacity: .7, offset: .68 },
          { opacity: 0, transform: 'translateX(100%)' },
        ], { duration: duration(330), delay: duration(delay), easing: 'ease-out' }).id = 'boardMotion'
      })
    }
    for (const pulse of pulses) pulse.id = 'boardMotion'
    return () => { for (const pulse of pulses) pulse.cancel() }
  }, [timeline, view])
  return desk
}
