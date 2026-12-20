// Fit before the first paint. On rotation WebKit can deliver intermediate
// sizes, so finish the resize notifications before changing layout again.
// Short and folded layouts scroll either the task or the enclosing desk.
// A transiently shorter panel can lose its offset even when its final
// dimensions haven't changed. Only restore offsets that were clamped.
export function retainPanelScroll(element: Element) {
  const task = element.closest('.task'), desk = element.closest('.desk')
  const taskTop = task?.scrollTop ?? 0, deskTop = desk?.scrollTop ?? 0
  if (!taskTop && !deskTop) return
  return () => {
    if (taskTop && task && task.scrollTop < taskTop) task.scrollTop = taskTop
    if (deskTop && desk && desk.scrollTop < deskTop) desk.scrollTop = deskTop
  }
}

export function observeLayout(update: () => void, ...targets: Element[]) {
  update()
  return observeResize(update, ...targets)
}

export function observeResize(update: () => void, ...targets: Element[]) {
  let frame: number | undefined
  const observer = new ResizeObserver(() => {
    if (frame !== undefined) return
    frame = requestAnimationFrame(() => {
      frame = undefined
      update()
    })
  })
  for (const target of targets) observer.observe(target)
  return () => {
    observer.disconnect()
    if (frame !== undefined) cancelAnimationFrame(frame)
  }
}
