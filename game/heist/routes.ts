import type { Heist, Site } from './model.ts'

export const riverRoute = (h: Pick<Heist, 'edition'>) => (h.edition ?? 0) >= 17

// The deal is ordered from the outskirts toward HQ, left bank first.
// The tutorial has a single entrance, with both banks open from there.
export function routePosition(h: Heist, site: Site) {
  const i = h.sites!.findIndex(s => s.job === site.job)
  if (h.attempt === 1 && i === 0) return { stage: 1, bank: 'center' } as const
  const slot = i + Number(h.attempt === 1)
  return { stage: slot < 2 ? 1 : slot < 4 ? 2 : 3, bank: slot % 2 ? 'right' : 'left' } as const
}

// A failed raid still moves the Runner. Merely selecting a preview does not.
function visitedBanks(h: Heist, after: boolean) {
  return (h.sites ?? []).filter(s => s.result || (after && s.job === h.job))
    .map(s => routePosition(h, s).bank).filter(bank => bank !== 'center')
}

export const bridgeUsed = (h: Heist) => riverRoute(h) && new Set(visitedBanks(h, false)).size > 1

function choices(h: Heist, after: boolean) {
  const sites = h.sites ?? []
  const stage = h.stage + Number(after)
  if (!riverRoute(h)) return stage < sites.length ? sites.filter(s => !s.result && (!after || s.job !== h.job)) : []
  const banks = visitedBanks(h, after)
  const previous = banks.at(-1)
  const row = sites.filter(s => routePosition(h, s).stage === stage)
  // Offer the direct route first so the default never spends the crossing.
  if (previous === 'right') row.reverse()
  return new Set(banks).size > 1 ? row.slice(0, 1) : row
}

export const routeChoices = (h: Heist) => choices(h, false)
export const nextChoices = (h: Heist) => choices(h, true)

// Earlier branches go dark. Only the last pair connects directly to HQ.
export function headquartersSites(h: Heist) {
  const sites = h.sites ?? []
  return riverRoute(h) ? sites.filter((s, i) => s.result || i >= sites.length - 2) : sites
}

// Reaching a substation diverts its power, independently of the raid's
// payout. Both the last-raid preview and the finale read the same pair.
export const gridStrength = 3
export function gridShift(h: Heist) {
  const feeds = h.sites?.filter(s => s.grid)
  const cut = feeds?.find(s => s.result || s.job === h.job)?.grid
  const boosted = feeds?.find(s => s.grid !== cut)?.grid
  if (cut && boosted) return { cut, boosted }
}
