import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type RefObject } from 'react'
import { rival, type Snapshot } from '../../protocol.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useOpponentHandPreference } from '../opponentHandPreference.tsx'
import { observeLayout } from './observeLayout.ts'
import { FanBack, OpenHand } from './OpenHand.tsx'
import { hqOrder } from './hqOrder.ts'
import { flipHQ, hqFan, type Fan } from './hqFlip.ts'
import { runnerAccess } from './accessHistory.ts'
import type { BoardControls } from './useTableControls.ts'
import './opponentHand.css'

export type OpponentFit = {
  height: number; footprint: number; extra: number; width: number; above: number; slots: number
  grid: boolean; tuckLog: boolean; hqClearance?: number
}

// Clearance for the tilted corners and agenda badges of a faceup fan.
const fanScale = 1.12
const fanPadding = 8

function fitHand(arena: HTMLElement, gap: Element | null, count: number, open: boolean, always: boolean, privateHQ: boolean): OpponentFit | undefined {
  const table = arena.parentElement!
  const playback = table.hasAttribute('data-playback')
  const layout = getComputedStyle(arena)
  const grid = layout.display === 'grid'
  const mat = arena.getBoundingClientRect()
  let width = arena.clientWidth, above = 0
  let space = mat.height - (parseFloat(layout.getPropertyValue('--panel-overlap')) || 0)
  let gaps = 2 // Before and after the fan on a space-evenly mat.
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
      if (style.position === 'absolute') continue
      gaps++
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
  // Expose up to another third of the strip, leaving the backs at their
  // original size and room for hover, shadows and controls below them.
  // Grid content is centered inside its own scrollport. The scrolling
  // layout distributes the unused height evenly between rows.
  function clearance(footprint: number) {
    const free = grid
      ? arena.querySelector<HTMLElement>(table.classList.contains('runner') ? '.serverrow > .sites' : '.rig > :is(.rigGroups, small)')?.offsetTop ?? 0
      : (space - footprint) / gaps
    return Math.max(0, Math.floor(free))
  }
  const extraEdge = (footprint: number, free: number) => Math.max(0, Math.min(Math.floor(footprint / 3), free - 12))
  // Keep the same slots for the whole breach. The space above the servers
  // determines where to show points and the access signal, never card size.
  if (privateHQ) {
    const minSpace = grid ? 62 : 68
    // The run banner and decision panel can change the spare height by
    // a few pixels. Size the fan from the viewport, then cap live Auto.
    const preferred = grid ? above || minSpace : Math.min(78, Math.max(minSpace, Math.floor(innerHeight * .08)))
    const footprint = always ? Math.max(minSpace, preferred) : Math.min(preferred, Math.floor(space))
    if (footprint < 44) return
    const slots = footprint < minSpace ? 0 : 1 + Math.max(0, Math.floor((width - 26 - 1.08 * footprint) / 40))
    const free = clearance(footprint)
    return { height: footprint - 6, footprint, extra: extraEdge(footprint, free), width, above, slots, grid, tuckLog,
      hqClearance: footprint + free }
  }
  // Keep 40px exposed per card, replacing the last card with +N in long hands.
  // Always can fit a 40px-wide face into a short desktop header without
  // covering the server tabs. Auto still waits for a little more room.
  const min = open ? (grid && always ? 56 : 62) : 44
  // Round only after subtracting every row. A fractional pixel of extra
  // space on a scrolling mat can otherwise turn into an extra scroll step.
  const available = open ? (Math.floor(space) - fanPadding) / fanScale : space
  if (!always && available < min) return
  // Capacity is geometry. Hidden Grip fans render their actual count
  // from the view and don't need a second fit when a sleeve leaves.
  const slots = Math.max(1, Math.floor((width - 24) / 40))
  const shown = Math.min(count, slots)
  const size = open ? Math.min(maxHeight, (width - 10) / (.715 * (1.16 + .83 * (shown - 1))))
    : above || 78
  const height = Math.floor(Math.max(min, Math.min(size, available)))
  const footprint = open ? Math.ceil(height * fanScale + fanPadding) : height
  const extra = open ? 0 : extraEdge(footprint, clearance(footprint))
  return { height, footprint, extra, width, above, slots, grid, tuckLog }
}

