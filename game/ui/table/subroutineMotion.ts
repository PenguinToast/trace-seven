import { duration } from '../animationSpeed.ts'
import { motionCard, motionSpeech, motionText } from './motionText.ts'
import { boardFlash, midX, visibleBox } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import type { SubroutineChange } from './subroutineChanges.ts'

function part(parent: Element, cls: string, content?: string) {
  const el = document.createElement('span')
  el.className = cls
  if (content) el.textContent = content
  el.setAttribute('aria-hidden', 'true')
  parent.append(el)
  return el
}

// Sweep toward the number for a loss and outward for a new instruction.
// The real row and its info button keep their final hit targets throughout.
function sweep(row: Element, moves: Animation[], delay: number, lost = false) {
  const clip = part(row, 'spliceClip')
  const band = part(clip, 'spliceBeam')
  const move = band.animate([
    { translate: '-50% 0', opacity: 0 }, { opacity: 1, offset: .12 },
    { opacity: 1, offset: .86 }, { translate: '50% 0', opacity: 0 },
  ], { duration: duration(lost ? 225 : 285), delay: duration(delay), direction: lost ? 'reverse' : 'normal', easing: 'ease-in-out' })
  move.onfinish = move.oncancel = () => clip.remove()
  moves.push(move)
}

// Reconstruct only changed public instructions. A tutor or trigger prompt
// may have replaced the entire earlier list before this decision appeared.
function receipt(change: SubroutineChange, table: Element, panel: Element | null, ice: Element | null, moves: Animation[]) {
  const { removed, repeatedMessage, source, captionMessage } = change
  const task = visibleBox(panel)
  const card = visibleBox(ice)
  // Short landscape layouts put the controls at the very top. Keep the
  // receipt over the playmat instead of covering a button or a live row.
  const overlaps = task && card && card.right > task.left && card.left < task.right
  const above = task && task.top >= (overlaps ? card.bottom + 48 : 40)
  const arena = table.querySelector('.arena')?.getBoundingClientRect()
  const box = above ? task : task ? arena : card
  if (!box) return
  const width = Math.min(innerWidth - 16, above ? Math.min(box.width, 320) : 218)
  const tape = table.querySelector('.desk .tape')?.getBoundingClientRect()
  const room = box.top - Math.max(overlaps ? card.bottom + 14 : 0, tape?.bottom ?? 0)
  const roll = above && removed.length && removed.length <= 4 && room > removed.length * 27 + 12
  const layer = part(table, 'spliceNote')
  layer.style.width = width + 'px'
  layer.style.left = Math.max(8, Math.min(innerWidth - 8 - width, midX(box) - width / 2)) + 'px'
  layer.style.bottom = innerHeight - Math.max(box.top + (box === arena ? 35 : -3), 37) + 'px'
  if (roll) {
    const stack = part(layer, 'spliceRows')
    removed.forEach(({ labelMessage, index }, i) => {
      const row = part(stack, 'spliceOld')
      part(row, 'spliceNumber', String(index + 1))
      part(row, 'spliceLine', motionSpeech(labelMessage))
      const delay = 25 + i * 27
      sweep(row, moves, delay, true)
      moves.push(row.animate([{ clipPath: 'inset(0)' }, { clipPath: 'inset(0 100% 0 0)' }],
        { duration: duration(225), delay: duration(delay), fill: 'both', easing: 'ease-in-out' }))
    })
    moves.push(stack.animate([{ scale: '1 1' }, { scale: '1 0', opacity: 0 }],
      { delay: duration(245), duration: duration(135), fill: 'forwards', easing: 'ease-in' }))
  }
  const tag = part(layer, 'spliceTag')
  if (removed.length && repeatedMessage) {
    part(tag, 'spliceCount', '−' + removed.length)
    part(tag, 'spliceLine', motionSpeech(repeatedMessage))
  } else part(tag, 'spliceLine', motionText(captionMessage))
  part(tag, 'spliceName', motionCard(source ?? change.ice))
  moves.push(tag.animate([
    { opacity: 0, translate: '0 -7px' }, { opacity: 1, translate: '0', offset: .18 },
    { opacity: 1, offset: .72 }, { opacity: 0, translate: '0 3px' },
  ], { duration: duration(590), delay: duration(roll ? 270 : 0), fill: 'both' }))
  return layer
}

export function showSplice(uid: string, change: SubroutineChange, current: boolean) {
  const table = document.querySelector('.table')
  if (!table || table.hasAttribute('data-seek') || document.documentElement.classList.contains('still')) return
  const id = CSS.escape(uid)
  const panel = table.querySelector('.task[data-ice="' + id + '"]')
  // Losing the last instruction can advance straight into movement.
  const anchor = panel ?? (current ? table.querySelector('.desk .task') : null)
  const ice = table.querySelector('.arena .icebank .face[data-uid="' + id + '"]')
  const moves: Animation[] = []
  const rows = panel?.querySelectorAll('.subRow[data-sub]')
  const incoming = new Set(change.incoming)
  const shifted = new Set(change.shifted)
  let lit = 0
  const targets = Array.from(rows ?? []).filter(row => {
    const i = Number(row.getAttribute('data-sub'))
    return (incoming.has(i) || shifted.has(i)) && !row.matches('.wasFired, .wasBroken') && !!visibleBox(row)
  })
  const note = change.removed.length || !targets.length || (change.repeated && incoming.size > 1)
    ? receipt(change, table, anchor, ice, moves) : undefined
  for (const row of targets) {
    const i = Number(row.getAttribute('data-sub'))
    const added = incoming.has(i)
    const delay = (change.removed.length ? 175 : 0) + Math.min(lit++, 4) * 32
    if (added) {
      sweep(row, moves, delay)
      const label = row.querySelector('.subText')!
      moves.push(label.animate([{ opacity: .48, translate: '-5px 0' }, { opacity: 1, translate: '0' }],
        { duration: duration(175), delay: duration(delay), easing: 'ease-out', fill: 'backwards' }))
    }
    moves.push(boardFlash(row.querySelector('.subNumber')!, {
      color: '#7dffe4', ms: 335, peak: .25, delay, style: 'rim',
    }))
  }
  if (!moves.length) return
  return clearFlight(note ? [note] : [], moves, anchor ?? ice ?? table)
}
