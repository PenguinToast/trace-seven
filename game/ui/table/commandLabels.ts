import type { Action, Face, Player, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { decisionMessage } from '../../decisionLabels.ts'
import { cardName, english, joinMessages, cardMention, msg, named, type Message } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { identityName, title, titleMessage } from '../cards/names.ts'
import { cardMenu, identityOffers, isCardPick } from './board.ts'
import { captionParts, choiceLabels, pickCompletion, pickVerbMessage, priorityCardOption } from './choiceLabels.ts'
import { actionCaption, clickAmount, type ActionCaption } from './actionCaptions.ts'
import { installIntent } from './installIntent.ts'
import { fullBreakPrice, priceLabel } from './presentation.ts'

const clicks = (n: number) => named(n === 1 ? '{n} click' : '{n} clicks', { n })
const price = (n: number) => msg('{0}₡', n)
const line = (...parts: (Message | undefined | false)[]) => joinMessages(parts.filter((p): p is Message => !!p))
const full = (a: Action) => a.labelMessage ?? msg('@legacy', a.label)

// The rail already names a credit-priced ability, so show its payment once.
export function identityMove(ability: NonNullable<Player['identityAbility']>, action?: Action, render = english) {
  const { caption, clickCost, creditCost } = ability
  const effect = creditCost || !action ? msg(caption) : full(action)
  return render(line(effect, !!clickCost && clicks(clickCost), !!creditCost && price(creditCost)))
}

// Replace the leading verb and card slot together, keeping destination,
// cost, warnings and any extra conditions separate from the abbreviation.
function abbreviated(message: Message, verb: Message): Message {
  if (message.key !== '@join' || !message.args) return verb
  const first = message.args[0] as Message
  return { ...message, args: { ...message.args, 0: abbreviated(first, verb) } }
}

// A card needs no presentation metadata. Preserve the entire command if
// there's no structured price or shorter localized caption for the effect.
function menuCaption(a: Action, move: Message): ActionCaption {
  const specific = actionCaption(a)
  if (specific) return specific
  const [verb, ...rest] = captionParts(move)
  const basic = a.kind === 'advance' || a.kind === 'play'
  const priced = basic || a.kind === 'rez' || a.kind === 'expend' || a.kind === 'trash-resource'
  const cost = priced ? rest.filter(p => p.key === '{0}₡' || p.key === '{n} click' || p.key === '{n} clicks') : []
  const detail = rest.filter(p => !cost.includes(p))
  const amounts = cost.map(p => typeof p.args?.n === 'number' ? clickAmount(p.args.n) : p)
  if (basic) amounts.unshift(clickAmount(a.clickCost ?? 1))
  return {
    verb, cost: amounts.length ? joinMessages(amounts, ' + ') : undefined,
    detail: detail.length ? joinMessages(detail) : undefined,
    icon: a.kind === 'advance' ? 'plus' : a.kind === 'rez' ? 'bolt' : a.kind === 'score' ? 'points' : undefined,
  }
}

export type OptionText = {
  verb: string; gain?: string; cost?: string; detail?: string; icon?: ActionCaption['icon']; immediate?: boolean
  creditGain?: boolean
}

export function commandLabels(v: View, list: Action[], chosen?: Face, editInstall = false, language?: Language,
  useRows = !!cardMenu(v, list, chosen)) {
  const render = language?.translate ?? english
  const notes = choiceLabels(v, list, language)
  const priorityTarget = chosen && list.some(a => a.earlyAnswer && isCardPick(a))
  const owner = v[v.side]
  const singleIdentity = owner.identityAbility && identityOffers(owner, v.responses ?? v.actions).length === 1
    ? owner.identityAbility : undefined
  function shortLabel(a: Action): Message | undefined {
    if (a.pickPurpose === 'jackOut' && a.answer != null) return msg(a.answer ? 'Jack out' : 'Continue run')
    if (a.accessSource && a.pickVerb) return a.pickVerbMessage ?? msg(a.pickVerb)
    if (a.mode === 'decline') return pickCompletion(v, a)
    if (chosen && isCardPick(a) && a.card === chosen.uid) {
      const install = installIntent(v, a, editInstall)
      if (install?.dialog) return install.labelMessage
      const fee = a.serverInstall?.cost ?? a.installCost
      if (fee != null) return line(msg('Install'), price(fee))
      return pickVerbMessage(v, a) ?? msg('Choose this card')
    }
    if (a.kind === 'credit') return msg('+1 credit')
    if (a.kind === 'draw' && a.labelMessage?.args?.[0] !== undefined) return msg('Draw {0}', a.labelMessage.args[0])
    if (!chosen && v.phase === 'access' && v.focus?.id && a.access === 'steal')
      return abbreviated(full(a), msg(a.creditCost ? 'Steal' : 'Steal agenda'))
    if (a.kind === 'expend' && chosen?.uid === a.card)
      return line(msg('Reveal and trash'), clicks(1), price(a.creditCost ?? 1))
    if (a.kind === 'trash-resource' && a.card === chosen?.uid)
      return line(msg('Trash'), clicks(1), msg('{0}', priceLabel(a)))
    if (chosen?.id && chosen.id === a.id && ['play', 'score', 'rez', 'advance'].includes(a.kind)) {
      const type = cards[chosen.id].type
      const verb = a.kind === 'play' ? type === 'operation' || type === 'event' ? 'Play' : 'Install'
        : a.kind === 'score' ? 'Score' : a.kind === 'rez' ? 'Rez' : 'Advance'
      return abbreviated(full(a), msg(verb))
    }
  }
  return (a: Action): { label: string; spoken: string; option?: OptionText } => {
    if (priorityTarget) {
      const { verb, gain, detail } = priorityCardOption(v, a)
      const label = render(line(verb, gain, detail))
      return { label, spoken: label, option: useRows ? {
        verb: render(verb), gain: gain && render(gain), detail: detail && render(detail),
        icon: a.earlyAnswer ? 'target' : 'bolt', immediate: !a.earlyAnswer,
      } : undefined }
    }
    if (singleIdentity && a.kind === 'ability' && a.card === owner.identity.uid) {
      const effect = identityMove(singleIdentity, a, render)
      const label = chosen ? effect : identityName(language?.title(owner.identity) ?? title(owner.identity)) + ' · ' + effect
      return { label, spoken: label }
    }
    const short = shortLabel(a)
    const source = !chosen && a.id && ['ability', 'dynamic-ability'].includes(a.kind) &&
      !cardMention(a.labelMessage, cards[a.id])
      ? a.card === owner.identity.uid ? titleMessage(owner.identity) : cardName(cards[a.id]) : undefined
    const move = a.dynamic === 'auto-pump-and-break'
      ? line(msg('Break all'), fullBreakPrice(a)) : short ?? decisionMessage(v, a)
    const detail = notes.get(a)
    if (useRows && (chosen || a.kind === 'choice') && !a.playWarning) {
      const caption = menuCaption(a, move)
      const option: OptionText = {
        verb: render(caption.verb), icon: caption.icon, cost: caption.cost && render(caption.cost),
        creditGain: caption.verb.key === 'Gain {0}₡',
        detail: [caption.detail && render(caption.detail), detail].filter(Boolean).join(' · '),
      }
      const label = [option.verb, option.cost, option.detail].filter(Boolean).join(' · ')
      return { label, spoken: label, option }
    }
    const cost = a.kind === 'play' && a.clickCost && a.clickCost > 1 ? clicks(a.clickCost) : undefined
    const label = a.emptyPurge
      ? render(a.clickCost ? msg('Purge 0 virus counters · {0} clicks', a.clickCost) : msg('Purge 0'))
      : [source && render(source), render(move), detail, cost && render(cost)].filter(Boolean).join(' · ')
    const spoken = a.accessSource ? [render(full(a)), detail].filter(Boolean).join(' · ')
      : (a.kind === 'expend' || a.answer !== undefined) && short ? render(short) : a.kind === 'trash-resource' && chosen && a.card === chosen.uid
      ? render(line(msg('Trash {0}', titleMessage(chosen)), clicks(1), msg('{0}', priceLabel(a))))
      : short && !detail && a.mode !== 'decline' ? render(line(isCardPick(a) && short, full(a), cost)) : label
    return { label, spoken }
  }
}
