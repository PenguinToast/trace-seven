import { useLayoutEffect, useRef, type CSSProperties } from 'react'
import { cards } from '../../catalog.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Face, View } from '../../types.ts'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { fullArt } from '../cards/cardArt.ts'
import { duration } from '../animationSpeed.ts'
import { clearOnInteraction, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { spec } from './presentation.ts'
import './accessCard.css'

function currentAccess(v: View) {
  if (v.phase !== 'access' || !v.focus?.id) return
  const seen = v.events?.flatMap(e => e.kind === 'run' && e.access ? [{ at: e.at, ...e.access }] : [])
  const card = seen?.at(-1)
  if (card?.id !== v.focus.id) return
  const before = seen?.at(-2)
  return {
    ...card,
    server: v.servers.find(s => s.id === card.from)?.label,
    repeat: card.index > 1 && before?.id === card.id && before.from === card.from,
  }
}

type Access = ReturnType<typeof currentAccess>

function scan(card: Element, uid: string, from?: string) {
  const table = card.closest('.table')!
  const server = from ? table.querySelector('[data-site="' + CSS.escape(from) + '"]') : undefined
  const source = server?.querySelector('.roots [data-uid="' + CSS.escape(uid) + '"]')
  const origin = visibleBox(source ?? server?.querySelector('.node svg')) ?? visibleBox(server?.querySelector('.sitename'))
  const target = visibleBox(card)
  if (!target) return

  const moves: Animation[] = []
  let beam: SVGSVGElement | undefined
  if (origin) {
    beam = document.createElementNS(svgNS, 'svg')
    beam.classList.add('accessBeam')
    beam.setAttribute('aria-hidden', 'true')
    table.append(beam)
    const gutter = Math.max(4, target.left - 24)
    const x = midX(origin), y = midY(origin)
    // Leave the server row before turning toward the panel so the beam
    // doesn't appear to originate from a neighboring central.
    const row = server!.closest('.serverrow')?.getBoundingClientRect() ?? origin
    const lane = midY(target) < midY(row) ? Math.max(4, row.top - 2) : Math.min(innerHeight - 4, row.bottom + 2)
    trace(beam, moves, `M${x} ${y} V${lane} H${gutter} V${midY(target)} H${target.left}`, 0, 218)
    const ring = document.createElementNS(svgNS, 'circle')
    ring.setAttribute('cx', String(x))
    ring.setAttribute('cy', String(y))
    beam.append(ring)
    moves.push(ring.animate([{ r: '13px', opacity: .82 }, { r: '40px', opacity: 0 }], duration(270)))
  }
  const timing: KeyframeAnimationOptions = {
    duration: duration(216), delay: duration(origin ? 98 : 0),
    fill: 'backwards', easing: 'cubic-bezier(.22,.45,.24,1)',
  }
  moves.push(card.querySelector('.scanImage')!.animate([
    { clipPath: 'inset(0 100% 0 0)' }, { clipPath: 'inset(0)' },
  ], timing))
  moves.push(card.querySelector('.scanLight')!.animate([
    { opacity: 0, translate: '0' }, { opacity: 1, offset: .14 },
    { opacity: .72, offset: .72 }, { opacity: 0, translate: target.width + 'px' },
  ], timing))
  for (const move of moves) move.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    beam?.remove()
    for (const move of moves) move.cancel()
  })
}

// Track the actual access independently of panel remounts or selected
// cards. Inspecting, rejoining or rewinding must not replay a scan.
export function useAccessScan({ view, brief }: Snapshot, review: boolean, shown: boolean) {
  const access = currentAccess(view)
  const timeline = [brief.id, brief.branch, view.side, review].join('/')
  const last = useRef({ timeline, at: access?.at })
  useLayoutEffect(() => {
    if (last.current.timeline !== timeline) {
      last.current = { timeline, at: access?.at }
      return
    }
    if (!access || !shown || review || last.current.at === access.at) return
    last.current.at = access.at
    const card = document.querySelector<HTMLElement>('.task .accessCard')
    const still = () => document.documentElement.classList.contains('still')
    if (!card || still()) return
    // The lesson and short sidebars scroll the new decision into view.
    // Let that scroll finish before measuring the beam. Hide only the art.
    card.dataset.preparing = ''
    let clear: (() => void) | undefined
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        delete card.dataset.preparing
        if (!still()) clear = scan(card, view.focus!.uid, access.from)
      })
    })
    return () => {
      cancelAnimationFrame(frame)
      delete card.dataset.preparing
      clear?.()
    }
  }, [access?.at, timeline, shown, review])
  return access
}

export function accessLabel(access: Access) {
  if (!access) return 'Access'
  const count = access.total === 1 ? '' : ' ' + access.index + (access.total ? ' of ' + access.total : '')
  return (access.server ? access.server + ' · ' : '') + 'Access' + count
}

export function AccessCard({ face, access, inspect }: { face: Face; access: Access; inspect: () => void }) {
  const card = cards[face.id!]
  const { art, title, text } = spec(face)!
  const info = card.points != null ? card.points + ' printed AP' : card.subtypes.join(' · ')
  return (
    <div className="accessFace" data-type={card.type}>
      <button className="accessCard" data-preview={art} aria-haspopup="dialog"
        aria-label={'View full card · ' + title} onClick={inspect}
        style={{ '--illustration': 'url(' + fullArt(art) + ')' } as CSSProperties}>
        <span className="scanImage" aria-hidden="true" />
        <span className="scanLight" aria-hidden="true" />
        {access?.repeat && <span className="sameTitle">Same title</span>}
        <span className="accessKind">{card.type}{info && ' · ' + info}</span>
        <span className="accessTitle">{title} <i aria-hidden="true">↗</i></span>
      </button>
      {text && <div className="accessRules printedRules" tabIndex={0} role="region" aria-label={title + ' card text'}>
        <PrintedRules id={card.id} face={face.face} rules={text} />
      </div>}
    </div>
  )
}
