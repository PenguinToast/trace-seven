import { decisionPrompt } from './prompts.ts'
import { runIce } from '../../decisionLabels.ts'
import { english, joinMessages, msg, named, type Message } from '../../engine/messages.ts'
import { termsOffer, type BoardPrice } from '../../engine/actionTerms.ts'
import { titleMessage } from '../cards/names.ts'
import type { Action, BreakQuote, Face, View } from '../../types.ts'
import { text } from '../symbols.ts'
import { abilityMessage, corpShortcut, isMovementDecision, isCardPick } from './board.ts'
import { isTrashPick, pickVerbMessage, priorityCardLabel } from './choiceLabels.ts'
import { hostInstall, installIntent, optionalProgramReview, optionalServerReview, pickIntent } from './installIntent.ts'
import { installHostUid } from '../../engine/installLocation.ts'
import { breakPrice, cardActionMessage, fullBreakPrice, priceLabel } from './presentation.ts'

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
  noteMessage: Message
  badgeMessage?: Message
  dialog?: boolean
  alternatives?: boolean
  partial?: boolean
  trash?: boolean
  boardPrice?: BoardPrice
  clicks?: number
}

const actionMessage = (a: Action) => a.terms && (a.kind === 'ability' || a.kind === 'expend' || a.dynamic === 'discard-action')
  ? termsOffer(a.terms).labelMessage : a.labelMessage ?? msg('@legacy', a.label)
function describe(noteMessage: Message) {
  return { note: text(english(noteMessage)), noteMessage }
}

// An install can appear once per legal server. It's still one way to use
// this card. Never merge separate abilities, even if their verbs coincide.
function menuIntent(plays: readonly Action[], scored?: boolean, priority?: View): Intent {
  const choices = plays.filter(a => !(a.kind === 'play' && a.server)).map(a => {
    const message = priority ? priorityCardLabel(priority, a) : actionMessage(a)
    if (priority && a.earlyAnswer) return { verb: pickVerbMessage(priority, a) ?? msg('Select'), message }
    switch (a.kind) {
      case 'advance': return { verb: msg('Advance'), rank: 1, message }
      case 'score': return { verb: msg('Score'), rank: 0, message: msg('Score') }
      case 'rez': return { verb: msg('Rez'), message }
      case 'expend': return { verb: msg('Expend'), message }
      case 'play': return { verb: cardActionMessage(a), message }
      case 'ability':
      case 'dynamic-ability': return { verb: abilityMessage(a), message }
      default: return { verb: msg('Review'), message }
    }
  })
  if (choices.length < plays.length) choices.unshift({ verb: msg('Install'),
    message: plays.some(a => installHostUid(a.server)) ? msg('Choose a highlighted server or host') : msg('Choose a server to install') })
  choices.sort((a, b) => (a.rank ?? 2) - (b.rank ?? 2))
  const count = choices.length
  const distinct = count === 1 || (count === 2 && !scored && english(choices[0].verb) !== english(choices[1].verb))
  const badgeMessage = distinct ? joinMessages(choices.map(c => c.verb), ' / ') : msg('{0} plays', count)
  return {
    badge: english(badgeMessage), badgeMessage,
    ...describe(count > 2 ? msg('Show {0} plays', count)
      : joinMessages([msg('Review'), joinMessages(choices.map(c => c.message), ' / ')])),
  }
}

// A sole legal option may still trash a card or expose a hand. Only the
// printed ability can opt in, and a lesson cannot hide competing modes.
export function quickAbility(v: View, a: Action, target: 'card' | 'ability' = 'card') {
  if (!a.quickAbility || a.kind !== 'ability' || !a.card || a.playWarning || a.breakQuote || a.runTargets?.length === 0 ||
      (!v.window && v.phase !== 'action' && !isMovementDecision(v)) || !v.actions.includes(a)) return
  // A card tap and a buffered repeat need an unambiguous play. An
  // explicitly labelled setup button can stay when a break unlocks.
  if (target === 'ability' && v.window === 'encounter-ice' && a.quickAbility.repeat &&
      v.actions.some(o => o.card === a.card && (o.breakQuote || o.dynamic === 'auto-pump-and-break')))
    return a.quickAbility
  if (a.secondary || v.actions.some(o => o.card === a.card && o !== a)) return
  return a.quickAbility
}

