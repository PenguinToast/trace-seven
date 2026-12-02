import type { Heist, Site } from './model.ts'

export const hasRoutes = (h: Pick<Heist, 'edition'>) => (h.edition ?? 0) >= 17

export const districts = {
  river: { name: 'The river', landmark: undefined, row: 0 },
  underway: { name: 'The Underway', landmark: 'switchyard', row: 1 },
  beanstalk: { name: 'The Beanstalk', landmark: 'skyhook', row: 2 },
  floodplain: { name: 'The Floodplain', landmark: 'sluice', row: 3 },
} as const
export type District = keyof typeof districts

// The first two deals teach the river. Later circuits visit all four
// districts, swapping slots so every district gets both Audit and ordinary deals.
export function districtFor(attempt: number): District {
  if (attempt <= 2) return 'river'
  const circuit = ['underway', 'beanstalk', 'floodplain', 'river',
    'beanstalk', 'underway', 'river', 'floodplain'] as const
  return circuit[(attempt - 3) % circuit.length]
}
export const district = (h: Heist) => (h.edition ?? 0) >= 19 ? districtFor(h.attempt) : 'river'

// Each district inserts its landmark between the left and right sites
// of one row. The Warehouse tutorial has only one way in.
export function routePosition(h: Heist, site: Site) {
  const i = h.sites!.findIndex(s => s.job === site.job)
  if (h.attempt === 1 && i === 0) return { stage: 1, bank: 'center' } as const
  const row = districts[district(h)].row
  const extra = 2 * row - 1
  if (row && i === extra) return { stage: row, bank: 'center' } as const
  const slot = i + Number(h.attempt === 1) - Number(row && i > extra)
  return { stage: slot < 2 ? 1 : slot < 4 ? 2 : 3, bank: slot % 2 ? 'right' : 'left' } as const
}

function visitedBanks(h: Heist, after: boolean) {
  return (h.sites ?? []).filter(s => s.result || (after && s.job === h.job))
    .map(s => routePosition(h, s).bank)
}

export const bridgeUsed = (h: Heist) => hasRoutes(h) && district(h) === 'river' &&
  new Set(visitedBanks(h, false).filter(bank => bank !== 'center')).size > 1

function choices(h: Heist, after: boolean) {
  const sites = h.sites ?? []
  const stage = h.stage + Number(after)
  if (!hasRoutes(h)) return stage < sites.length ? sites.filter(s => !s.result && (!after || s.job !== h.job)) : []
  const banks = visitedBanks(h, after)
  const previous = banks.at(-1)
  const row = sites.filter(s => routePosition(h, s).stage === stage)
  if (previous === 'right') row.reverse()
  if (!previous || previous === 'center') return row
  switch (district(h)) {
    // Switchyard chooses a through line on raid two. Local trains have
    // a fixed second stop but reach a junction before the last raid.
    case 'underway': return stage === 2 || banks[0] === 'center' ? row.slice(0, 1) : row
    case 'beanstalk': return stage === 2 ? row.slice(0, 2) : row.slice(0, 1)
    case 'floodplain': return row.slice(0, 2)
    case 'river': return new Set(banks.filter(b => b !== 'center')).size > 1 ? row.slice(0, 1) : row
  }
}

export const routeChoices = (h: Heist) => choices(h, false)
export const nextChoices = (h: Heist) => choices(h, true)

// The Floodplain's second job selects two adjacent feeds. The far feed
// goes dark. Both Beanstalk feeds stay live even on a local lift.
export function finalSites(h: Heist) {
  const sites = h.sites ?? []
  if (district(h) !== 'floodplain') return sites.slice(-2)
  const second = sites.find(s => routePosition(h, s).stage === 2 && (s.result || s.job === h.job))
  if (!second) return sites.slice(-3)
  return sites.slice(-3).filter(s => routePosition(h, s).bank === 'center' ||
    routePosition(h, s).bank === routePosition(h, second).bank)
}

export function headquartersSites(h: Heist) {
  const sites = h.sites ?? []
  if (!hasRoutes(h)) return sites
  const feeds = finalSites(h)
  return sites.filter(s => s.result || feeds.includes(s))
}

// A local freight lift locks the last stop but carries supplies to HQ.
// Count the chosen lift even on a lost job, just like a river crossing.
export const freightCredits = 3
export const localLift = (h: Heist) => district(h) === 'beanstalk' && h.stage >= 2 &&
  h.job !== 'skyhook' && !h.sites?.some(s => s.job === 'skyhook' && s.result)

export const gridStrength = 3
export function gridShift(h: Heist) {
  const feeds = finalSites(h)
  const cut = feeds.find(s => s.result || s.job === h.job)?.grid
  const boosted = feeds.find(s => s.grid !== cut)?.grid
  if (cut && boosted) return { cut, boosted }
}