export function useOpponentHand(table: RefObject<HTMLElement | null>, controls: BoardControls, enabled: boolean, snap: Snapshot, accessView: Snapshot['view']) {
  const mode = useOpponentHandPreference()
  const { v, discard, lockdown, reading, chosen } = controls
  const faces = v[rival(v.side)].hand
  const count = enabled && mode !== 'off' ? faces.length : 0
  const privateHQ = v.side === 'runner' && snap.perspective !== 'omni'
  const open = faces.every(f => !!f.id)
  const hosted = v.side === 'corp' && v.rig.some(f => f.hosted?.length)
  const [fit, setFit] = useState<OpponentFit>()
  // Selection can resize the mat before the next ResizeObserver callback.
  // Fit in the same commit so the rows glide to their final positions.
  // On a stacked Corp mat the run can displace the entire Grip fan.
  // Settle its footprint before the trail takes its one anchor reading.
  const stackedRun = v.side === 'corp' && !!v.run && !fit?.grid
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
      const next = fitHand(arena, gap, count, open && !privateHQ, mode === 'always', privateHQ)
      setFit(prev => next && prev && next.height === prev.height && next.footprint === prev.footprint && next.width === prev.width &&
        next.above === prev.above && next.slots === prev.slots && next.extra === prev.extra && next.hqClearance === prev.hqClearance &&
        next.grid === prev.grid && next.tuckLog === prev.tuckLog ? prev : next)
    }, arena, ...rows, ...arena.querySelectorAll('.sites, .rigGroups, .rig > small'), ...replay, ...(gap ? [gap] : []))
  }, [table, count, open, privateHQ, mode, hosted, !!v.rig.length, !!discard, !!lockdown, !!controls.current,
    reading, chosen, controls.timeline, v.phase === 'access', stackedRun])
  return useMemo(() => {
    if (!count || !fit) return
    const access = privateHQ && fit.slots > 0
    const visible = access ? faces.some(f => f.id) : open && !privateHQ
    const style = {
      '--opponent-height': fit.height + 'px',
      '--opponent-space': fit.footprint + 'px',
      '--opponent-extra': fit.extra + 'px',
      '--hq-clearance': fit.hqClearance && fit.hqClearance + 'px',
      '--opponent-width': fit.width + 'px',
      '--opponent-above': fit.above + 'px',
    } as CSSProperties
    return {
      fit,
      kind: visible ? open ? 'open' : 'mixed' : 'hidden',
      grid: fit.grid,
      tuckLog: fit.tuckLog,
      // Only the space reserved in the far row affects the rest of the board.
      rowInset: fit.grid ? Math.max(0, fit.footprint - fit.above) + 'px' : undefined,
      hand: access ? <RunnerHQ key={controls.timeline + '/' + fit.slots} controls={controls} style={style} slots={fit.slots} matchId={snap.brief.id} accessView={accessView} />
        : visible ? <OpenHand controls={controls} style={style} slots={fit.slots} />
        : <HiddenHand controls={controls} style={style} />,
    }
  }, [controls, count, fit, faces, privateHQ, open, snap.brief.id, accessView])
}

function RunnerHQ({ controls, slots, matchId, style, accessView }: { accessView: Snapshot['view']; controls: BoardControls; slots: number; matchId: string; style: CSSProperties }) {
  const { v } = controls
  const fan = useRef<HTMLDivElement>(null)
  const previous = useRef<Fan>(undefined)
  const indices = new Map<string, number>()
  const faces = hqOrder(v.corp.hand, accessView.events, v.focus?.uid, matchId, slots, v.eventCount, indices)
  // Unrelated revisions mustn't end a turn or the closing shuffle.
  const focus = faces.some(f => f.id) ? v.focus?.uid : undefined
  const sequence = faces.map(f => f.id ? f.id + '/' + f.uid : '').join(',')
  useLayoutEffect(() => {
    const root = fan.current!
    const before = previous.current
    previous.current = hqFan(root, faces, focus)
    if (before) return flipHQ(root, before, previous.current, focus && runnerAccess(accessView)?.zone === 'hand' ? focus : undefined)
  }, [sequence, focus, slots])
  return faces.some(f => f.id) ? <OpenHand controls={controls} style={style} slots={slots} access={faces} indices={indices} fan={fan} />
    : <HiddenHand controls={controls} style={style} fan={fan} capacity={slots} />
}

function HiddenHand({ controls, fan, capacity, style }: {
  controls: BoardControls; fan?: RefObject<HTMLDivElement | null>; capacity?: number; style: CSSProperties
}) {
  const { t, quantity } = useLanguage()
  const side = rival(controls.v.side)
  const faces = controls.v[side].hand
  const slots = Math.min(capacity ?? faces.length, faces.length)
  const shown = slots < faces.length ? slots - 1 : slots
  const title = side === 'corp' ? 'HQ' : 'Grip'
  return <div className="opponentHand" data-side={side} data-hand="hidden" ref={fan} data-private-hq={fan && true}
    style={{ ...style, '--intervals': Math.max(1, slots - 1) } as CSSProperties}>
    <button className="bare opponentFan" aria-label={t(title) + ' · ' + quantity(faces.length, 'card')}
      aria-haspopup="dialog" onClick={() => controls.inspect({ title, faces, side })}>
      {Array.from({ length: shown }, (_, i) => <FanBack key={i} index={i} count={slots} side={side} back={controls.cardBacks?.[side]} />)}
      {shown < faces.length && <span className="fanExtra"><span>+{faces.length - shown}</span></span>}
    </button>
  </div>
}
