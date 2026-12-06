export type PanelHeight = { height: number; below: boolean; guided: boolean; stop?: () => void }

// Keep the tools pinned. On a phone the top edge moves, beside the mat
// the bottom edge moves. Measure the new layout before animating either
// edge so the board can aim its glides at the final slots.
export function fitPanel(arena: HTMLElement, old: PanelHeight | undefined, time: number) {
  const table = arena.parentElement!
  if (table.matches('.replay, [data-viewing]')) return
  const guided = table.hasAttribute('data-lesson')
  const layout = getComputedStyle(table).getPropertyValue('--panel-layout')
  // Desktop lessons also animate through their last guided step.
  if (!layout && !guided && !(old?.guided && table.hasAttribute('data-independent'))) return
  const below = layout === 'stacked'
  const panel = table.querySelector<HTMLElement>(below ? '.desk' : '.desk > .task:not([hidden])')
  if (!panel) return
  const height = panel.getBoundingClientRect().height
  const from = old?.below === below ? old.height : height
  const next: PanelHeight = { height, below, guided }
  const delta = height - from
  if (!from || !height || Math.abs(delta) < 1) return next
  const timing = { duration: time, easing: 'cubic-bezier(.2,.72,.3,1)' }
  const move = panel.animate([
    { height: from + 'px', maxHeight: 'none', ...(below && { marginTop: delta + 'px' }) },
    { height: height + 'px', maxHeight: 'none', ...(below && { marginTop: '0px' }) },
  ], timing)
  move.id = 'boardMotion'
  let mat: Animation | undefined
  if (below && delta > 0) {
    // Let the fan travel through the space the panel is about to occupy.
    // Opposite padding and margin preserve the mat's content dimensions.
    mat = arena.animate([
      { paddingBottom: delta + 'px', marginBottom: -delta + 'px' },
      { paddingBottom: '0px', marginBottom: '0px' },
    ], timing)
    mat.id = 'boardMotion'
  }
  next.stop = () => {
    // A fast reply can replace this step halfway through the slide.
    next.height = from + delta * (move.effect?.getComputedTiming().progress ?? 1)
    move.cancel()
    mat?.cancel()
    next.stop = undefined
  }
  return next
}
