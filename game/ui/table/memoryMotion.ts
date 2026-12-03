import { duration } from '../animationSpeed.ts'
import type { MemoryMotion } from './boardChanges.ts'
import { boardFlash } from './motionElements.ts'

// Keep the slots at least five pixels wide, even on a densely packed rig.
export const maxMemoryBanks = 8

export function showMemory(badge: Element, { from, to, oldLimit, limit, filled }: MemoryMotion,
  track: (el: Element, animation: Animation) => void) {
  if (badge.checkVisibility?.() === false) return
  const cells = badge.querySelector('.memoryCells')
  const expanded = cells && cells.checkVisibility?.() !== false
  const value = badge.querySelector('.memoryValue')!
  track(value, boardFlash(value, { color: '#91e2ff', style: 'readout', ms: 485, peak: .24 }))

  if (expanded) {
    // Start the new cells at the old spacing without moving the housing.
    if (oldLimit !== limit && oldLimit > 0 && oldLimit <= maxMemoryBanks) {
      track(cells, cells.animate([
        { scale: limit / oldLimit + ' 1', transformOrigin: 'left' },
        { scale: '1 1', transformOrigin: 'left' },
      ], { duration: duration(245), easing: 'ease-out' }))
    }
    for (const [i, unit] of cells.querySelectorAll('i').entries()) {
      const wasUsed = i < from, used = i < to
      const added = i >= oldLimit
      if (wasUsed === used && !added) continue
      const order = used ? i - from : from - i - 1
      const delay = added ? 0 : Math.min(156, order * 72)
      const timing = { delay: duration(delay), duration: duration(310), easing: 'ease-out', fill: 'backwards' } as const
      if (added && !used) {
        // Light just the edge of an empty slot so it still reads as free.
        const slot = unit.parentElement!
        track(slot, slot.animate([
          { opacity: 0 }, { opacity: 1, boxShadow: 'inset 0 -2px #73f5d7', offset: .45 }, {},
        ], timing))
        continue
      }
      track(unit, unit.animate([
        { scale: wasUsed ? '1 1' : '1 0' },
        { scale: '1 1', backgroundColor: used ? '#dcfaff' : '#73f5d7', offset: used ? .48 : .19 },
        { scale: used ? '1 1' : '1 0' },
      ], timing))
    }
  }
  const cue = filled && badge.querySelector('.memoryFull')
  if (cue) track(cue, cue.animate([
    { opacity: 0, scale: '1 .4' }, { opacity: 1, scale: 1, offset: .15 },
    { opacity: 1, offset: .74 }, { opacity: 0 },
  ], { delay: duration(expanded ? 310 : 70), duration: duration(564) }))
}
