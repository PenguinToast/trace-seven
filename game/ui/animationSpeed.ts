import { useEffect, useLayoutEffect, useState } from 'react'
import { playSpeed, type PlaySpeed } from '../playSpeed.ts'
import { local, stored } from './storage.ts'

const factors: Record<PlaySpeed, number> = { relaxed: 2.6, steady: 1.75, quick: 1 }
const key = 'animationSpeed'
const read = () => playSpeed(stored(key, null))

// The CSS and Web Animations APIs share the same scale. Keep interactive
// transitions (hover, drag, focus) and game commands outside this clock.
let factor = factors[playSpeed(null)]
let playbackRate = 1
export function duration(ms: number) {
  return ms * factor / playbackRate
}

function syncDuration() {
  document.documentElement.style.setProperty('--play-duration', String(duration(1)))
}

export const boardAnimations = () => document.getAnimations().filter(a => a.id === 'boardMotion')

export function stopBoardAnimations() {
  for (const a of boardAnimations()) a.cancel()
}

// Leave the saved animation preference and the live opponent's clock alone.
export function usePlaybackRate(rate: number) {
  useLayoutEffect(() => {
    if (rate === 1) return
    playbackRate = rate
    syncDuration()
    return () => {
      playbackRate = 1
      syncDuration()
    }
  }, [rate])
}

export function useAnimationSpeed() {
  const [speed, set] = useState(read)
  useLayoutEffect(() => {
    factor = factors[speed]
    syncDuration()
  }, [speed])
  useEffect(() => {
    function sync(event: StorageEvent) {
      if (!event.key || event.key === key) set(read())
    }
    window.addEventListener('storage', sync)
    return () => window.removeEventListener('storage', sync)
  }, [])
  function setSpeed(value: PlaySpeed) {
    local.set(key, JSON.stringify(value))
    set(value)
  }
  return { speed, setSpeed }
}
