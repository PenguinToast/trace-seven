import type { Action, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { creditWords } from '../symbols.ts'
import { canKeepAll, isCardPick } from './board.ts'

function serverName(view: View, id: string) {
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
  if (!plan) return { label: 'Install' + fee, hint: 'Install at ' + name + creditWords(fee), dialog: false }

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
    hint: (ice && action.kind === 'play' ? 'Install outermost at ' : 'Install at ') + name + creditWords(fee) +
      (ice ? ' · Keep all ice' : ' · Keep all root cards'),
    dialog: false, secondary: 'Trash installed\n' + installed + '…', manage,
  }
}

type Props = {
  view: View
  actions: Action[]
  editInstall: boolean
  setEditInstall: (edit: boolean) => void
}

export function InstallPreference({ view, actions, editInstall, setEditInstall }: Props) {
  const incoming = actions.filter(a => isCardPick(a) && (a.fixedServer || a.serverInstall))
  if (!incoming.length) return null
  const server = incoming[0].fixedServer ?? incoming[0].serverInstall!.server
  const optional = incoming.some(canKeepAll)
  return (
    <div className="installPreference">
      <strong><Glyph name="branch" /> {serverName(view, server)}</strong>
      {optional && (
        <label>
          <input type="checkbox" checked={editInstall} onChange={e => setEditInstall(e.target.checked)} />
          Choose installed cards to trash
        </label>
      )}
    </div>
  )
}
