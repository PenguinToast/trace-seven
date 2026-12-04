import type { Action, Face, Player, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { decisionLabel } from '../../decisionLabels.ts'
import { identityName, title } from '../cards/names.ts'
import { isCardPick } from './board.ts'
import { choiceLabels, pickCompletion, pickVerb } from './choiceLabels.ts'
import { installIntent } from './installIntent.ts'
import { fullBreakLabel, resourceTrashLabel } from './presentation.ts'

// Keep the recorded ability label intact. The rail caption already names
// the effect of a credit-priced ability, so its payment appears only once.
export function identityMove(ability: NonNullable<Player['identityAbility']>, action?: Action) {
  const { caption, clickCost, creditCost } = ability
  const effect = creditCost ? caption : action?.label ?? caption
  return [effect, clickCost && clickCost + (clickCost === 1 ? ' click' : ' clicks'), creditCost && creditCost + '₡']
    .filter(Boolean).join(' · ')
}

export function commandLabels(v: View, list: Action[], chosen?: Face, editInstall = false) {
  const notes = choiceLabels(v, list)
  const owner = v[v.side]
  // Multiple modes must retain their own prices and distinct labels.
  const singleIdentity = owner.identityAbility && (v.responses ?? v.actions).filter(a =>
    a.card === owner.identity.uid && (a.kind === 'ability' || a.kind === 'dynamic-ability'),
  ).length === 1 ? owner.identityAbility : undefined
  function shortLabel(a: Action) {
    if (a.pickPurpose === 'jackOut' && a.answer != null) return a.answer ? 'Jack out' : 'Continue run'
    if (a.accessSource && a.pickVerb) return a.pickVerb
    if (a.mode === 'decline') return pickCompletion(v, a)
    if (chosen && isCardPick(a) && a.card === chosen.uid) {
      const install = installIntent(v, a, editInstall)
      if (install) return install.label
      if (a.installCost != null) return 'Install · ' + a.installCost + '₡'
      return pickVerb(v, a) ?? 'Choose this card'
    }
    if (a.kind === 'credit' && a.label === 'Gain 1 credit') return '+1 credit'
    if (a.kind === 'draw' && /^Draw \d+ cards?$/.test(a.label)) return a.label.replace(/ cards?$/, '')
    if (!chosen && v.phase === 'access' && v.focus?.id && a.access === 'steal')
      return a.label.replace(' ' + title(v.focus), a.creditCost ? '' : ' agenda')
    if (a.kind === 'expend' && chosen?.uid === a.card)
      return 'Reveal and trash · 1 click · ' + (a.creditCost ?? 1) + '₡'
    if (a.kind === 'trash-resource' && a.card === chosen?.uid)
      return resourceTrashLabel(a)
    if (
      chosen?.id &&
      chosen.id === a.id &&
      ['play', 'score', 'rez', 'advance'].includes(a.kind)
    )
      return a.label.replace(' ' + title(chosen), '')
  }
  return (a: Action) => {
    if (singleIdentity && a.kind === 'ability' && a.card === owner.identity.uid) {
      const effect = identityMove(singleIdentity, a)
      const label = chosen ? effect : identityName(title(owner.identity)) + ' · ' + effect
      return { label, spoken: label }
    }
    const short = shortLabel(a)
    const source = !chosen && a.id && ['ability', 'dynamic-ability'].includes(a.kind) &&
      !a.label.includes(cards[a.id].title) ? cards[a.id].title : undefined
    const move = a.dynamic === 'auto-pump-and-break' ? fullBreakLabel(a) : short ?? decisionLabel(v, a)
    const clicks = a.kind === 'play' && a.clickCost && a.clickCost > 1 ? a.clickCost + ' clicks' : undefined
    const label = a.emptyPurge
      ? a.clickCost ? 'Purge 0 virus counters · ' + a.clickCost + '\u00a0clicks' : 'Purge 0'
      : [source, move, notes.get(a), clicks].filter(Boolean).join(' · ')
    const spoken = a.accessSource ? [a.label, notes.get(a)].filter(Boolean).join(' · ')
      : (a.kind === 'expend' || a.answer !== undefined) && short ? short : a.kind === 'trash-resource' && chosen && a.card === chosen.uid
      ? resourceTrashLabel(a, chosen)
      : short && !notes.has(a) && a.mode !== 'decline'
        ? [isCardPick(a) ? short : undefined, a.label, clicks].filter(Boolean).join(' · ')
        : label
    return { label, spoken }
  }
}
