import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import type { Cascade, CascadeEffect, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { SubroutineNumber } from './Subroutines.tsx'
import { keywordText } from './keywordText.tsx'
import { glossaryEntry } from './lessonTerms.ts'
import { useCardArt } from '../cards/artwork.ts'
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

function CascadeRows({ cascade: c, named, runContinues }: { cascade: Cascade; named?: boolean; runContinues?: boolean }) {
  const { card: localize, t, locale } = useLanguage()
  const art = useCardArt()
  const card = localize(cards[c.ice.id])
  return <div data-cascade={c.seq}>
    {c.rows.map(({ status, label, effects, prevented }, i) => {
      const stop = prevented?.some(p => p.kind === 'endRun')
      const result = effects?.length ? keywordText(effects.map(outcome).join(' · '))
        : t(prevented?.length && status === 'fired' ? 'Prevented' : statuses[status])
      return <div key={i} data-status={status} data-prevented={prevented?.length || undefined}>
        <i aria-hidden="true" />
        <SubroutineNumber index={c.standalone ? undefined : i} status={statuses[status]} />
        <span className="subText">
          {named && <b data-preview={art(card.art)}>{card.title} · </b>}
          {keywordText(label, undefined, false, stop ? glossaryEntry('End the run') : undefined)}
        </span>
        <strong>{result}</strong>
        {prevented?.map((p, j) => {
          const source = cards[p.source]
          const detail = p.kind === 'damage' ? p.amount + ' ' + p.type + ' damage prevented'
            : runContinues && c.complete ? 'Run continues'
            : effects?.length || status !== 'fired' ? 'Stop prevented' : undefined
          return <span className="preventionSource" key={j}>
            <b data-preview={art(source.art)}><img alt="" src={art(source.art)} />{localize(source).title}</b>
            {detail && <span>{p.kind === 'damage' && locale !== 'en'
              ? t('Prevented') + ' ' + t(p.amount + ' ' + p.type + ' damage') : t(detail)}</span>}
          </span>
        })}
      </div>
    })}
  </div>
}

export function IceCascade({ cascade: c, inspect, alsoFired, runContinues }: {
  cascade: Cascade; inspect?: () => void; alsoFired?: Cascade[]; runContinues?: boolean
}) {
  const { card: localize, t } = useLanguage()
  const card = localize(cards[c.ice.id])
  const preview = useCardArt()(card.art)
  const fired = c.rows.flatMap((r, i) => r.status === 'fired' ? ['#' + (i + 1)] : [])
  const recap = c.complete && !c.standalone && fired.length ? t('Fired') + ' ' + fired.join(' → ') : ''
  return <section className="cascade" aria-label={card.title + ' · ' + t('Subroutines')}>
    <header>
      {inspect
        ? <button className="bare" data-preview={preview} onClick={inspect}>{card.title} <Glyph name="launch" /></button>
        : <span data-preview={preview}>{card.title}</span>}
      <small>{recap || t(c.complete ? 'Resolved' : 'Resolving')}</small>
    </header>
    {alsoFired?.map(other => <CascadeRows key={other.seq} cascade={other} named />)}
    <CascadeRows cascade={c} runContinues={runContinues} />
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
        const { status, effects, prevented } = c.rows[i]
        const previous = old?.rows[i]
        // Damage can be reduced by several cards across separate decisions.
        // A later click finishing the same instruction must not repeat it.
        if (prevented?.length ? prevented.length === previous?.prevented?.length
          : status !== 'fired' || status === previous?.status) return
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
