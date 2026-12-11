import { cards } from '../../catalog.ts'
import { clickAmount, type ActionTerms } from '../../engine/actionTerms.ts'
import { joinMessages, msg, serverName, type Message } from '../../engine/messages.ts'
import type { Action, View } from '../../types.ts'
import type { IconName } from '../icons.tsx'

export type ActionCaption = { verb: Message; cost?: Message; detail?: Message; icon?: IconName; creditGain?: boolean }

const icons = {
  credits: 'credits', return: 'undo', tag: 'tags', draw: 'hand', charge: 'bolt', trash: 'delete', remove: 'delete',
  run: 'launch', host: 'deck', install: 'download', weaken: 'minus', move: 'arrow',
} satisfies Record<NonNullable<ActionTerms['cue']>, IconName>

// Card rules supply their own terms. Basic actions already carry a quote.
// Never infer either from a caption, which may contain conditions or warnings.
export function actionCaption(a: Action, v: View): ActionCaption | undefined {
  if (a.terms) {
    const { effect, cost, detail, cue, creditGain } = a.terms
    return { verb: effect, cost, detail, icon: cue && icons[cue], creditGain }
  }
  if (a.kind === 'score') return { verb: msg('Score'), icon: 'points' }
  if (a.creditCost === undefined || a.playWarning) return
  const credits = msg('{0}₡', a.creditCost ?? 'X')
  if (a.kind === 'rez') return { verb: msg('Rez'), cost: credits, icon: 'bolt' }
  const clicks = clickAmount(a.clickCost ?? 1)
  const cost = joinMessages([clicks, credits], ' + ')
  if (a.kind === 'advance') return { verb: msg('Advance'), cost, icon: 'plus' }
  if (a.kind === 'trash-resource') return {
    verb: msg('Trash'), cost: a.trashFromHQ ? joinMessages([msg('Trash {0} from HQ +', a.trashFromHQ), cost], ' ') : cost,
  }
  if (a.kind === 'play' && a.id) {
    const type = cards[a.id].type
    if (type === 'event' || type === 'operation') return { verb: msg('Play'), cost }
    if (a.pickVerb) return { verb: msg('Install'), cost: clicks, detail: msg('Choose where to install') }
    const server = v.servers.find(s => s.id === a.server)
    if (a.server && !server) return
    return { verb: msg('Install'), cost, detail: server && serverName(server.label) }
  }
}