// The badge, preview, keyboard label and click handler share one decision.
// No action means open the card panel. A dialog action opens install review.
export function cardIntent(v: View, f: Face, plays: readonly Action[], ctx: Context): Intent | undefined {
  const { quick, taught, destination, picked, sources, scored } = ctx
  if (destination) {
    const host = hostInstall(v, destination)
    if (host) return { action: destination, badge: host.label, badgeMessage: host.labelMessage,
      note: host.hint, noteMessage: host.hintMessage }
    const install = installIntent(v, destination)
    return { action: destination, dialog: install?.dialog, ...(install ? { note: install.hint, noteMessage: install.hintMessage } : describe(actionMessage(destination))) }
  }
  if (!plays.length) return
  if (v.phase === 'access') return menuIntent(plays, scored)

  // A lesson can hide alternatives. Preserve the ordinary path to its move.
  const normal = taught ? v.actions.filter(a => a.card === f.uid && !a.secondary) : plays
  const only = normal.length === 1 ? plays[0] : undefined
  if (!only && normal.some(a => a.earlyAnswer && isCardPick(a))) return menuIntent(plays, scored, v)
  if (only && isCardPick(only)) {
    const { install, move, dialog } = pickIntent(v, only, ctx.editInstall)
    const badgeMessage = move ?? msg('Select')
    // Unseen access targets share a card back. The projected option gives
    // each one a public location for the preview and accessible name.
    const prompt = only.pickPurpose === 'access' && !f.id && !only.id ? actionMessage(only)
      : decisionPrompt(v) ?? actionMessage(only)
    const note = install ? { note: install.hint, noteMessage: install.hintMessage }
      : describe(joinMessages([dialog ? msg('Review replacement') : badgeMessage, prompt]))
    // Keep an expiring boost on Inspect even when the tile picks a target.
    const alternatives = (!taught && !ctx.editInstall && (optionalProgramReview(v, only) || optionalServerReview(only))) ||
      (only.earlyAnswer && v.actions.some(a => a.card === f.uid && a.secondary))
    return { action: only, badge: english(badgeMessage), badgeMessage, dialog, ...note,
      ...(alternatives && { alternatives }), trash: isTrashPick(v, only) }
  }

  function shortcut(a: Action, badgeMessage: Message, note: Message, options: Partial<Intent> = {}): Intent {
    const dialog = !!a.replaces?.length
    return {
      ...options, badge: english(badgeMessage), badgeMessage, action: quick ? a : undefined, dialog: quick && dialog,
      ...describe(quick && !dialog ? note : joinMessages([msg('Review'), note])),
    }
  }

  if (only?.trigger) return shortcut(only, msg('Resolve'), joinMessages([msg('Resolve next'), only.triggerMessage ?? actionMessage(only)]))

  // Selected subroutines take precedence. Never fall through to Break all.
  if (picked && sources) {
    const options = sources.filter(a => a.card === f.uid)
    // A power counter is the only automatic payment on Revolver. The
    // separate trash button always names its cost in the encounter panel.
    const paid = options.find(a => a.breakQuote.breakCounter)
    const matching = paid ? [paid] : options
    const badge = msg('Break {0}', picked)
    if (matching.length > 1) return {
      badge: english(badge), badgeMessage: badge, ...describe(msg('Choose how to break the selected subroutines')),
    }
    if (matching.length === 1) {
      const a = matching[0]
      const cost = breakPrice(a.breakQuote, picked)
      if (a.gripBreak || a.abilityMode === 'trash' || cost.key === 'Trash')
        return { badgeMessage: badge, ...describe(msg('Review break options')), trash: true }
      return shortcut(a, joinMessages([badge, cost]), msg('{0} · {1} · Selected subroutines only', badge, cost),
        { partial: true, trash: cost.key === 'Trash', alternatives: quick })
    }
  }
  const full = plays.filter(a => a.dynamic === 'auto-pump-and-break')
  if (!picked && quick && full.length === 1) {
    const ice = runIce(v)
    const manual = !taught && plays.some(a => (a.breakQuote?.eligible.length ?? 0) > 1)
    const price = fullBreakPrice(full[0])
    const base = price ? joinMessages([msg('Break all'), price]) : msg('Break all')
    const note = manual ? joinMessages([base, msg('· Select individual subroutines in the encounter panel')], ' ') : base
    const badge = ice?.subs?.length === 1 ? price ? msg('Break {0}', price) : msg('Break') : base
    return shortcut(full[0], badge, note, { alternatives: plays.length > 1 || manual })
  }
  if (full.length) return { badge: 'Break', badgeMessage: msg('Break'), ...describe(msg('Review break options')) }

  const corp = corpShortcut(normal, f)
  if (corp && plays.includes(corp) && (quick || only)) {
    const alternatives = plays.length > 1
    const note = alternatives && corp.kind === 'advance' ? msg('Advance facedown · Inspect for Rez') : actionMessage(corp)
    return shortcut(corp, cardActionMessage(corp), note, { alternatives })
  }
  if (only?.kind === 'trash-resource') return {
    badge: english(cardActionMessage(only)), badgeMessage: cardActionMessage(only), trash: true, ...describe(msg('{0} · Review before paying', joinMessages([
      msg('Trash {0}', titleMessage(f)), named('{n} click', { n: 1 }), msg('{0}', priceLabel(only)),
    ]))),
  }
  if (only?.kind === 'play' && !only.server && (ctx.inHand || ctx.fromPile)) {
    const clicks = only.clickCost
    const review = only.programInstall && installIntent(v, only)
    const note = clicks && clicks > 1 ? joinMessages([actionMessage(only), named('{n} clicks', { n: clicks })]) : actionMessage(only)
    const move = shortcut(only, review ? msg('Review…') : cardActionMessage(only),
      review ? joinMessages([note, msg('Choose programs to trash')]) : note,
      { clicks: clicks && clicks > 1 ? clicks : undefined, alternatives: !taught && optionalProgramReview(v, only) })
    return review ? { ...move, dialog: quick } : move
  }
  if (only?.kind === 'ability') {
    const direct = !taught && !picked && quickAbility(v, only)
    // Some encounter abilities quote a counter directly. Normalize their
    // badges and plain clicks here, without changing shortcut eligibility.
    const boardPrice = only.terms?.boardPrice ?? (direct && direct.spend
      ? { counter: direct.spend, clicks: only.clickCost }
      : only.singleClick ? { clicks: 1 } : undefined)
    if (direct) return shortcut(only, abilityMessage(only), actionMessage(only), {
      boardPrice, clicks: only.clickCost,
    })
    // Scored abilities without counters can forfeit or return the agenda.
    if (scored && f.counters?.agenda) return shortcut(only, abilityMessage(only), actionMessage(only))
    // A lesson can hide competing abilities. Check this copy's complete
    // menu, including secondary actions, before spending a click.
    if (!scored && only.singleClick && v.phase === 'action' && only.card === f.uid && !only.secondary &&
        !v.actions.some(a => a !== only && a.card === only.card))
      return shortcut(only, abilityMessage(only), actionMessage(only), { boardPrice })
  }
  return menuIntent(plays, scored)
}
