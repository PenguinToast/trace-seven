import { decisionPrompt } from './prompts.ts'
import type { DisplayText, LocalizedTitle } from '../i18n/slots.ts'
import type { Language } from '../i18n/translator.ts'
import { catalogKey, english, joinMessages, msg, serverName, type Message } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import { rigCopies } from '../../decisionLabels.ts'
import type { Action, Face, View } from '../../types.ts'
import { canonicalSpelling, titleMessage } from '../cards/names.ts'
import { cardStats } from '../cards/cardStats.ts'
import { actionCaption } from './actionCaptions.ts'
import { extraPile, extraPiles } from './piles.ts'

export { rigCopies }

type Spot = { face: Face; zone: string; zoneMessage: Message; onBoard: boolean; copy?: number }

export function zoneLabel(spot: Spot | undefined, language?: Language) {
  if (!spot) return ''
  return language && language.locale !== 'en' ? language.translate(spot.zoneMessage) : spot.zone
}

// The active reaction can be an identity even when the focused card is
// its target (for example, Nuvem looking at the top of R&D). An ordering
// menu can instead have a suspended parent. It has no single active source.
export function identityChoice(v: View) {
  if (v.phase !== 'choice' || !decisionPrompt(v) || v.reaction?.ordering || v.funding || v.traceBid || v.psiBid || v.incomingDamage) return
  const id = v.reaction?.source ?? v.focus?.id
  if (!id) return
  const card = cards[id]
  if (card?.type !== 'identity') return
  const source = v[card.side].identity
  if (source.id === id) return source
}

// A nested play can leave more than one operation resolving. Only use the
// pile as context when it identifies a single, already visible card.
export function resolvingCard(v: View) {
  const resolving = v[v.side].other.filter(f => f.otherZone === 'resolving')
  return resolving.length === 1 && resolving[0].id ? resolving[0] : undefined
}

// A mixed choice may also offer revealing a card already in Archives.
export function isTrashPick(v: View, a: Action) {
  return a.pickPurpose === 'replace' || (a.pickPurpose === 'trash' &&
    !v.corp.discard.some(f => f.uid === a.card) && !v.runner.discard.some(f => f.uid === a.card))
}

// Some purposes cover several outcomes (e.g. recovery to hand or deck).
// Leave those to the effect prompt instead of guessing from a card name.
export function pickVerbMessage(v: View, a: Action) {
  if (a.pickVerb) {
    const verb = a.pickVerbMessage ?? msg(catalogKey(a.pickVerb))
    return a.pickGain == null ? verb : joinMessages([verb, msg('+{0}₡', a.pickGain)], ' ')
  }
  if (isTrashPick(v, a)) return msg('Trash')
  switch (a.pickPurpose) {
    case 'access': return msg('Access')
    case 'playOperation': return msg('Play')
    case 'install': return msg(a.id && cards[a.id]?.type === 'operation' ? 'Play' : 'Install')
    case 'markIce': return msg('Mark')
    case 'hostOnIce': return msg('Host here')
    case 'host': return msg('Host')
    case 'advance': return msg('Place here')
    case 'derez': return msg('Derez')
  }
}

export function pickVerb(v: View, a: Action) {
  const verb = pickVerbMessage(v, a)
  return verb && english(verb)
}

// On a card with competing plays the target's title alone doesn't say
// which effect it answers. Use the same labels in the preview and menu.
export function priorityCardOption(v: View, a: Action) {
  if (a.earlyAnswer && v.focus) {
    const verb = a.pickPurpose === 'advance' ? msg('Advance')
      : a.pickVerb ? a.pickVerbMessage ?? msg(catalogKey(a.pickVerb)) : pickVerbMessage(v, a) ?? msg('Choose this card')
    return { verb, detail: msg('For {0}', titleMessage(v.focus)), gain: a.pickGain == null ? undefined : msg('+{0}₡', a.pickGain) }
  }
  const caption = actionCaption(a, v)
  if (!caption) return { verb: a.labelMessage ?? msg('@legacy', a.label) }
  // Make removal explicit when the same card is also a target.
  const { verb, cost, detail } = caption
  if (a.terms?.cue === 'remove' && cost) return { verb: cost, detail: detail ? joinMessages([verb, detail]) : verb }
  return { verb, detail: cost && detail ? joinMessages([cost, detail]) : cost ?? detail }
}

export function priorityCardLabel(v: View, a: Action) {
  const { verb, gain, detail } = priorityCardOption(v, a)
  return joinMessages([verb, ...(gain ? [gain] : []), ...(detail ? [detail] : [])])
}

export function pickCompletion(v: View, a: Action) {
  if (a.mode !== 'decline') return
  if (a.pickPurpose === 'replace') return msg('Continue install')
  if (!a.defaultDecline) return
  if (v.pickGroup) return msg('{0} {1}', v.pickGroup.commitMessage ?? msg('@legacy', v.pickGroup.commit),
    v.pickProgress?.picked.length || msg('none'))
  if (v.pickProgress?.picked.length) return msg('Done')
}

