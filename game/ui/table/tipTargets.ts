import type { TableTipId } from '../../gameTips.ts'
import type { TableControls } from './useTableControls.ts'

// Highlight only the part inside the hand, mat or picker scrollport.
export function visibleSpot(node: HTMLElement, minFraction = .6) {
  const box = node.getBoundingClientRect()
  let { top, bottom, left, right } = box
  for (let el = node.parentElement; el; el = el.parentElement) {
    const css = getComputedStyle(el)
    if (css.overflowX === 'visible' && css.overflowY === 'visible') continue
    const clip = el.getBoundingClientRect()
    if (css.overflowX !== 'visible') { left = Math.max(left, clip.left); right = Math.min(right, clip.right) }
    if (css.overflowY !== 'visible') { top = Math.max(top, clip.top); bottom = Math.min(bottom, clip.bottom) }
    if (el.matches('dialog')) break
  }
  if (right <= left || bottom <= top || (right - left) * (bottom - top) < box.width * box.height * minFraction) return
  return new DOMRect(left, top, right - left, bottom - top)
}

export function tipTargets(id: TableTipId, { board, picker, tips, motion }: TableControls,
  focused: Element | null = document.activeElement): HTMLElement[] {
  const table = motion.table.current
  if (!table) return []
  const all = (selector: string) => [...table.querySelectorAll<HTMLElement>(selector)].filter(el => el.offsetWidth && el.offsetHeight)
  const one = (nodes: HTMLElement[]) => {
    const first = nodes.find(node => visibleSpot(node)) ?? nodes[0]
    return first ? [first] : []
  }
  switch (id) {
    case 'opponent-moves': {
      // The desktop Match button is portaled into the page header.
      const page = table.closest('.tablePage') ?? table
      return one([...page.querySelectorAll<HTMLElement>('.matchOptions, .playMenu')]
        .filter(el => el.offsetWidth && el.offsetHeight))
    }
    case 'board-jumps': return one(all('.runnerJump'))
    case 'keyboard-hints': {
      const current = focused?.closest<HTMLElement>('[data-keycap]')
      if (current && table.contains(current) && visibleSpot(current)) return [current]
      const labeled = all('button[data-keycap], .cardWrap[data-keycap]')
      // Before the popup mounts, keycaps are still hidden.
      return one(labeled.length ? labeled : all('.basicCell:not(:disabled)'))
    }
    case 'card-menu': {
      const cards = all('.arena .face.available')
      return one([...cards.filter(face => face.dataset.uid === tips.inspected), ...cards])
    }
    case 'program-install': {
      const review = all((picker.picking ? '.pickSheet' : '.task') + ' [data-review-pick] + .pickInfo')
      if (picker.picking || review.length) return one(review)
      const programs = all('.rig .face')
      for (const card of all('.hand .face[data-draggable]')) {
        const action = board.actions.find(a => a.card === card.dataset.uid && board.canReviewPrograms(a))
        if (!action?.programTargets || !visibleSpot(card)) continue
        const destination = programs.find(p => action.programTargets!.includes(p.dataset.uid!) && visibleSpot(p))
        if (destination) return [card, destination]
      }
      return []
    }
    case 'run-drag': {
      const cards = all('.arena .face[data-draggable]')
      const routes = board.actions.filter(a => a.runTargets?.length && !a.secondary)
      const [card] = one(cards.filter(el => routes.some(a => a.card === el.dataset.uid)))
      if (!card) return []
      const sites = routes.find(a => a.card === card.dataset.uid)!.runTargets!
      const server = all('.site .sitename').find(el =>
        sites.includes(el.closest<HTMLElement>('[data-site]')!.dataset.site!) && visibleSpot(el))
      return server ? [card, server] : [card]
    }
  }
}
