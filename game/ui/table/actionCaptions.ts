import { cards } from '../../catalog.ts'
import { basicTerms, installTerms, trashResourceTerms, type ActionTerms } from '../../engine/actionTerms.ts'
import { serverName, type Message } from '../../engine/messages.ts'
import type { Action, UnavailableAction, View } from '../../types.ts'
import type { IconName } from '../icons.tsx'
import { buttonTerms } from './buttonTerms.ts'

export type ActionCaption = { verb: Message; cost?: Message; detail?: Message; icon?: IconName; creditGain?: boolean }

const icons = {
  credits: 'credits', return: 'undo', tag: 'tags', draw: 'hand', charge: 'bolt', trash: 'delete', remove: 'delete',
  run: 'launch', host: 'deck', install: 'download', weaken: 'minus', move: 'arrow',
} satisfies Record<NonNullable<ActionTerms['cue']>, IconName>

export function termsCaption(terms: ActionTerms, kind?: UnavailableAction['kind']): ActionCaption {
  const { effect, cost, detail, cue, creditGain } = buttonTerms(terms)
  const icon = cue ? icons[cue] : kind === 'score' ? 'points' : kind === 'rez' ? 'bolt' : kind === 'advance' ? 'plus' : undefined
  return { verb: effect, cost, detail, icon, creditGain }
}

// Card rules supply their own terms. Basic actions already carry a quote.
// Never infer either from a caption, which may contain conditions or warnings.
export function actionCaption(a: Action, v: View): ActionCaption | undefined {
  if (a.terms) return termsCaption(a.terms)
  if (a.kind === 'score') return termsCaption(basicTerms('score'), 'score')
  if (a.creditCost === undefined) return
  if (a.kind === 'rez' || a.kind === 'advance')
    return termsCaption(basicTerms(a.kind, a.creditCost, a.clickCost), a.kind)
  if (a.kind === 'trash-resource')
    return termsCaption(trashResourceTerms(a.trashFromHQ, a.creditCost, a.clickCost))
  if (a.kind === 'play' && a.id) {
    const type = cards[a.id].type
    if (type === 'event' || type === 'operation') return termsCaption(basicTerms('play', a.creditCost, a.clickCost))
    const install = termsCaption(installTerms(a.creditCost, !!a.pickVerb, a.clickCost))
    if (a.pickVerb) return install
    const server = v.servers.find(s => s.id === a.server)
    if (a.server && !server) return
    return { ...install, detail: server && serverName(server.label) }
  }
}