// Use only the acting player's projection, including for the names of hosts.
export function cardLocations(v: View) {
  const locations = new Map<string, Spot>()
  const add = (face: Face, zoneMessage: Message, onBoard = false, copy?: number, zone = english(zoneMessage)) => {
    locations.set(face.uid, { face, zone, zoneMessage, onBoard, copy })
    if (face.hosted?.length) {
      const host = face.id && (canonicalSpelling(face) || canonicalSpelling(cards[face.id]))
      const detail = host ? msg('Hosted on {0}', titleMessage(face)) : msg('Hosted')
      for (const child of face.hosted)
        add(child, joinMessages([zoneMessage, detail]), false, undefined, zone + (host ? ' · on ' + host : ' · hosted'))
    }
  }
  for (const s of ['corp', 'runner'] as const) {
    const p = v[s]
    p.hand.forEach(f => add(f, msg(s === 'corp' ? 'HQ' : 'Grip'), s === v.side))
    p.discard.forEach(f => add(f, msg(s === 'corp' ? 'Archives' : 'Heap')))
    p.scored.forEach(f => add(f, msg(s === 'corp' ? 'Corp score area' : 'Runner score area')))
    p.other.forEach(f => add(f, msg(extraPiles[extraPile(f)].title)))
    add(p.identity, msg('Identity'))
  }
  const copies = rigCopies(v.rig)
  v.rig.forEach(f => {
    const copy = copies.get(f.uid)
    add(f, copy ? joinMessages([msg('Rig'), msg('#{0}', copy)]) : msg('Rig'), true, copy)
  })
  for (const s of v.servers) {
    const server = serverName(s.label)
    s.root.forEach((f, i) => add(f, msg('{0} · root {1}', server, i + 1), true))
    s.ice.forEach((f, i) => add(f, msg('{0} · ice {1}', server, i + 1), true))
  }
  return locations
}

// Number visible copies in board order, including empty ones. Numbering
// only cards that can pay now would change their labels as credits drain.
export function fundingMessage(v: View, uid: string, places = cardLocations(v)) {
  const spot = places.get(uid)
  if (!spot?.face.id) return
  const title = canonicalSpelling(spot.face) || canonicalSpelling(cards[spot.face.id])
  if (!title) return
  const name = titleMessage(spot.face)
  if (!spot.onBoard) return name
  if (spot.copy) return msg('{0} #{1}', name, spot.copy)
  const copies = [...places.values()].filter(other => other.onBoard && other.face.id === spot.face.id &&
    !v[v.side].hand.includes(other.face))
  if (copies.length < 2 || !copies.includes(spot)) return name
  return copies.some(other => other !== spot && other.zone === spot.zone)
    ? msg('{0} #{1}', name, copies.indexOf(spot) + 1) : joinMessages([name, spot.zoneMessage])
}

export function fundingName(v: View, uid: string, places = cardLocations(v), language?: Language) {
  const message = fundingMessage(v, uid, places)
  return message && (language?.translate ?? english)(message)
}

// Show why two otherwise similar sources can lead to different outcomes.
export function sourceDetails(v: View, face: Face, language?: Language) {
  const render = language?.translate ?? english
  const links = v.choices?.filter(c => c.card === face.uid)
    .map(c => render(titleMessage({ uid: c.source, id: c.id }))) ?? []
  const stats = cardStats(face, { language, hosted: true }).map(s => s.description)
  return [...links, ...stats].join(' · ')
}

// Only the deciding seat can see explicitly granted positions. Never
// infer them from the order in which a search offers eligible cards.
export function choiceLabels(v: View, actions: Action[], language?: Language) {
  const render = language?.translate ?? english
  const labels = new Map<Action, string>()
  const groups = new Map<string, Action[]>()
  for (const a of actions) {
    if (a.deckPosition) {
      labels.set(a, render(a.deckPosition === 1 ? msg('Currently on top') : msg('Currently #{0}', a.deckPosition)))
      continue
    }
    const label = language && a.labelMessage ? render(a.labelMessage) : a.label
    const group = groups.get(label)
    if (group) group.push(a)
    else groups.set(label, [a])
  }
  let locations: Map<string, Spot> | undefined
  for (const group of groups.values()) {
    if (group.length < 2) continue
    if (group.every(a => a.subIndex !== undefined)) {
      for (const a of group) labels.set(a, render(msg('Subroutine {0}', a.subIndex! + 1)))
      continue
    }
    const details = group.map(a => {
      const uid = a.card ?? a.accessUid
      const spot = uid && (locations ??= cardLocations(v)).get(uid)
      if (!spot) return ''
      if (a.accessUid) {
        const copy = spot.copy ? '#' + spot.copy : zoneLabel(spot, language)
        return [copy, sourceDetails(v, spot.face, language)].filter(Boolean).join(' · ')
      }
      const stats = cardStats(spot.face, { language }).map(s => s.description)
      return [zoneLabel(spot, language), ...stats].join(' · ')
    })
    group.forEach((a, i) => {
      const detail = details[i]
      // Number the offered options, never positions in a hidden pile.
      const suffix = !detail || details.indexOf(detail) !== details.lastIndexOf(detail) ? render(msg('Option {0}', i + 1)) : ''
      labels.set(a, [detail, suffix].filter(Boolean).join(' · '))
    })
  }
  return labels
}

type PickedCard = { name: LocalizedTitle; id: string } | { name: DisplayText; id?: undefined }

export function pickedCards(v: View, language: Language): PickedCard[] {
  const progress = v.pickProgress
  const prints = progress?.orderedPrints
  if (prints) return prints.map(id => ({ id, name: language.title({ id }) }))
  if (!progress?.picked.length) return []
  const places = cardLocations(v)
  return progress.picked.map(uid => {
    const spot = places.get(uid)
    const id = spot?.face.id
    return id && spot ? { id, name: language.title(spot.face) }
      : { name: spot ? language.translate(spot.zoneMessage) : language.t('Facedown') }
  })
}
