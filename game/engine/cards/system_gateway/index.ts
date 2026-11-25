import { agendaCards } from './agenda.ts'
import { assetCards } from './asset.ts'
import { eventCards } from './event.ts'
import { hardwareCards } from './hardware.ts'
import { iceCards } from './ice.ts'
import { identityCards } from './identity.ts'
import { operationCards } from './operation.ts'
import { programCards } from './program.ts'
import { resourceCards } from './resource.ts'
import { upgradeCards } from './upgrade.ts'

export const system_gateway = {
  sets: ['system_gateway'],
  byType: {
    agenda: agendaCards,
    asset: assetCards,
    event: eventCards,
    hardware: hardwareCards,
    ice: iceCards,
    identity: identityCards,
    operation: operationCards,
    program: programCards,
    resource: resourceCards,
    upgrade: upgradeCards,
  },
}
