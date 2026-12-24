import { cardLabel } from '../cards/names.ts'
import { damage } from '../../engine/logMessages.ts'
import { signedValue, english, joinMessages, msg, named } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useId, useLayoutEffect, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import type { Cascade, CascadeEffect, CascadeRow, Face, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { SubroutineResult } from './SubroutineRow.tsx'
import { displayKeywords } from './keywordText.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { Glyph } from '../icons.tsx'
import { boardFlash } from './motionElements.ts'
import { pileAnchor } from './pileAnchor.ts'
import { observeResize } from './observeLayout.ts'
import './cascade.css'

function outcome(effect: CascadeEffect) {
  if (effect.kind === 'endRun') return msg('Run ended')
  if (effect.kind === 'damage') return damage(effect.amount, effect.type)
  if (effect.kind === 'credits') {
    const balance = msg('{0} → {1}₡', effect.before, effect.after)
    return effect.side === 'corp' ? joinMessages([msg('Corp'), balance], ' ') : balance
  }
  const delta = effect.after - effect.before
  return msg(Math.abs(delta) === 1 ? '{0} tag' : '{0} tags', signedValue(delta))
}

const statuses = { broken: 'Broken', skipped: 'Skipped', fired: 'Fired', resolving: 'Resolving', live: 'Pending' } as const

type Sweep = (row: CascadeRow) => (light: HTMLElement | null) => void

function CascadeRows({ cascade: c, named: showName, runContinues, id, read, folded, sweep }: {
  cascade: Cascade; named?: boolean; runContinues?: boolean
  id?: string; read?: (face: Face) => void; folded?: boolean; sweep?: Sweep
}) {
  const language = useLanguage()
  const { card: localize, t, locale, translate } = language
  const art = useCardArt()
  const card = localize(cards[c.ice.id])
  return <div data-cascade={c.seq} id={id}>
    {c.rows.map((row, i) => {
      const { status, label, labelMessage, effects, prevented } = row
      const stop = prevented?.some(p => p.kind === 'endRun')
      const results = effects?.length && joinMessages(effects.map(outcome))
      const result = results ? displayKeywords(translate(results), undefined, language, english(results))
        : t(prevented?.length && status === 'fired' ? 'Prevented' : statuses[status])
      // Keep each row's sweep anchor at its original instruction index.
      return <div key={i} data-status={status} data-prevented={prevented?.length || undefined}
        hidden={folded && !results && !prevented?.length}>
        <i aria-hidden="true" ref={sweep?.(row)} />
        <SubroutineResult index={c.standalone ? undefined : i} status={statuses[status]}
          sub={{ label, labelMessage }} stop={stop} folded={folded}
          prefix={showName && <b data-preview={art(card.art)}>{cardLabel(card.title)} · </b>} />
        {(!folded || !!results) && <strong>{result}</strong>}
        {prevented?.map((p, j) => {
          const source = cards[p.source]
          const detail = p.kind === 'damage'
            ? locale === 'en' ? english(damage(p.amount, p.type)) + ' prevented'
              : translate(named('Prevented {damage}', { damage: damage(p.amount, p.type) }))
            : runContinues && c.complete ? t('Run continues')
            : folded || effects?.length || status !== 'fired' ? t('Stop prevented') : undefined
          if (read) return <button key={j} className="bare cascadePrevention" aria-haspopup="dialog"
            data-preview={art(source.art)} onClick={() => read({ uid: '', id: p.source })}>
            <span className="reportArt"><img alt="" src={art(source.art)} /></span>
            <span>{detail}<b>{cardLabel(localize(source).title)}</b></span>
          </button>
          return <span className="preventionSource" key={j}>
            <b data-preview={art(source.art)}><img alt="" src={art(source.art)} />{cardLabel(localize(source).title)}</b>
            {detail && <span>{detail}</span>}
          </span>
        })}
      </div>
    })}
  </div>
}

export function IceCascade({ cascade: c, inspect, alsoFired, runContinues, hideHeading, read, sweep }: {
  hideHeading?: boolean; sweep?: Sweep
  cascade: Cascade; inspect?: () => void; alsoFired?: Cascade[]; runContinues?: boolean
  read?: (face: Face) => void
}) {
  const { card: localize, t } = useLanguage()
  const card = localize(cards[c.ice.id])
  const preview = useCardArt()(card.art)
  const id = useId()
  const [expanded, expand] = useState(false)
  // Only shorten a finished encounter in the decision panel. Leave live,
  // standalone and nested instructions and the match log in full.
  const collapsible = read && !hideHeading && c.complete && !c.standalone && !alsoFired?.length &&
    c.rows.length > 0 && c.rows.every(r => r.status !== 'resolving' && r.status !== 'live')
  const summary = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    const el = summary.current!
    if (!el.closest('.task')) return
    // Once the recap reaches its height limit, only the rows may grow.
    // Keep it scrollable until we've measured all the visible content.
    return observeResize(() => {
      el.toggleAttribute('data-fits', el.scrollHeight <= el.clientHeight && el.scrollWidth <= el.clientWidth)
    }, el, ...el.children)
  }, [c.seq, alsoFired?.length, collapsible, hideHeading])
  const fired = c.rows.flatMap((r, i) => r.status === 'fired' ? ['#' + (i + 1)] : [])
  const recap = c.complete && !c.standalone && fired.length ? t('Fired') + ' ' + fired.join(' → ') : ''
  const folded = collapsible && !expanded
  return <section ref={summary} className="cascade" data-folded={folded || undefined}
    aria-label={card.title + ' · ' + t('Subroutines')}>
    {collapsible ? <header className="cascadeReport">
      <button className="bare cascadeIce" data-preview={preview} aria-label={t('Inspect') + ' ' + card.title}
        aria-haspopup="dialog" onClick={inspect ?? (() => read(c.ice))}>
        <span className="reportArt"><img alt="" src={preview} /></span>{cardLabel(card.title)}
      </button>
      <button className="bare cascadeToggle" aria-expanded={expanded} aria-controls={id}
        onClick={() => expand(!expanded)}>
        {recap || t('Resolved')} <Glyph name="chevron" />
      </button>
    </header> : !hideHeading && <header>
      {inspect
        ? <button className="bare" data-preview={preview} onClick={inspect}>{cardLabel(card.title)} <Glyph name="launch" /></button>
        : <span data-preview={preview}>{cardLabel(card.title)}</span>}
      <small>{recap || t(c.complete ? 'Resolved' : 'Resolving')}</small>
    </header>}
    {alsoFired?.map(other => <CascadeRows key={other.seq} cascade={other} named sweep={sweep} />)}
    <CascadeRows cascade={c} id={id} runContinues={runContinues} folded={folded} read={collapsible ? read : undefined} sweep={sweep} />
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
export function useIceCascade(view: View, timeline: string): Sweep {
  // The opponent's move receipt can show the same instructions inside
  // the task. Only the live panel registers lights, one per actual row.
  const lights = useRef(new WeakMap<CascadeRow, HTMLElement>())
  const previous = useRef<{ timeline: string; view: View } | undefined>(undefined)
  useLayoutEffect(() => {
    const before = previous.current
    previous.current = { timeline, view }
    if (before?.timeline !== timeline || document.documentElement.classList.contains('still')) return
    let step = 0
    const pulses: Animation[] = []
    for (const c of view.cascades ?? []) {
      const old = before.view.cascades?.find(x => x.seq === c.seq)
      c.rows.forEach((row, i) => {
        const light = lights.current.get(row)
        if (!light) return
        const { status, effects, prevented } = row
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
  return row => light => {
    if (light) lights.current.set(row, light)
    else lights.current.delete(row)
  }
}
