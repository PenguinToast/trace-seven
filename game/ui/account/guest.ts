import { campaignKey, guestDeckPreferences, guestHeist, guestCardBack, guestCardAnimations, guestCardStyles, guestPlaymat, guestPrintings, guestTips, type Session } from '../profile.ts'
import { accountStorageKey, guestToken, local, sameJson, stored, tab, uid } from '../storage.ts'
import type { Save } from '../campaign/save.ts'
import type { Library } from '../deckPicker.tsx'
import { guestChoices } from '../useRuleChoices.ts'
import { opponentPaceKey, savedOpponentSteps } from '../pacePreference.ts'

export function guestSignup(save?: Save) {
  const heist = guestHeist(), cardStyles = guestCardStyles(), seenTips = guestTips()
  const playmat = guestPlaymat(), cardAnimations = guestCardAnimations(), printings = guestPrintings()
  const { deckChoice, skirmishChoice } = guestChoices()
  const soloSteps = savedOpponentSteps(null, 'solo')
  const deckSnapshot = local.get('deckPrefs')
  const custom = stored<Library>('custom', {})
  const deckPrefs = guestDeckPreferences(custom)
  return {
    token: guestToken(),
    data: { ...(deckChoice && { deckChoice }), ...(skirmishChoice !== undefined && { skirmishChoice }),
      ...(soloSteps !== undefined && { soloSteps }),
      ...(heist && { heist }), custom, campaign: stored(campaignKey, save),
      ...(deckPrefs && { deckPrefs }),
      ...(printings && { printings }),
      ...(cardAnimations && { cardAnimations }), cardBack: guestCardBack(), ...(playmat && { playmat }), ...(cardStyles && { cardStyles }), ...(seenTips.length && { seenTips }) },
    deckSnapshot, draft: local.get('draft'), legacyPace: local.get(opponentPaceKey(null, 'skirmish')),
    'chapter-loadout': local.get('chapter-loadout'),
    nickname: local.get('nickname'),
  }
}

// Only clear the state the server just claimed. Another tab may have edited
// the guest's deck, campaign or draft while the account was being created.
export function moveGuestSaves(account: Session, submitted?: ReturnType<typeof guestSignup>) {
  // Passwordless signup returns no recovery key. Only a signup request
  // carries a guest snapshot. A login must leave the guest saves alone.
  if (!submitted || !account.user) return
  const storageKey = accountStorageKey(account)
  const { token, data } = submitted
  let retainedGuestData = false
  function clear(key: string) {
    if (!local.set(key, null)) retainedGuestData = true
  }
  // A label added in another tab still needs its saved deck. Move the
  // two together, and leave both available if an older server ignored it.
  const custom = stored<Library>('custom', {})
  if (sameJson(custom, data.custom) && local.get('deckPrefs') === submitted.deckSnapshot) {
    if (data.deckPrefs && (!sameJson(account.data.deckPrefs, data.deckPrefs) || !sameJson(account.data.custom ?? {}, custom)))
      retainedGuestData = true
    else {
      clear('custom')
      if (data.deckPrefs) clear('deckPrefs')
    }
  }
  if (sameJson(stored(campaignKey, undefined), data.campaign)) clear(campaignKey)
  const preferences = guestChoices()
  for (const key of ['deckChoice', 'skirmishChoice'] as const) {
    if (data[key] === undefined || !sameJson(preferences[key], data[key])) continue
    if (sameJson(account.data[key], data[key])) clear(key)
    else retainedGuestData = true
  }
  if (data.soloSteps !== undefined && savedOpponentSteps(null, 'solo') === data.soloSteps) {
    if (account.data.soloSteps === data.soloSteps) {
      const legacy = opponentPaceKey(null, 'skirmish')
      if (local.get(legacy) === submitted.legacyPace) clear(legacy)
      clear(opponentPaceKey(null, 'solo'))
    } else retainedGuestData = true
  }
  if (data.heist && sameJson(guestHeist(), data.heist)) clear('heist')
  if (data.cardBack && guestCardBack() === data.cardBack) clear('cardBack')
  if (data.cardAnimations && sameJson(guestCardAnimations(), data.cardAnimations)) {
    if (sameJson(account.data.cardAnimations, data.cardAnimations)) clear('cardAnimations')
    else retainedGuestData = true
  }
  if (data.playmat && guestPlaymat() === data.playmat) {
    if (account.data.playmat === data.playmat) clear('playmat')
    else retainedGuestData = true
  }
  if (data.seenTips && sameJson(guestTips(), account.data.seenTips)) {
    clear('seenTips')
    clear('tipHistory')
  }
  if (data.cardStyles && sameJson(guestCardStyles(), data.cardStyles)) {
    if (sameJson(account.data.cardStyles, data.cardStyles)) clear('cardStyles')
    else retainedGuestData = true
  }
  if (data.printings && sameJson(guestPrintings(), data.printings)) {
    if (sameJson(account.data.printings, data.printings)) clear('printings')
    else retainedGuestData = true
  }
  if (submitted.nickname !== null && local.get('nickname') === submitted.nickname) clear('nickname')
  for (const key of ['draft', 'chapter-loadout'] as const) {
    const original = submitted[key]
    if (original === null) continue
    if (tab.set(storageKey + '.' + key, original)) {
      if (local.get(key) === original) clear(key)
    } else retainedGuestData = true
  }
  if (local.get('seatToken') === token) local.set('seatToken', uid())
  return { retainedGuestData }
}

export async function bootstrapAccount(read: () => Promise<Session>): Promise<Session> {
  // Concurrent first visits must share one guest seat. Fetch resolves after
  // the browser has processed Set-Cookie, before either tab opens its socket.
  return navigator.locks ? await navigator.locks.request('trace7-account-bootstrap', read) : read()
}
