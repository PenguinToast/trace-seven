import type { Card } from '../catalog.ts'
import { systems, systemIds, type System } from './systems.ts'
import type { Heist, Site } from './model.ts'
import { theftTarget } from './contacts.ts'

export type Form = 'agenda' | 'hardware' | 'upgrade' | 'contract'
export const systemId = (id: System, form: Form) => 'heist_' + form + '_' + id
export const boardRaid = (h: Pick<Heist, 'edition' | 'sites'>) => !!h.sites && (h.edition ?? 0) >= 12
export const prizeLane = (site: Site) => theftTarget(site.contract)
export const prizeId = (site: Site) => systemId(site.system, prizeLane(site) === 'remote1' ? 'agenda' : 'contract')
// A route with no disabled systems can leave all four with the Corp.
export const corpLanes = ['hq', 'rd', 'archives', 'remote1'] as const

// These identifiers exist only for scenario pieces. A card can be looked
// up for actions and replays, but never appears in a constructed card pool.
export const heistCards: Card[] = []
for (const id of systemIds) {
  const { name, boon, threat } = systems[id]
  for (const form of ['agenda', 'hardware', 'upgrade', 'contract'] as const) {
    const key = systemId(id, form)
    const type = form === 'contract' ? 'upgrade' : form
    const text = form === 'agenda'
      ? 'Steal this agenda and finish the raid to gain its hardware. If scored, it becomes a finale upgrade.\nHardware — ' + boon
      : form === 'contract' ? 'Trash this upgrade and finish the raid to gain its hardware.\nHardware — ' + boon
      : form === 'hardware' ? boon : threat
    heistCards.push({
      id: key, code: key, title: name, text, art: '/heist-art/' + key + '.svg',
      faces: [], designer: 'Trace Seven', artist: 'Trace Seven', type,
      side: form === 'hardware' ? 'runner' : 'corp', subtypes: ['system'],
      set: 'heist', faction: 'neutral', formats: [],
      cost: form === 'agenda' ? null : form === 'hardware' ? 2 : 1,
      strength: null, link: 0, memory: null,
      trash: form === 'contract' ? 3 : form === 'upgrade' ?
        (id === 'salvage' || id === 'express' ? 2 : 3) : null,
      advancement: type === 'agenda' ? 4 : null, points: type === 'agenda' ? 1 : null,
      unique: true, copies: 1, minSize: 0, limit: null, influence: 0,
    })
  }
}
export const heistCardIds = new Set(heistCards.map(c => c.id))
