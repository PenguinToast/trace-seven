import type { Action, View } from '../../types.ts'
import { text } from '../symbols.ts'
import { isCardPick } from './board.ts'

export function serverName(view: View, id: string) {
  if (id === 'new') return 'New remote'
  return view.servers.find(s => s.id === id)?.label ?? id
}

// Use the same intent on the board, in the chooser and in the action
// panel. An ellipsis means a second decision, never an immediate trash.
export function installIntent(view: View, action: Action | undefined, edit = false) {
  if (!action) return
  const plan = action.serverInstall
  const server = plan?.server ?? action.fixedServer
  if (!server) return
  const name = serverName(view, server)
  const cost = plan?.cost ?? action.installCost
  const fee = cost === undefined ? '' : ' · ' + cost + '₡'
  if (!plan) return { label: 'Install' + fee, hint: 'Install at ' + name + text(fee), dialog: false }

  const pick = isCardPick(action)
  if (plan.minimum) return {
    label: pick ? 'Review…' : 'Trash ' + plan.minimum + '+\ninstalled ice…',
    hint: 'Choose at least ' + plan.minimum + ' piece' + (plan.minimum === 1 ? '' : 's') + ' of installed ice to trash at ' + name,
    dialog: true,
  }
  if (plan.required?.length) return {
    label: pick ? 'Replace…' : 'Replace installed\nroot card…',
    hint: 'Review the required replacement at ' + name + (action.replaces?.length ? ' · ' + action.replaces.join(', ') : ''),
    dialog: true,
  }
  const ice = plan.zone === 'ice'
  const installed = ice ? 'ice' : 'root cards'
  const manage = 'Choose installed ' + installed + ' to trash at ' + name
  if (edit) return { label: 'Review…', hint: manage, dialog: true }
  return {
    label: pick ? 'Install' + fee : cost === undefined ? 'Add' : 'Add\n' + cost + '₡',
    hint: (ice && action.kind === 'play' ? 'Install outermost at ' : 'Install at ') + name + text(fee) +
      (ice ? ' · Keep all ice' : ' · Keep all root cards'),
    dialog: false, secondary: 'Trash installed\n' + installed + '…', manage,
  }
}
