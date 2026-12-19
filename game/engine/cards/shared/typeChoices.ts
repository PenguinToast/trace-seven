import { labeled, msg } from '../../messages.ts'

// Naming a card type does not require a matching card. Even a type that
// cannot appear in the inspected zone is a legal choice (CR 1.15.1b and 2.15.2).
export const chooseCardType = msg('Choose a card type')
export const cardTypeLabels = {
  event: msg('Event'), hardware: msg('Hardware'), program: msg('Program'), resource: msg('Resource'),
  agenda: msg('Agenda'), asset: msg('Asset'), ice: msg('Ice'), operation: msg('Operation'),
  upgrade: msg('Upgrade'), identity: msg('Identity'),
}
export const cardTypeOptions = Object.entries(cardTypeLabels).map(([value, name]) => ({ value, ...labeled(name) }))
