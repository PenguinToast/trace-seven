import { useSyncExternalStore } from 'react'

function prefersStill() {
  return document.documentElement.classList.contains('still') || matchMedia('(prefers-reduced-motion: reduce)').matches
}

function watchMotion(update: () => void) {
  const media = matchMedia('(prefers-reduced-motion: reduce)')
  const watch = new MutationObserver(update)
  watch.observe(document.documentElement, { attributeFilter: ['class'] })
  media.addEventListener('change', update)
  return () => {
    watch.disconnect()
    media.removeEventListener('change', update)
  }
}

// CSS animations and independently rendered SVG cards follow the same
// in-game preference and react to changes in the device setting.
export const useStillArt = () => useSyncExternalStore(watchMotion, prefersStill)
