// A journal or settings dialog can be removed without firing a close event.
export function obscured(element: Element | null) {
  const dialogs = document.querySelectorAll('dialog[open]')
  return document.hidden || (dialogs.length > 0 && !dialogs[dialogs.length - 1].contains(element))
}
export function watchVisibility(update: () => void) {
  const watch = new MutationObserver(update)
  watch.observe(document.body, { childList: true, subtree: true, attributeFilter: ['open'] })
  document.addEventListener('visibilitychange', update)
  return () => {
    watch.disconnect()
    document.removeEventListener('visibilitychange', update)
  }
}
