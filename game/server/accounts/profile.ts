import { validCollection } from '../../heist/model.ts'
import { cards, knownFormat, type Deck } from '../../catalog.ts'
import {
  compactDeckPrefs, readDeckPrefs, validDeckPrefs, validLabelColors, validOrganization, type DeckPreferences,
} from '../../deckOrganization.ts'
import { validChoice } from '../../ruleChoice.ts'
import { grantStyles, validCardStyles } from '../../cardStyles.ts'
import { validPrintings } from '../../poolPrintings.ts'
import { eligibleAnimations } from '../../achievements.ts'
import { animatedCards, isCardAnimations } from '../../cardAnimations.ts'
import { isCardBack } from '../../protocol.ts'
import { isBanner, isPlaymat, isPortrait } from '../../appearance.ts'
import { isGameTipId, seenTips } from '../../gameTips.ts'
import { chapterCount } from '../../story/index.ts'
import { isRecord, plain, type Fields } from '../validation.ts'
import { AccountError, maxSaveBytes, saveTooLarge, tokenOK } from './input.ts'

const only = (x: Fields, fields: string[]) => Object.keys(x).every((k) => fields.includes(k))

// A draft can be incomplete. The match server separately validates playable decks.
function validDraft(deck: unknown) {
  return (
    isRecord(deck) &&
    only(deck, ['name', 'plan', 'identity', 'side', 'format', 'cards']) &&
    plain(deck.name, 256) &&
    (deck.plan === undefined || plain(deck.plan, 8192, true)) &&
    typeof deck.format === 'string' &&
    knownFormat(deck.format) &&
    (deck.side === 'corp' || deck.side === 'runner') &&
    typeof deck.identity === 'string' &&
    cards[deck.identity]?.type === 'identity' &&
    cards[deck.identity].side === deck.side &&
    isRecord(deck.cards) &&
    Object.entries(deck.cards).every(([id, n]) =>
      Object.hasOwn(cards, id) && typeof n === 'number' && Number.isInteger(n) && n >= 0 && n <= 99,
    )
  )
}

function validFlags(flags: unknown) {
  return (
    isRecord(flags) &&
    Object.keys(flags).length <= 128 &&
    Object.entries(flags).every(([key, value]) =>
      /^[\w-]{1,64}$/.test(key) && !Object.hasOwn(Object.prototype, key) && plain(value, 1024),
    )
  )
}

function validCampaign(c: unknown) {
  return (
    isRecord(c) &&
    only(c, ['edition', 'id', 'number', 'line', 'phase', 'flags', 'outcomes']) &&
    plain(c.id, 128) &&
    (c.edition === undefined || plain(c.edition, 128)) &&
    typeof c.number === 'number' &&
    Number.isInteger(c.number) &&
    c.number >= 1 &&
    c.number <= chapterCount &&
    typeof c.line === 'number' &&
    Number.isSafeInteger(c.line) &&
    c.line >= 0 &&
    typeof c.phase === 'string' &&
    ['opening', 'brief', 'closing', 'choice', 'response', 'end'].includes(c.phase) &&
    validFlags(c.flags) &&
    (c.outcomes === undefined || validFlags(c.outcomes))
  )
}

// Omission by an older client preserves the account's existing choice.
export function replayPreference(data: unknown, saved: boolean | null = null) {
  if (!isRecord(data) || data.autoShareReplay === undefined) return saved
  if (typeof data.autoShareReplay !== 'boolean') throw new AccountError(400, 'Invalid replay sharing preference.')
  return data.autoShareReplay
}

function encode(data: Fields) {
  const json = JSON.stringify(data)
  if (Buffer.byteLength(json) > maxSaveBytes) throw new AccountError(413, saveTooLarge)
  return json
}

// Under the account lock, append only the requested ID to the latest
// profile. No client copy of decks, preferences or progress is needed.
export function claimProfileTip(id: unknown, saved: string) {
  if (!isGameTipId(id)) throw new AccountError(400, 'Unknown tip.')
  const profile = JSON.parse(saved)
  const tips: string[] = profile.seenTips ?? []
  if (tips.includes(id)) return saved
  delete profile.tipMatches
  return encode({ ...profile, seenTips: [...tips, id].sort() })
}

