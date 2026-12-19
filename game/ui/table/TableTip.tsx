import { display } from '../i18n/slots.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { useLanguage } from '../i18n/language.tsx'
import { paneBounds } from '../paneBounds.ts'
import { gameTips, type GameTipId } from '../../gameTips.ts'
import { tipTargets, visibleSpot } from './tipTargets.ts'
import { showKeys } from './useTableShortcuts.ts'
import type { useGameTip } from './useGameTip.ts'
import type { TableControls } from './useTableControls.ts'
import './tableTip.css'

type Area = ReturnType<typeof paneBounds>

// Find free space around the gesture, keeping the card and its destination
// visible together. Prefer a nearby full-size popup over a scrolling one.
function place(panel: HTMLElement, spots: DOMRect[]) {
  const anchor = spots[0] ?? new DOMRect(innerWidth / 2, innerHeight / 2)
  const pane = paneBounds(anchor)
  const gap = 14
  let spaces: Area[] = [pane]
  for (const rect of spots) {
    spaces = spaces.flatMap(s => [
      { ...s, bottom: Math.min(s.bottom, rect.top - gap) },
      { ...s, top: Math.max(s.top, rect.bottom + gap) },
      { ...s, right: Math.min(s.right, rect.left - gap) },
      { ...s, left: Math.max(s.left, rect.right + gap) },
    ]).filter(s => s.right - s.left >= 200 && s.bottom - s.top >= 88)
  }
  if (!spaces.length) return false
  const x = anchor.x + anchor.width / 2, y = anchor.y + anchor.height / 2
  panel.style.maxHeight = 'none'
  const sizes = new Map<number, number>()
  const choices = spaces.map(s => {
    const w = Math.min(364, s.right - s.left)
    if (!sizes.has(w)) {
      panel.style.width = w + 'px'
      sizes.set(w, panel.offsetHeight)
    }
    const natural = sizes.get(w)!
    const h = Math.min(natural, s.bottom - s.top)
    const left = Math.max(s.left, Math.min(x - w / 2, s.right - w))
    const top = Math.max(s.top, Math.min(y - h / 2, s.bottom - h))
    const distance = Math.hypot(left + w / 2 - x, top + h / 2 - y)
    return { top, left, w, max: s.bottom - s.top, score: (natural - h) * 100 + distance - w }
  })
  const best = choices.sort((a, b) => a.score - b.score)[0]
  Object.assign(panel.style, { top: best.top + 'px', left: best.left + 'px',
    width: best.w + 'px', maxHeight: best.max + 'px' })
  return true
}

export function TableTip({ tip, controls, open }: {
  tip: NonNullable<ReturnType<typeof useGameTip>>
  controls: TableControls
  open?: (id: GameTipId) => void
}) {
  const { t } = useLanguage()
  const modal = useRef<HTMLDialogElement>(null)
  const panel = useRef<HTMLElement>(null)
  const focus = useRef<Element | null>(null)
  const outside = useRef(false)
  const [{ spots, pickerHelp }, highlight] = useState<{ spots: DOMRect[]; pickerHelp: boolean }>({ spots: [], pickerHelp: false })
  useLayoutEffect(() => {
    if (tip.id === 'keyboard-hints') return showKeys(controls.motion.table.current!, tip.keys, undefined, true)
  }, [tip.id, tip.keys, controls.motion.table])
  useLayoutEffect(() => {
    const dialog = modal.current!
    focus.current = document.activeElement
    dialog.showModal()
    return () => dialog.close()
  }, [])
  useLayoutEffect(() => {
    let raised: HTMLElement | null
    function layout() {
      const card = panel.current!
      const nodes = tipTargets(tip.id, controls, focus.current)
      // A rotation can hide one of the two programs. The meter has
      // its own help on demand and is never a substitute spotlight.
      if (tip.id === 'program-install' && !nodes.length) return tip.dismiss()
      const first = nodes[0]
      if (first && !visibleSpot(first))
        first.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })
      raised?.removeAttribute('data-tip-card')
      raised = first?.closest('.hand .cardWrap')
      raised?.setAttribute('data-tip-card', '')
      // On very short tables even the centered card can be taller than
      // the mat. Keep its visible part, dropping a clipped destination.
      const boxes = nodes.map((node, i) => visibleSpot(node, i === 0 ? 0 : .6)).filter(s => !!s)
      while (!place(card, boxes) ||
        (tip.id === 'run-drag' && boxes.length > 1 && card.scrollHeight > card.clientHeight)) {
        boxes.pop()
      }
      highlight({ spots: boxes, pickerHelp: tip.id === 'program-install' && !!first?.matches('.pickInfo') })
    }
    layout()
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    window.addEventListener('resize', layout, options)
    window.visualViewport?.addEventListener('resize', layout, options)
    window.addEventListener('scroll', e => {
      if (!(e.target instanceof Element) || !modal.current?.contains(e.target)) layout()
    }, options)
    return () => { events.abort(); raised?.removeAttribute('data-tip-card') }
  }, [controls, tip.id, pickerHelp])
  const instruction = pickerHelp ? gameTips['program-install'].pickerInstruction : tip.instruction
  const outlines = spots.map((s, i) => <rect key={i} x={s.left - 3} y={s.top - 3}
    width={s.width + 6} height={s.height + 6} rx="6" />)
  return createPortal(<dialog className="tipLayer" ref={modal}
    aria-labelledby="tipHeading" aria-describedby="tipKind tipMessage"
    onCancel={e => { e.preventDefault(); e.stopPropagation(); tip.dismiss() }}
    onPointerDown={e => { outside.current = e.target === e.currentTarget }}
    onClick={e => {
      e.stopPropagation()
      if (outside.current && e.target === e.currentTarget) tip.dismiss()
    }}>
    <svg className="tipShade" width="100%" height="100%" aria-hidden>
      <mask id="tipWindows">
        <rect width="100%" height="100%" fill="white" />
        <g fill="black">{outlines}</g>
      </mask>
      <rect width="100%" height="100%" fill="#020c18c7" mask="url(#tipWindows)" />
      <g className="tipSpotlight" fill="none" strokeWidth="2">{outlines}</g>
    </svg>
    <section className="tableTip" data-tip={tip.id} ref={panel}>
      <small id="tipKind">{t('Optional shortcut')}</small>
      <h3 id="tipHeading">{t(tip.title)}</h3>
      <p id="tipMessage">{t(tip.message, { key: display(tip.key ?? '') })} {instruction && t(instruction)}</p>
      <footer>
        <button data-dismiss-tip onClick={tip.dismiss}>{t('Got it')}</button>
        {open && <button className="bare" onClick={() => { tip.dismiss(); open(tip.id) }}>{t('Field guide')} · {t('Tips')}</button>}
      </footer>
    </section>
  </dialog>, document.body)
}
