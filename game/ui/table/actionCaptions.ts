import { joinMessages, msg, named, type Message } from '../../engine/messages.ts'
import type { Action } from '../../types.ts'
import type { IconName } from '../icons.tsx'

export type ActionCaption = { verb: Message; cost?: Message; detail?: Message; icon?: IconName }

const gain = (amount: number) => msg('Gain {0}₡', amount)
const trash = msg('Trash this card')
// Use printed symbols for amounts. richText and the spoken label both
// resolve this token, including the localized singular or plural unit.
export const clickAmount = (n: number) => msg('{0}', n + '[click]')
const click = msg('Spend {0}', clickAmount(1))
const clickAndTrash = joinMessages([click, msg('trash this card')], ' + ')
const clickAndPower = (n: number) =>
  joinMessages([click, named(n === 1 ? '{n} power counter' : '{n} power counters', { n })], ' + ')
const once = msg('Once per turn')

// Only add up a quoted activation fee and a fixed install price.
// Other quotes can include variable costs, warnings or a choice of cards.
function hostedInstall({ args }: Message): ActionCaption | undefined {
  const verb = args?.[0]
  const fee = args?.[1]
  if (args?.separator !== ' · ' || args[2] !== undefined || typeof verb !== 'object' ||
      typeof fee !== 'object') return
  if (verb.key === '@join' && fee.key === 'once per turn') {
    const install = hostedInstall(verb)
    if (install && !install.detail) return { ...install, detail: once }
    return
  }
  if (verb.key !== 'Install {0}' && verb.key !== 'Install a hosted card') return
  if (fee.key === 'install cost' || fee.key === '{0}₡') return { verb, icon: 'download', cost: fee }
  if (fee.key !== '{0}₡ + {1}') return
  const activation = fee.args?.[0]
  const install = fee.args?.[1]
  if (typeof activation !== 'number' || typeof install !== 'object') return
  if (install.key === 'install cost') return { verb, icon: 'download', cost: fee }
  const price = install.args?.[0]
  if (install.key !== '{0}₡' || typeof price !== 'number') return
  return {
    verb, icon: 'download', cost: msg('Pay {0}₡ total', activation + price),
    detail: msg('{0}₡ to use the ability + {1}₡ to install.', activation, price),
  }
}

// These captions combine an effect and a cost or consequence in a single
// message. Match the complete template so an unknown or extended offer keeps
// its original wording, including any extra restrictions.
export function actionCaption(a: Action): ActionCaption | undefined {
  const label = a.labelMessage
  switch (label?.key) {
    case '@join': return a.kind === 'ability' ? hostedInstall(label) : undefined
    case 'Spend 1 click': return { verb: click }
    case 'Spend 2 clicks': return { verb: msg('Spend {0}', clickAmount(2)) }
    case 'Gain 1 click': return { verb: msg('Gain {0}', clickAmount(1)) }
    case 'Pay {0} credits':
      if (typeof label.args?.[0] !== 'number') return
      return { verb: msg('Pay {0}₡', label.args[0]) }
    case 'Trash to gain {0} credits':
      if (typeof label.args?.[0] !== 'number') return
      return { verb: gain(label.args[0]), icon: 'credits', cost: trash }
    case 'Trash · gain 3': return { verb: gain(3), icon: 'credits', cost: trash }
    case 'Trash to remove 1 tag':
    case 'Trash to remove a tag': return { verb: msg('Remove 1 tag'), icon: 'tags', cost: trash }
    case 'Trash to jack out': return { verb: msg('Jack out'), icon: 'undo', cost: trash }
    case 'Trash to draw 2 cards': return { verb: msg('Draw {0} cards', 2), icon: 'hand', cost: trash }
    case 'Trash to charge an installed card': return { verb: msg('Charge an installed card'), icon: 'bolt', cost: trash }
    case 'Spend 1 click and trash to gain 5 credits and remove 1 tag':
      return { verb: gain(5), cost: clickAndTrash, detail: msg('Remove 1 tag') }
    case 'Spend 1 click and trash to gain 9 credits and take 1 tag':
      return { verb: gain(9), cost: clickAndTrash, detail: msg('Take 1 tag') }
    case 'Spend 1 click and trash to gain 2 clicks and remove 1 tag':
      return { verb: msg('Gain {0} and remove 1 tag', clickAmount(2)), icon: 'delete', cost: clickAndTrash }
    case 'Spend and regain 1 click to run a remote':
      return { verb: msg('Run a remote'), icon: 'launch', cost: msg('Spend and regain {0}', clickAmount(1)),
        detail: joinMessages([once, msg('Take 1 tag if the run is unsuccessful.')]) }
    case 'Spend 1 click to host equipment':
      return { verb: msg('Host a card faceup'), icon: 'deck', cost: click,
        detail: msg('Choose a program or hardware from your grip.') }
    case 'Spend 1 click to host programs from your grip':
      return { verb: msg('Host programs faceup'), icon: 'deck', cost: click,
        detail: msg('Choose any number from your grip. They stay uninstalled.') }
    case 'Take 1 tag to give the ice −2 strength':
      return { verb: msg('Ice gets −2 strength'), icon: 'minus', cost: msg('Take 1 tag'),
        detail: joinMessages([once, msg('Until this encounter ends')]) }
    case 'Pay 2₡ · Trash Arruaceiras Crew and the encountered ice':
      return { verb: msg('Trash the encountered ice'), icon: 'delete',
        cost: joinMessages([msg('Pay {0}₡', 2), msg('trash this card')], ' + '), detail: msg('Strength 0 or less') }
    case 'Spend 1 click to gain 2 credits': return { verb: gain(2), icon: 'credits', cost: click }
    case 'Spend 1 click to install equipment at a discount':
      return { verb: msg('Install from your grip for 1₡ less'), icon: 'download', cost: click,
        detail: msg('Choose a program or hardware from your grip.') }
    case 'Spend 1 power · gain 3':
      return { verb: gain(3), icon: 'credits', cost: clickAndPower(1) }
    case 'Spend 5 power · gain 6 and return a resource':
      return { verb: gain(6), icon: 'undo', cost: clickAndPower(5),
        detail: msg('Put an installed resource on top of the Runner’s stack.') }
    case 'Move 2 advancement counters':
      return { verb: msg('Place 2 counters'), icon: 'arrow', cost: msg('Spend 2 advancement counters'),
        detail: joinMessages([once, msg('Choose another card you can advance in this server’s root.')]) }
    case 'Spend 2 advancements · tag the Runner':
      return { verb: msg('Give 1 tag'), icon: 'tags', cost: msg('Spend 2 advancement counters') }
    case 'Gain 6₡ · Runner gets 1 fewer click':
      return { verb: gain(6), detail: msg('Runner gets 1 fewer click next turn.') }
    case 'Gain 10₡ · Runner gets 1 extra click':
      return { verb: gain(10), detail: msg('Runner gets 1 extra click next turn.') }
  }
}
