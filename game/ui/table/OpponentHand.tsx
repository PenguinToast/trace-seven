import { useLayoutEffect, useState, type CSSProperties, type RefObject } from 'react'
import { rival } from '../../protocol.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { useOpponentHandPreference } from '../opponentHandPreference.tsx'
import { observeLayout } from './observeLayout.ts'
import { OpenHand } from './OpenHand.tsx'
import type { BoardControls } from './useTableControls.ts'
import './opponentHand.css'

type Fit = { height: number; width: number; left: number; above: number; slots: number; grid: boolean; tuckLog: boolean }

function fitHand(arena: HTMLElement, gap: Element | null, count: number, open: boolean, always: boolean): Fit | undefined {
  const layout = getComputedStyle(arena)
  const grid = layout.display === 'grid'
  let width = arena.clientWidth, left = 0, above = 0
  let space = arena.clientHeight
  let tuckLog = false
  if (grid) {
    // Only borrow the empty strip between the actual navigation controls.
    // A choice reader or lockdown plate can occupy the top of the mat.
    const nav = gap?.parentElement
    const mat = arena.getBoundingClientRect()
    if (nav && gap && mat.top - nav.getBoundingClientRect().bottom < 32) {
      const free = gap.getBoundingClientRect()
      const start = Math.max(mat.left, free.left)
      const end = Math.min(mat.right, free.right)
      if (end - start >= Math.min(width, 250)) {
        const center = mat.left + mat.width / 2
        const centered = 2 * Math.min(center - start, end - center)
        width = Math.floor(!open && centered >= 280 ? centered : end - start)
        left = Math.round(Math.max(start - mat.left, Math.min((mat.width - width) / 2, end - mat.left - width)))
        above = Math.floor(mat.top - nav.getBoundingClientRect().top - parseFloat(getComputedStyle(nav).paddingTop))
      }
    }
    // Use the full track, independent of the inset already applied to it.
    // Without ice the sites have a natural height including the run tabs.
    // With ice they scale to their container, so budget for a root, one
    // layer and both tab clearances without measuring the fan's own effect.
    const firstRow = parseFloat(layout.gridTemplateRows)
    const reserve = arena.parentElement!.classList.contains('runner')
      ? arena.querySelector<HTMLElement>('.sites:not(:has(.icebank > div))')?.offsetHeight ?? 236
      : arena.querySelector('.rig[data-dense]') ? 222 : 120
    space = above + Math.max(0, Math.min(space * .16, firstRow - reserve))
  } else {
    // Measure the other rows, excluding both the fan we're fitting and
    // space-evenly gaps. This budget stays the same after inserting the hand.
    for (const row of arena.children) {
      if (!(row instanceof HTMLElement) || row.classList.contains('opponentHand') || !row.offsetHeight) continue
      const style = getComputedStyle(row)
      space -= row.offsetHeight + parseFloat(style.marginTop) + parseFloat(style.marginBottom)
    }
    // A stacked replay can lend its recent events strip to the open fan.
    // Keep the full log button, the transport and any current prompt.
    const table = arena.parentElement!
    if (open && table.hasAttribute('data-playback') && getComputedStyle(table).getPropertyValue('--panel-layout').trim() === 'stacked') {
      const scrub = table.querySelector<HTMLElement>('.desk:not(:has(.task:not([hidden]))) > .scrub')
      if (scrub) {
        tuckLog = true
        space += scrub.parentElement!.clientHeight - scrub.offsetHeight
      }
    }
  }
  // Leave room for the tilted corners and agenda badges. Keep 40px
  // exposed per card, replacing the last card with +N in long hands.
  // Always can fit a 40px-wide face into a short desktop header without
  // covering the server tabs. Auto still waits for a little more room.
  const min = open ? (grid && always ? 56 : 62) : 44
  const available = open ? (space - 8) / 1.12 : space
  if (!always && available < min) return
  const slots = open ? Math.max(1, Math.floor((width - 24) / 40)) : count
  const shown = Math.min(count, slots)
  const size = open ? Math.min(244, (width - 10) / (.715 * (1.16 + .83 * (shown - 1))))
    : above || 78
  const height = Math.floor(Math.max(min, Math.min(size, available)))
  return { height, width, left, above, slots, grid, tuckLog }
}

