import { useLayoutEffect, useState, type CSSProperties, type RefObject } from 'react'
import { rival } from '../../protocol.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { useOpponentHandPreference } from '../opponentHandPreference.tsx'
import { observeLayout } from './observeLayout.ts'
import { OpenHand } from './OpenHand.tsx'
import type { BoardControls } from './useTableControls.ts'
import './opponentHand.css'

type Fit = { height: number; footprint: number; width: number; above: number; slots: number; grid: boolean; tuckLog: boolean }

// Clearance for the tilted corners and agenda badges of a faceup fan.
const fanScale = 1.12
const fanPadding = 8

function fitHand(arena: HTMLElement, gap: Element | null, count: number, open: boolean, always: boolean): Fit | undefined {
  const table = arena.parentElement!
  const playback = table.hasAttribute('data-playback')
  const layout = getComputedStyle(arena)
  const grid = layout.display === 'grid'
  const mat = arena.getBoundingClientRect()
  let width = arena.clientWidth, above = 0
  let space = mat.height
  let maxHeight = 244
  let tuckLog = false
  if (grid) {
    // Only borrow the empty strip between the actual navigation controls.
    // A choice reader or lockdown plate can occupy the top of the mat.
    const nav = gap?.parentElement
    if (nav && gap && mat.top - nav.getBoundingClientRect().bottom < 32) {
      const free = gap.getBoundingClientRect()
      const center = mat.left + mat.width / 2
      const centered = 2 * Math.min(center - free.left, free.right - center)
      if (centered >= Math.min(width, 224)) {
        width = Math.min(width, Math.floor(centered))
        above = Math.floor(mat.top - nav.getBoundingClientRect().top - parseFloat(getComputedStyle(nav).paddingTop))
      }
    }
    if (!playback && !always) {
      // In live Auto, the server and rig rows keep their entire height,
      // including when the header is occupied or a hand becomes public.
      space = above
    } else {
      // Use the full track, independent of the inset already applied to it.
      const firstRow = parseFloat(layout.gridTemplateRows)
      let reserve: number
      if (table.classList.contains('runner')) {
        // With ice, allow for a root, one layer and both tab clearances.
        reserve = arena.querySelector<HTMLElement>('.sites:not(:has(.icebank > div))')?.offsetHeight ?? 236
      } else {
        const style = getComputedStyle(arena.querySelector('.rig')!)
        const rows = parseFloat(style.getPropertyValue('--rig-rows'))
        const clearance = parseFloat(style.getPropertyValue('--rig-clearance'))
        reserve = Math.ceil(clearance + rows * parseFloat(style.getPropertyValue('--rig-min')))
        if (open) {
          // Share the track using the same allowances as the rig's container query.
          maxHeight = Math.min(177, (firstRow + above - clearance - fanPadding) / (rows + fanScale))
        }
      }
      space = above + Math.max(0, Math.min(space * .16, firstRow - reserve))
    }
  } else {
    // Measure the other rows, excluding both the fan we're fitting and
    // space-evenly gaps. This budget stays the same after inserting the hand.
    for (const row of arena.children) {
      if (!(row instanceof HTMLElement) || row.classList.contains('opponentHand') || !row.offsetHeight) continue
      const style = getComputedStyle(row)
      space -= row.getBoundingClientRect().height + parseFloat(style.marginTop) + parseFloat(style.marginBottom)
    }
    // On a scrolling mat the rig sizes its own cards independently of
    // the fan, so its card height is a safe limit for a revealed Grip.
    if (open && table.classList.contains('corp')) {
      maxHeight = arena.querySelector<HTMLElement>('.rig .face')?.offsetHeight ?? maxHeight
    }
    // A stacked replay can lend its recent events strip to the open fan.
    // Keep the full log button, the transport and any current prompt.
    if (open && playback && getComputedStyle(table).getPropertyValue('--panel-layout').trim() === 'stacked') {
      const scrub = table.querySelector<HTMLElement>('.desk:not(:has(.task:not([hidden]))) > .scrub')
      if (scrub) {
        tuckLog = true
        space += scrub.parentElement!.clientHeight - scrub.offsetHeight
      }
    }
  }
  // Access can reveal the only card in HQ. Keep the back's footprint
  // through the reveal and return. An untilted card needs just 6px for
  // its agenda badge, leaving a 40px-wide target in a 62px header.
  const loneHQ = count === 1 && table.classList.contains('runner') && table.dataset.viewing !== 'omni'
  if (loneHQ && (grid || !playback)) {
    const minSpace = grid ? 62 : 68
    const footprint = Math.max(always ? minSpace : 0, Math.floor(Math.min(above || 78, space)))
    if (footprint < (open ? minSpace : 44)) return
    return { height: open ? footprint - 6 : footprint, footprint, width, above, slots: 1, grid, tuckLog }
  }
  // Keep 40px exposed per card, replacing the last card with +N in long hands.
  // Always can fit a 40px-wide face into a short desktop header without
  // covering the server tabs. Auto still waits for a little more room.
  const min = open ? (grid && always ? 56 : 62) : 44
  // Round only after subtracting every row. A fractional pixel of extra
  // space on a scrolling mat can otherwise turn into an extra scroll step.
  const available = open ? (Math.floor(space) - fanPadding) / fanScale : space
  if (!always && available < min) return
  const slots = open ? Math.max(1, Math.floor((width - 24) / 40)) : count
  const shown = Math.min(count, slots)
  const size = open ? Math.min(maxHeight, (width - 10) / (.715 * (1.16 + .83 * (shown - 1))))
    : above || 78
  const height = Math.floor(Math.max(min, Math.min(size, available)))
  const footprint = open ? Math.ceil(height * fanScale + fanPadding) : height
  return { height, footprint, width, above, slots, grid, tuckLog }
}

export function useOpponentHand(table: RefObject<HTMLElement | null>, controls: BoardControls, enabled: boolean) {
  const mode = useOpponentHandPreference()
  const { v, discard, lockdown, reading } = controls
  const faces = v[rival(v.side)].hand
  const count = enabled && mode !== 'off' ? faces.length : 0
  // A single HQ access can reveal one face in an otherwise private hand.
  // Only lay out faces when the whole projected hand is known to this viewer.
  const open = faces.every(f => !!f.id)
  const hosted = v.side === 'corp' && v.rig.some(f => f.hosted?.length)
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
      setFit(prev => next && prev && next.height === prev.height && next.footprint === prev.footprint && next.width === prev.width &&
        next.above === prev.above && next.slots === prev.slots &&
        next.grid === prev.grid && next.tuckLog === prev.tuckLog ? prev : next)
    }, arena, ...rows, ...arena.querySelectorAll('.sites'), ...replay, ...(gap ? [gap] : []))
  }, [table, count, open, mode, hosted, !!v.rig.length, !!discard, !!lockdown, !!reading, controls.timeline, v.phase === 'access'])
  if (!count || !fit) return
  return {
    kind: open ? 'open' : 'hidden',
    grid: fit.grid,
    tuckLog: fit.tuckLog,
    style: {
      '--opponent-height': fit.height + 'px',
      '--opponent-space': fit.footprint + 'px',
      '--opponent-width': fit.width + 'px',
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
