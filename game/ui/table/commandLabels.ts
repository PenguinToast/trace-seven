import type { Action, Face, Player, UnavailableAction, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { decisionMessage } from '../../decisionLabels.ts'
import { clickAmount, termsOffer } from '../../engine/actionTerms.ts'
import { catalogKey, recordedSlot, cardName, english, joinMessages, cardMention, msg, named, type Message } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { identityName, originalIdentityName, title, titleMessage } from '../cards/names.ts'
import { cardMenu, identityOffers, isCardPick, runWarning } from './board.ts'
import { choiceLabels, pickCompletion, pickVerbMessage, priorityCardOption } from './choiceLabels.ts'
import { actionCaption, type ActionCaption } from './actionCaptions.ts'
import { hostInstall, installIntent } from './installIntent.ts'
import { priceLabel } from './presentation.ts'
import { quotedBreak } from './breakPayment.ts'

const clicks = (n: number) => named(n === 1 ? '{n} click' : '{n} clicks', { n })
const price = (n: number) => msg('{0}₡', n)
const line = (...parts: (Message | undefined | false)[]) => joinMessages(parts.filter((p): p is Message => !!p))
const full = (a: Action) => a.labelMessage ?? msg('@legacy', a.label)

// The rail already names a credit-priced ability, so show its payment once.
export function identityMove(ability: NonNullable<Player['identityAbility']>, action?: Action | UnavailableAction, render = english) {
  if (action?.terms) return render(termsOffer(action.terms).labelMessage)
  const { caption, clickCost, creditCost } = ability
  const effect = !creditCost && action && 'key' in action ? full(action) : msg(catalogKey(caption))
  return render(line(effect, !!clickCost && clickAmount(clickCost), !!creditCost && price(creditCost)))
}

// Replace the leading verb and card slot together, keeping destination,
// cost, warnings and any extra conditions separate from the abbreviation.
function abbreviated(message: Message, verb: Message): Message {
  if (message.key !== '@join' || !message.args) return verb
  const first = message.args[0] as Message
  return { ...message, args: { ...message.args, 0: abbreviated(first, verb) } }
}

export type OptionText = {
  verb: string; gain?: string; cost?: string; detail?: string; icon?: ActionCaption['icon']; immediate?: boolean
  creditGain?: boolean
  warning?: string
}

export function optionLabel({ warning, verb, gain, cost, detail }: OptionText) {
  return [warning, verb, gain, cost, detail].filter(Boolean).join(' · ')
}

export function optionText(caption: ActionCaption, render: (m: Message) => string, detail?: string): OptionText {
  return {
    verb: render(caption.verb), icon: caption.icon, creditGain: caption.creditGain,
    cost: caption.cost && render(caption.cost),
    detail: [caption.detail && render(caption.detail), detail].filter(Boolean).join(' · '),
  }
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
    if (a.accessSource && a.pickVerb) return a.pickVerbMessage ?? msg(catalogKey(a.pickVerb))
    if (a.mode === 'decline') return pickCompletion(v, a)
    if (chosen && isCardPick(a) && a.card === chosen.uid) {
      const install = installIntent(v, a, editInstall)
      if (install?.dialog) return install.labelMessage
      const fee = a.serverInstall?.cost ?? a.installCost
      if (fee != null) return line(msg('Install'), price(fee))
      return pickVerbMessage(v, a) ?? msg('Choose this card')
    }
    if (a.kind === 'credit') return msg('+1 credit')
    if (a.kind === 'draw' && a.labelMessage?.args?.[0] !== undefined) return msg('Draw {0}', recordedSlot(a.labelMessage, '0')!)
    if (!chosen && v.phase === 'access' && v.focus?.id && a.access === 'steal')
      return abbreviated(full(a), msg(a.creditCost ? 'Steal' : 'Steal agenda'))
    if (a.kind === 'expend' && chosen?.uid === a.card)
      return line(msg('Reveal and trash'), clicks(1), price(a.creditCost ?? 1))
    if (a.kind === 'trash-resource' && a.card === chosen?.uid)
      return line(msg('Trash'), clicks(1), msg('{0}', priceLabel(a)))
    if (chosen?.id && chosen.id === a.id && ['play', 'score', 'rez', 'advance'].includes(a.kind)) {
      if (a.programInstall && installIntent(v, a)) return abbreviated(full(a), msg('Install & trash programs…'))
      const type = cards[chosen.id].type
      const verb = a.kind === 'play' ? type === 'operation' || type === 'event' ? 'Play' : 'Install'
        : a.kind === 'score' ? 'Score' : a.kind === 'rez' ? 'Rez' : 'Advance'
      return abbreviated(full(a), msg(verb))
    }
  }
  return (a: Action): { label: string; spoken: string; option?: OptionText; trigger?: { context: Message; place?: string } } => {
    if (priorityTarget) {
      const { verb, gain, detail } = priorityCardOption(v, a)
      const label = render(line(verb, gain, detail))
      return { label, spoken: label, option: useRows ? {
        verb: render(verb), gain: gain && render(gain), detail: detail && render(detail),
        icon: a.earlyAnswer ? 'target' : 'bolt', immediate: !a.earlyAnswer,
      } : undefined }
    }
    if (!useRows && singleIdentity && a.kind === 'ability' && a.card === owner.identity.uid) {
      const effect = identityMove(singleIdentity, a, render)
      const name = language ? identityName(language.title(owner.identity)) : originalIdentityName(title(owner.identity))
      const label = chosen ? effect : name + ' · ' + effect
      return { label, spoken: label }
    }
    const host = (chosen || !a.card) && hostInstall(v, a)
    const short = host ? host.hintMessage : shortLabel(a)
    const source = !chosen && a.id && ['ability', 'dynamic-ability'].includes(a.kind) &&
      !cardMention(a.labelMessage, cards[a.id])
      ? a.card === owner.identity.uid ? titleMessage(owner.identity) : cardName(cards[a.id]) : undefined
    const move = a.dynamic === 'auto-pump-and-break'
      ? line(msg('Break all'), quotedBreak(a).price) : short ?? decisionMessage(v, a)
    const detail = notes.get(a)
    // Break all and other specialized pickers keep their own layout. Each
    // neighboring printed action still owns its effect, price and details.
    const printed = chosen && a.card === chosen.uid && (a.terms || a.playWarning) &&
      !isCardPick(a) && !a.trigger && !a.access && a.dynamic !== 'auto-pump-and-break'
    if (printed || (useRows && (chosen || a.kind === 'choice'))) {
      const review = a.programInstall && installIntent(v, a, editInstall)
      const caption = actionCaption(a, v) ?? { verb: move, cost: review && a.installCost != null ? price(a.installCost) : undefined }
      const option = optionText(review ? { ...caption, verb: msg('Install & trash programs…') } : caption, render, detail)
      if (a.playWarning && !runWarning(a)) {
        option.warning = a.playWarningMessage ? render(a.playWarningMessage) : a.playWarning
        if (a.kind === 'play' && option.cost) {
          option.verb += ' ' + render(msg('anyway ·')) + ' ' + option.cost
          option.cost = undefined
        }
        if (a.poolAfter !== undefined)
          option.detail = [option.detail, render(msg('{0}₡ after payment', a.poolAfter))].filter(Boolean).join(' · ')
      }
      const label = optionLabel(option)
      return { label, spoken: label, option }
    }
    const cost = a.kind === 'play' && a.clickCost && a.clickCost > 1 ? clicks(a.clickCost) : undefined
    const label = a.emptyPurge
      ? render(a.clickCost ? msg('Purge 0 virus counters · {0} clicks', a.clickCost) : msg('Purge 0'))
      : [source && render(source), render(move), detail, cost && render(cost)].filter(Boolean).join(' · ')
    const spoken = a.accessSource ? [render(full(a)), detail].filter(Boolean).join(' · ')
      : (a.kind === 'expend' || a.answer !== undefined) && short ? render(short) : a.kind === 'trash-resource' && chosen && a.card === chosen.uid
      ? render(line(msg('Trash {0}', titleMessage(chosen)), clicks(1), msg('{0}', priceLabel(a))))
      : short && !detail && !host && a.mode !== 'decline' ? render(line(isCardPick(a) && short, full(a), cost,
        !!a.programInstall && !!installIntent(v, a, editInstall) && msg('Choose programs to trash'))) : label
    if (a.trigger) return { label, spoken, trigger: { context: move, place: detail } }
    return { label, spoken }
  }
}