export function useOpponentHand(table: RefObject<HTMLElement | null>, controls: BoardControls, enabled: boolean) {
  const mode = useOpponentHandPreference()
  const { v, discard, lockdown, reading } = controls
  const faces = v[rival(v.side)].hand
  const count = enabled && mode !== 'off' ? faces.length : 0
  // A single HQ access can reveal one face in an otherwise private hand.
  // Only lay out faces when the whole projected hand is known to this viewer.
  const open = faces.every(f => !!f.id)
  const [fit, setFit] = useState<Fit>()
  useLayoutEffect(() => {
    const arena = table.current?.querySelector<HTMLElement>('.arena')
    if (!count || !arena) {
      setFit(undefined)
      return
    }
    const gap = table.current?.closest('.tablePage')?.querySelector('nav > .grow') ?? null
    // Refit on entering access before the pulse measures its destination.
    // Prompts replace the recent log in the same fixed-height desk. Watch
    // the strip itself so the fan can return even if the mat hasn't resized.
    const replay = arena.parentElement!.querySelectorAll('.desk > .scrub, .desk > .tape')
    const rows = [...arena.children].filter(row => !row.classList.contains('opponentHand'))
    return observeLayout(() => {
      const next = fitHand(arena, gap, count, open, mode === 'always')
      setFit(prev => next && prev && next.height === prev.height && next.width === prev.width &&
        next.left === prev.left && next.above === prev.above && next.slots === prev.slots &&
        next.grid === prev.grid && next.tuckLog === prev.tuckLog ? prev : next)
    }, arena, ...rows, ...arena.querySelectorAll('.sites'), ...replay, ...(gap ? [gap] : []))
  }, [table, count, open, mode, !!discard, !!lockdown, !!reading, v.side, v.phase === 'access'])
  if (!count || !fit) return
  return {
    kind: open ? 'open' : 'hidden',
    grid: fit.grid,
    tuckLog: fit.tuckLog,
    style: {
      '--opponent-height': fit.height + 'px',
      '--opponent-space': (open ? Math.ceil(fit.height * 1.12 + 8) : fit.height) + 'px',
      '--opponent-width': fit.width + 'px',
      '--opponent-left': fit.left + 'px',
      '--opponent-above': fit.above + 'px',
    },
    hand: open ? <OpenHand controls={controls} slots={fit.slots} />
      : <HiddenHand controls={controls} />,
  }
}

function HiddenHand({ controls }: { controls: BoardControls }) {
  const { t, quantity } = useLanguage()
  const side = rival(controls.v.side)
  const faces = controls.v[side].hand
  const slots = faces.length
  const title = side === 'corp' ? 'HQ' : 'Grip'
  return <div className="opponentHand" data-side={side} data-hand="hidden">
    <button className="bare opponentFan" aria-label={t(title) + ' · ' + quantity(faces.length, 'card')}
      aria-haspopup="dialog" onClick={() => controls.inspect({ title, faces, side })}
      style={{ '--intervals': Math.max(1, slots - 1) } as CSSProperties}>
      {Array.from({ length: slots }, (_, i) => {
        const offset = i - (slots - 1) / 2
        const angle = offset * Math.min(4, 16 / Math.max(1, slots - 1))
        return <span key={i} style={{ transform: `translateY(${-(angle ** 2) / 8}%) rotate(${-angle}deg)` }}>
          <Sleeve side={side} back={controls.cardBacks?.[side]} />
        </span>
      })}
    </button>
  </div>
}
