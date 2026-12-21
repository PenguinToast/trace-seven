import type { Action, View } from '../../types.ts'
import { installHostUid } from '../../engine/installLocation.ts'
import { alwaysReviewPrograms } from '../../engine/timing.ts'
import { titleMessage } from '../cards/names.ts'
import { cardAlias, creditMessage, english, joinMessages, labeled, msg, serverName as serverMessage, type Message } from '../../engine/messages.ts'
import { canKeepAll, isCardPick } from './board.ts'
import { pickVerbMessage } from './choiceLabels.ts'

export function optionalProgramReview(view: View, action: Action) {
  return action.programInstall === 'optional' && !view.reviewPrograms && !alwaysReviewPrograms(view)
}

export function optionalServerReview(action: Action) {
  return isCardPick(action) && canKeepAll(action)
}

// Keep prices and replacement reviews identical on a prompt and its tiles.
export function pickIntent(view: View, action: Action, edit = false) {
  const install = installIntent(view, action, edit)
  const verb = pickVerbMessage(view, action)
  const move = install?.labelMessage ?? (action.installCost != null ? msg('Install {0}₡', action.installCost) : verb)
  const dialog = !!install?.dialog || !!action.replaces?.length
  return { install, verb, move, dialog }
}

export function serverName(view: View, id: string) {
  if (id === 'new') return 'New remote'
  return view.servers.find(s => s.id === id)?.label ?? id
}

function intent(labelMessage: Message, hintMessage: Message, dialog: boolean, secondaryMessage?: Message, manageMessage?: Message) {
  return {
    ...labeled(labelMessage), hint: english(hintMessage), hintMessage, dialog,
    ...(secondaryMessage && { secondary: english(secondaryMessage), secondaryMessage }),
    ...(manageMessage && { manage: english(manageMessage), manageMessage }),
  }
}

// The panel and the host tile name the same public destination. Several
// copies of an upgrade can occupy one root, so distinguish their slots.
export function hostInstall(view: View, action: Action) {
  const uid = installHostUid(action.server)
  if (!uid) return
  for (const site of view.servers) {
    const host = site.root.find(f => f.uid === uid)
    if (!host?.id) continue
    const cost = action.installCost ?? action.creditCost
    const parts = [msg('Host on {0}', titleMessage(host)), serverMessage(site.label)]
    if (site.root.some(f => f !== host && f.id === host.id))
      parts.push(msg('root {0}', site.root.indexOf(host) + 1))
    if (cost != null) parts.push(msg('{0}₡', cost))
    return intent(cost == null ? msg('Host') : msg('Host · {0}₡', cost), joinMessages(parts), false)
  }
}

// Use the same intent on the board, in the chooser and in the action
// panel. An ellipsis means a second decision, never an immediate trash.
export function installIntent(view: View, action: Action | undefined, edit = false) {
  if (!action) return
  if (action.programInstall && (edit || !optionalProgramReview(view, action))) {
    const cost = action.installCost ?? action.creditCost
    const move = msg('Review…')
    return intent(cost == null ? move : joinMessages([move, msg('{0}₡', cost)]),
      msg('Install & trash programs…'), true)
  }
  const plan = action.serverInstall
  const server = plan?.server ?? action.fixedServer
  if (!server) return
  const name = serverMessage(serverName(view, server))
  const cost = plan?.cost ?? action.installCost
  const install = cost === undefined ? msg('Install') : msg('Install · {0}₡', cost)
  const ice = plan?.zone === 'ice'
  const at = msg(ice && action.kind === 'play' ? 'Install outermost at {0}' : 'Install at {0}', name)
  const hint = cost === undefined ? at : joinMessages([at, creditMessage(cost)])
  if (!plan) return intent(install, hint, false)

  const pick = isCardPick(action)
  if (plan.minimum) return intent(
    pick ? msg('Review…') : msg('Trash {0}+\ninstalled ice…', plan.minimum),
    msg(plan.minimum === 1 ? 'Choose at least {0} piece of installed ice to trash at {1}'
      : 'Choose at least {0} pieces of installed ice to trash at {1}', plan.minimum, name),
    true,
  )
  if (plan.required?.length) {
    const root = view.servers.find(s => s.id === server)?.root
    const replaced = action.replaces?.map((title, i) => {
      const face = root?.find(f => f.uid === plan.required![i])
      return face?.id ? titleMessage(face) : cardAlias(title)
    })
    const review = msg('Review the required replacement at {0}', name)
    return intent(
      msg(pick ? 'Replace…' : 'Replace installed\nroot card…'),
      replaced?.length ? joinMessages([review, joinMessages(replaced, ', ')]) : review,
      true,
    )
  }
  const manage = msg(ice ? 'Choose installed ice to trash at {0}' : 'Choose installed root cards to trash at {0}', name)
  if (edit) return intent(msg('Review…'), manage, true)
  return intent(
    pick ? install : cost === undefined ? msg('Add') : msg('Add\n{0}₡', cost),
    joinMessages([hint, msg(ice ? 'Keep all ice' : 'Keep all root cards')]),
    false, msg(ice ? 'Trash installed\nice…' : 'Trash installed\nroot cards…'), manage,
  )
}
