import type { Central, Heist } from './model.ts'

export function finaleBudget(h: Heist) {
  if ((h.edition ?? 1) < 15) return (h.edition ?? 1) >= 7 ? 11 : 5
  return h.security === 1 ? 3 : h.security === 2 ? 8 : 11
}

// Announced on the public map. Live breaches count only for this raid.
// At debrief, the persisted count lets us show exactly the same forecast.
export function responseFor(h: Heist, scouted?: Central[]) {
  if ((h.edition ?? 1) < 7 || h.security < 3) return
  const target: Central = h.attempt % 2 ? 'hq' : 'rd'
  const hit = !!scouted?.includes(target)
  const first = !!h.response || h.stage === 1 && hit
  const triggered = h.response === 2 || first && h.stage === 2 && hit
  return { target, first, triggered }
}
