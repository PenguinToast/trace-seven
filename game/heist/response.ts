import { raidCount, type Central, type Heist } from './model.ts'

export function finaleBudget(h: Heist) {
  if ((h.edition ?? 1) < 15) return (h.edition ?? 1) >= 7 ? 11 : 5
  if ((h.edition ?? 1) < 22) return h.security === 1 ? 3 : h.security === 2 ? 8 : 11
  return h.security === 1 ? 3 : h.security === 2 ? 5 : 8
}

// Announced on the public map. Live breaches count only for this raid.
// At debrief, the persisted count lets us show exactly the same forecast.
export function responseFor(h: Heist, scouted?: Central[]) {
  if ((h.edition ?? 1) < 7 || h.security < 3) return
  const target: Central = h.attempt % 2 ? 'hq' : 'rd'
  const hit = h.job !== 'hq' && !!scouted?.includes(target)
  const first = !!h.response || h.stage < raidCount(h) && hit
  // The debrief may supply the final report *and* this raid's live hits.
  // Only count a second breach if the previous one was in an earlier raid.
  const repeated = h.response === 1 && h.stage > 1 || h.response === 'late' && h.stage > 2
  const triggered = h.response === 2 || repeated && hit
  return { target, first, triggered }
}
