import { createContext, useContext, useLayoutEffect, useSyncExternalStore, type ReactNode } from 'react'
import { stopBoardAnimations } from './animationSpeed.ts'
import { touchDevice } from './device.ts'
import { useStored } from './storage.ts'

const systemMotion = () => matchMedia('(prefers-reduced-motion: reduce)')
function watchSystemMotion(update: () => void) {
  const media = systemMotion()
  media.addEventListener('change', update)
  return () => media.removeEventListener('change', update)
}

function usePreferences() {
  const systemReduced = useSyncExternalStore(watchSystemMotion, () => systemMotion().matches)
  const [reduced, setReduced] = useStored<boolean | null>('reduced', null)
  const [ambient, setAmbient] = useStored('animatedArt', !touchDevice())
  const reduce = reduced ?? systemReduced
  const animateArt = ambient && !reduce && !systemReduced

  // Keep decisions and board effects independent of decorative loops.
  // Animated SVG images also need to select their still asset at render time.
  useLayoutEffect(() => {
    const root = document.documentElement
    root.classList.toggle('still', reduce)
    root.classList.toggle('ambient', animateArt)
    if (reduce) stopBoardAnimations()
  }, [reduce, animateArt])
  return { reduce, setReduced, animateArt, setAmbient, systemReduced }
}

const Preferences = createContext<ReturnType<typeof usePreferences> | null>(null)
export const useMotionPreferences = () => useContext(Preferences)!

export function MotionPreferences({ children }: { children: ReactNode }) {
  const settings = usePreferences()
  return <Preferences value={settings}>{children}</Preferences>
}
