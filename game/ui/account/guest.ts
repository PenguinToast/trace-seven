import { campaignKey, guestCardBack, type Session } from '../profile.ts'
import { guestToken, local, sameJson, stored, tab, uid } from '../storage.ts'
import type { Save } from '../campaign/save.ts'
import type { Library } from '../deckPicker.tsx'

export function guestSignup(save?: Save) {
  return {
    token: guestToken(),
    data: { custom: stored<Library>('custom', {}), campaign: stored(campaignKey, save), cardBack: guestCardBack() },
    draft: local.get('draft'),
    'chapter-loadout': local.get('chapter-loadout'),
  }
}

// Only clear the state the server just claimed. Another tab may have edited
// the guest's deck, campaign or draft while the account was being created.
export function moveGuestSaves(storageKey: string, submitted: ReturnType<typeof guestSignup>) {
  const { token, data } = submitted
  if (local.get('seatToken') === token) local.set('seatToken', uid())
  if (sameJson(stored('custom', {}), data.custom)) local.set('custom', null)
  if (sameJson(stored(campaignKey, undefined), data.campaign)) local.set(campaignKey, null)
  if (data.cardBack && guestCardBack() === data.cardBack) local.set('cardBack', null)
  let retainedDraft = false
  for (const key of ['draft', 'chapter-loadout'] as const) {
    const original = submitted[key]
    if (original === null) continue
    if (tab.set(storageKey + '.' + key, original)) {
      if (local.get(key) === original) local.set(key, null)
    } else if (key === 'draft') retainedDraft = true
  }
  return retainedDraft
}

export async function bootstrapAccount(read: () => Promise<Session>): Promise<Session> {
  // Concurrent first visits must share one guest seat. Fetch resolves after
  // the browser has processed Set-Cookie, before either tab opens its socket.
  return navigator.locks ? await navigator.locks.request('trace7-account-bootstrap', read) : read()
}
