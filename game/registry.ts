import { assets } from './engine/cards/assets.ts'
import { characters } from './engine/cards/characters.ts'
import { gateway } from './engine/cards/gateway.ts'
import { resources } from './engine/cards/resources.ts'
import { events } from './engine/cards/events.ts'
import { ice } from './engine/cards/ice.ts'
import { rig } from './engine/cards/rig.ts'
import { extras } from './engine/cards/extras.ts'
import { registry } from './engine/api.ts'
export { registry }
for (const pack of [gateway, assets, characters, events, resources, ice, rig, extras]) {
  for (const [id, program] of Object.entries(pack)) {
    if (Object.hasOwn(registry, id)) throw Error('Duplicate card definition: ' + id)
    registry[id] = program
  }
}
export const supported = new Set(Object.keys(registry))
