import { validCollection } from '../../heist/model.ts'
import { cards, formats } from '../../catalog.ts'
import { grantStyles, validCardStyles } from '../../cardStyles.ts'
import { isCardAnimations } from '../../cardAnimations.ts'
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
    Object.hasOwn(formats, deck.format) &&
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

// Serialize only client-owned fields safe to render on a second device.
export function serializeProfile(data: unknown, previous?: string) {
  if (!isRecord(data)) throw new AccountError(400, 'Missing save data.')
  // Older tabs can omit cosmetics when saving a deck. Resetting a
  // design is explicit (Classic for backs, an empty map for animations).
  const old = previous ? JSON.parse(previous) : {}
  const { custom, campaign, cardBack = old.cardBack, heist = old.heist, cardStyles = old.cardStyles } = data
  const { cardAnimations = old.cardAnimations, portrait = old.portrait, banner = old.banner, playmat = old.playmat } = data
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
  if (campaign !== undefined && !validCampaign(campaign))
    throw new AccountError(400, 'Invalid campaign progress.')
  // A player can restore the original printing without losing the right to
  // equip any style they already earned on another device.
  const owned = cardStyles && validCardStyles(old.cardStyles) ? grantStyles(cardStyles, old.cardStyles.unlocked) : cardStyles
  // Keep IDs saved by a newer server even if this release doesn't know them.
  const tips = [...new Set([...(old.seenTips ?? []), ...seenTips(data.seenTips)])].sort()
  return encode({ custom, campaign, cardBack, cardAnimations, portrait, banner, playmat, heist, cardStyles: owned,
    ...(tips.length && { seenTips: tips }) })
}
