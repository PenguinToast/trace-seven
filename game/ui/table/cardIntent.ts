import type { Action, BreakQuote, Face, View } from '../../types.ts'
import { text } from '../symbols.ts'
import { abilityLabel, corpShortcut, isCardPick } from './board.ts'
import { isTrashPick, pickVerb } from './choiceLabels.ts'
import { installIntent } from './installIntent.ts'
import { breakPrice, cardActionLabel, fullBreakLabel, priceLabel, resourceTrashLabel } from './presentation.ts'

type Context = {
  quick: boolean
  taught?: Action
  destination?: Action
  editInstall?: boolean
  inHand?: boolean
  fromPile?: boolean
  scored?: boolean
  picked?: number
  sources?: readonly (Action & { breakQuote: BreakQuote })[]
}

type Intent = {
  action?: Action
  badge?: string
  note: string
  dialog?: boolean
  alternatives?: boolean
  partial?: boolean
  trash?: boolean
  clicks?: number
}

const modeVerbs: Record<string, string> = {
  'jack-out': 'Jack out', 'remove-tag': '−1 tag',
  gain: 'Credits', draw: 'Draw', charge: 'Charge', weaken: 'Weaken', install: 'Install',
}

// An install can appear once per legal server. It's still one way to use
// this card. Never merge separate abilities, even if their verbs coincide.
function menuIntent(plays: readonly Action[], scored?: boolean): Intent {
  const choices = plays.filter(a => !(a.kind === 'play' && a.server)).map(a => {
    switch (a.kind) {
      case 'advance': return { verb: 'Advance', rank: 1, label: cardActionLabel(a) }
      case 'score': return { verb: 'Score', rank: 0, label: 'Score' }
      case 'rez': return { verb: 'Rez', label: cardActionLabel(a) }
      case 'expend': return { verb: 'Expend', label: a.label }
      case 'play': return { verb: cardActionLabel(a), label: a.label }
      case 'ability':
      case 'dynamic-ability': {
        const verb = a.pickVerb ?? modeVerbs[a.abilityMode ?? '']
        if (verb) return { verb, label: a.label }
        // A cost like “Pay” or “Spend” alone doesn't describe an ability.
        const short = abilityLabel(a)
        const named = scored || ['Run', 'Draw', 'Gain', 'Install', 'Host', 'Tag', 'Break'].includes(short.split(' ')[0])
        return { verb: named ? short : 'Ability', label: a.label }
      }
      default: return { verb: 'Review', label: a.label }
    }
  })
  if (choices.length < plays.length) choices.unshift({ verb: 'Install', label: 'Choose a server to install' })
  choices.sort((a, b) => (a.rank ?? 2) - (b.rank ?? 2))
  const count = choices.length
  const named = count === 1 || (count === 2 && !scored && choices[0].verb !== choices[1].verb)
  return {
    badge: named ? choices.map(c => c.verb).join(' / ') : count + ' plays',
    note: count > 2 ? 'Show ' + count + ' plays' : 'Review · ' + text(choices.map(c => c.label).join(' / ')),
  }
}

// The badge, preview, keyboard label and click handler share one decision.
// No action means open the card panel. A dialog action opens install review.
export function cardIntent(v: View, f: Face, plays: readonly Action[], ctx: Context): Intent | undefined {
  const { quick, taught, destination, picked, sources, scored } = ctx
  if (destination) {
    const install = installIntent(v, destination)
    return { action: destination, dialog: install?.dialog, note: install?.hint ?? text(destination.label) }
  }
  if (!plays.length) return
  if (v.phase === 'access') return menuIntent(plays, scored)

  // A lesson can hide alternatives. Preserve the ordinary path to its move.
  const normal = taught ? v.actions.filter(a => a.card === f.uid && !a.secondary) : plays
  const only = normal.length === 1 ? plays[0] : undefined
  if (only && isCardPick(only)) {
    const install = installIntent(v, only, ctx.editInstall)
    const badge = install?.label ?? (only.installCost != null ? 'Install ' + only.installCost + '₡'
      : pickVerb(v, only) ?? 'Select')
    const dialog = install?.dialog || !!only.replaces?.length
    const note = install?.hint ?? text((dialog ? 'Review replacement' : badge) + ' · ' + (v.prompt || only.label))
    return { action: only, badge, dialog, note, trash: isTrashPick(v, only) }
  }

  function shortcut(a: Action, badge: string, note: string, options: Partial<Intent> = {}): Intent {
    const dialog = !!a.replaces?.length
    return {
      ...options, badge, action: quick ? a : undefined, dialog: quick && dialog,
      note: (quick && !dialog ? '' : 'Review · ') + text(note),
    }
  }

  if (only?.trigger) return shortcut(only, 'Resolve', 'Resolve next · ' + (only.triggerText ?? only.label))

  // Selected subroutines take precedence. Never fall through to Break all.
  if (picked && sources) {
    const matching = sources.filter(a => a.card === f.uid)
    const badge = 'Break ' + picked
    if (matching.length > 1) return { badge, note: 'Choose how to break the selected subroutines' }
    if (matching.length === 1) {
      const a = matching[0]
      const price = breakPrice(a.breakQuote, picked)
      return shortcut(a, badge + ' · ' + price, badge + ' · ' + price + ' · Selected subroutines only',
        { partial: true, trash: price === 'Trash', alternatives: quick })
    }
  }
  const full = plays.filter(a => a.dynamic === 'auto-pump-and-break')
  if (!picked && quick && full.length === 1) {
    const ice = v.servers.find(s => s.id === v.run?.server)?.ice.find(t => t.uid === v.run?.ice)
    const label = fullBreakLabel(full[0])
    const badge = ice?.subs?.length === 1 ? ('Break ' + priceLabel(full[0])).trim() : label
    const manual = !taught && plays.some(a => (a.breakQuote?.eligible.length ?? 0) > 1)
    return shortcut(full[0], badge, label + (manual ? ' · Select individual subroutines in the encounter panel' : ''),
      { alternatives: plays.length > 1 || manual })
  }
  if (full.length) return { badge: 'Break', note: 'Review break options' }

  const corp = corpShortcut(normal)
  if (corp && plays.includes(corp) && (quick || only)) {
    const alternatives = plays.length > 1
    return shortcut(corp, cardActionLabel(corp), alternatives ? 'Advance facedown · Inspect for Rez' : corp.label,
      { alternatives })
  }
  if (only?.kind === 'trash-resource') return {
    badge: cardActionLabel(only), trash: true, note: text(resourceTrashLabel(only, f)) + ' · Review before paying',
  }
  if (only?.kind === 'play' && !only.server && (ctx.inHand || ctx.fromPile)) {
    const clicks = only.clickCost
    return shortcut(only, cardActionLabel(only), only.label + (clicks && clicks > 1 ? ' · ' + clicks + ' clicks' : ''),
      { clicks: clicks && clicks > 1 ? clicks : undefined })
  }
  if (only?.kind === 'ability') {
    // Scored abilities without counters can forfeit or return the agenda.
    if (scored && f.counters?.agenda) return shortcut(only, abilityLabel(only), only.label + ' · Spend 1 agenda counter')
    // A lesson can hide competing abilities. Check this copy's complete
    // menu, including secondary actions, before spending a click.
    if (!scored && only.singleClick && v.phase === 'action' && only.card === f.uid && !only.secondary &&
        !v.actions.some(a => a !== only && a.card === only.card))
      return shortcut(only, abilityLabel(only), only.label.replace(/^Spend 1 click to /, '') + ' · 1 click', { clicks: 1 })
  }
  return menuIntent(plays, scored)
}
