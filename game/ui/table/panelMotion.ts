export type PanelHeight = { height: number; below: boolean; stop?: () => void }

// Measure the final slots before animating. A stacked panel grows up
// from the tools. Beside the mat, flex layout keeps the tools pinned
// and lets the log and chat share the remaining space.
export function fitPanel(arena: HTMLElement, old: PanelHeight | undefined, time: number) {
  const table = arena.parentElement!
  if (table.matches('.replay, [data-viewing]')) return
  const below = getComputedStyle(table).getPropertyValue('--panel-layout') === 'stacked'
  const task = table.querySelector<HTMLElement>('.desk > .task:not([hidden])')
  const panel = below ? table.querySelector<HTMLElement>('.desk') : task
  // Discards move all choices to the hand. Retire the space above the
  // toolbar without keeping any of the old buttons or card faces alive.
  const slot = panel ?? table.querySelector<HTMLElement>('.desk:has(.chatRail) > .tools')
  const height = panel?.getBoundingClientRect().height ?? 0
  const from = old?.below === below ? old.height : height
  const next: PanelHeight = { height, below }
  const delta = height - from
  if (!slot || Math.abs(delta) < 1) return next
  const timing = { duration: time, easing: 'cubic-bezier(.2,.72,.3,1)' }
  // When a turn arrives before the previous slide finishes, the heading
  // and Purge can push Credit and Draw below the toolbar. Reveal the
  // bottom actions first, then let the rest of the panel slide into view.
  const pin = delta > 0 && task?.querySelector('.clickCount') && task.scrollHeight <= task.clientHeight + 1
    ? task.animate({ justifyContent: ['flex-end', 'flex-end'] }, timing)
    : undefined
  if (pin) pin.id = 'boardMotion'
  const move = slot.animate(panel ? [
    { height: from + 'px', maxHeight: 'none', ...(below && { marginTop: delta + 'px' }),
      ...(!from && { minHeight: '0px', paddingBlock: '0px', borderBlockWidth: '0px' }) },
    { height: height + 'px', maxHeight: 'none', ...(below && { marginTop: '0px' }) },
  ] : [{ marginTop: from + 'px' }, { marginTop: '0px' }], timing)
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
    pin?.cancel()
    mat?.cancel()
    next.stop = undefined
  }
  return next
}