// After migration an old tab may still send label names. Keep the ID
// catalog and prune deleted decks against the submitted library instead.
function privateDeckPrefs(data: Fields, old: DeckPreferences, saved?: Record<string, Deck>) {
  const { deckPrefs = old.deckPrefs } = data
  if (deckPrefs !== undefined) {
    if (!validDeckPrefs(deckPrefs)) throw new AccountError(400, 'Invalid deck library.')
    // An explicit deletion must survive stale writes, even if a client
    // still has memberships for the deleted label in its local snapshot.
    if (data.deckPrefs !== undefined && old.deckPrefs?.deleted?.length) {
      const deleted = new Set(deckPrefs.deleted)
      for (const id of old.deckPrefs.deleted) deleted.add(id)
      if (deleted.size > (deckPrefs.deleted?.length ?? 0)) {
        const merged = compactDeckPrefs({ ...deckPrefs, deleted: [...deleted] }, saved)
        if (!validDeckPrefs(merged)) throw new AccountError(400, 'Invalid deck library.')
        return merged
      }
    }
    return compactDeckPrefs(deckPrefs, saved)
  }
  const { deckOrganization = old.deckOrganization, deckLabelColors = old.deckLabelColors } = data
  if ((deckOrganization !== undefined && !validOrganization(deckOrganization)) ||
      (deckLabelColors !== undefined && !validLabelColors(deckLabelColors)))
    throw new AccountError(400, 'Invalid deck library.')
  const migrated = readDeckPrefs({ deckOrganization, deckLabelColors })
  return migrated && compactDeckPrefs(migrated, saved)
}

// Serialize only client-owned fields safe to render on a second device.
export function serializeProfile(data: unknown, previous?: string, rewards: string[] = [], claimingGuest = false) {
  if (!isRecord(data)) throw new AccountError(400, 'Missing save data.')
  // Older tabs can omit cosmetics when saving a deck. Resetting a
  // design is explicit (Classic for backs, an empty map for animations).
  const old = previous ? JSON.parse(previous) : {}
  const { deckChoice = old.deckChoice, skirmishChoice = old.skirmishChoice } = data
  if ((deckChoice !== undefined && !validChoice(deckChoice, 'deck')) ||
      (skirmishChoice != null && !validChoice(skirmishChoice, 'skirmish')))
    throw new AccountError(400, 'Choose a known format.')
  const { custom, campaign, cardBack = old.cardBack, heist = old.heist, cardStyles = old.cardStyles } = data
  const { printings = old.printings } = data
  if (printings !== undefined && !validPrintings(printings))
    throw new AccountError(400, 'Unknown profile artwork.')
  let { cardAnimations = old.cardAnimations } = data
  const { portrait = old.portrait, banner = old.banner, playmat = old.playmat } = data
  if ((portrait !== undefined && !isPortrait(portrait)) ||
      (banner !== undefined && !isBanner(banner)) ||
      (playmat !== undefined && !isPlaymat(playmat)))
    throw new AccountError(400, 'Unknown profile artwork.')
  if (heist !== undefined && !validCollection(heist))
    throw new AccountError(400, 'Invalid heist progress.')
  if (cardBack !== undefined && !isCardBack(cardBack))
    throw new AccountError(400, 'Unknown card back.')
  if (cardAnimations !== undefined && !isCardAnimations(cardAnimations))
    throw new AccountError(400, 'Unknown card animation.')
  if (cardAnimations) {
    const allowed = eligibleAnimations(cardAnimations, rewards)
    // Guest storage may predate unlocks. On a later save, tolerate a
    // pre-existing choice only while it remains unchanged.
    if (previous === undefined) cardAnimations = allowed
    else for (const id of animatedCards) {
      const design = cardAnimations[id]
      if (design && !allowed[id] && old.cardAnimations?.[id] !== design)
        throw new AccountError(400, 'Card animation locked.')
    }
  }
  if (cardStyles !== undefined && !validCardStyles(cardStyles))
    throw new AccountError(400, 'Invalid card styles.')
  if (custom !== undefined) {
    if (!isRecord(custom) || Object.keys(custom).length > 500)
      throw new AccountError(400, 'Invalid deck library.')
    for (const [id, deck] of Object.entries(custom)) {
      if (!tokenOK(id) || !validDraft(deck))
        throw new AccountError(400, 'A saved deck has invalid cards or format.')
    }
  }
  const deckPrefs = privateDeckPrefs(data, old, custom as Record<string, Deck> | undefined)
  if (campaign !== undefined && !validCampaign(campaign))
    throw new AccountError(400, 'Invalid campaign progress.')
  // A player can restore the original printing without losing the right to
  // equip any style they already earned on another device.
  const savedStyles = validCardStyles(old.cardStyles) ? old.cardStyles.unlocked : []
  // Legacy guest printings lived only in browser storage. Import them
  // once on signup. They never grant an animation or a server achievement.
  if (!claimingGuest && cardStyles?.unlocked.some((id: string) => !rewards.includes(id) && !savedStyles.includes(id)))
    throw new AccountError(400, 'Invalid card styles.')
  const owned = cardStyles && grantStyles(cardStyles, savedStyles)
  // Keep IDs saved by a newer server even if this release doesn't know them.
  const tips = [...new Set([...(old.seenTips ?? []), ...seenTips(data.seenTips)])].sort()
  return encode({ custom, campaign, cardBack, cardAnimations, portrait, banner, playmat, heist, cardStyles: owned,
    printings, deckChoice, skirmishChoice, deckPrefs,
    ...(tips.length && { seenTips: tips }) })
}
