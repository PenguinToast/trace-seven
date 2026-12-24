import { formatLabel } from './formatLabel.ts'
import { defaultChoice, type RuleChoice } from '../ruleChoice.ts'
import { guestChoices, setupPreferences, type SetupPreferences } from './useRuleChoices.ts'
import { opponentPaceKey, savedOpponentSteps } from './pacePreference.ts'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { accountStorageKey, tab, local, sameJson as same, stored } from './storage.ts'
import { catalogKey, type Translate } from './i18n/messages.ts'
import { language, type Language } from './i18n/translator.ts'
import { runnerKitFor } from '../heist/kits.ts'
import type { Connection } from './client.ts'
import { campaignId, defaultCardBack, isCardBack, type CardBack } from '../protocol.ts'
import { eligibleAnimations } from '../achievements.ts'
import { animatedCards, sanitizeCardAnimations } from '../cardAnimations.ts'
import { isPlaymat, profileArt, type Appearance } from '../appearance.ts'
import { seenTips, type GameTipId } from '../gameTips.ts'
import { cards, type Deck } from '../catalog.ts'
import { emptyCardStyles, grantStyles, mergeStyles, validCardStyles, type CardStyles } from '../cardStyles.ts'
import { editPrintings, mergePrintings, validPrintings, type PrintingEdits, type Printings } from '../poolPrintings.ts'
import { compactDeckPrefs, editDeckLabel, mergeDeckPrefs, validDeckPrefs, type DeckPrefs } from '../deckOrganization.ts'
import type { LabelEdit, OrganizationEdit, PreferenceEdit } from './useDeckOrganization.ts'
import { getChapter } from '../story/index.ts'
import { contactIds, network } from '../heist/contacts.ts'
import { emptyCollection, upgradeCollection, validCollection, type Collection } from '../heist/model.ts'
import { fresh, type Save } from './campaign/save.ts'
import type { Library } from './deckPicker.tsx'

export const campaignKey = 'campaign.' + campaignId
type Data = Partial<Appearance> & SetupPreferences & {
  seenTips?: GameTipId[]; heist?: Collection; custom?: Library; campaign?: Save
  soloSteps?: boolean
  deckPrefs?: DeckPrefs
  cardStyles?: CardStyles; printings?: Printings; autoShareReplay?: boolean
}
type Profile = { user: string; version: number; data: Data }
export type SessionIdentity = { user: string; accountId: string } | { user: null }
export type Session = (
  | (Profile & { accountId?: string; legacyStorageName?: string; email?: string; hasPassword?: boolean })
  | { user: null; registration?: boolean; emailRegistered?: boolean; needsGoogleLink?: 'password' | 'unavailable' }
) & { verifiedEmail?: string; emailVerification?: boolean; googleLogin?: boolean; needsGoogleEmailVerification?: boolean }
export type Result = Session & { code?: string }
type Changes = { base: Profile; data: Data }
export type SessionControl = {
  session: Session
  accept: (result: Result, guestClaim?: { retainedGuestData: boolean }) => void
  check: () => void
  handshake: (result: 'accepted' | 'rejected') => void
}

export function guestHeist() {
  const save = stored<unknown>('heist', null)
  return validCollection(save) ? save : undefined
}

export function guestCardBack() {
  const back = stored<unknown>('cardBack', null)
  return isCardBack(back) ? back : undefined
}

export function guestCardAnimations() {
  const choices = stored<unknown>('cardAnimations', null)
  return choices ? sanitizeCardAnimations(choices) : undefined
}

export function guestPlaymat() {
  const mat = stored<unknown>('playmat', null)
  return isPlaymat(mat) ? mat : undefined
}

export function guestCardStyles() {
  const styles = stored<unknown>('cardStyles', null)
  return validCardStyles(styles) ? styles : undefined
}

const automaticArt: Printings = {}
export function guestPrintings() {
  const choices = stored<unknown>('printings', null)
  return validPrintings(choices) ? choices : undefined
}

const emptyDeckPrefs: DeckPrefs = { decks: {}, labels: {} }
const emptyLibrary: Library = Object.freeze({})
export function guestDeckPreferences(custom: Library = stored('custom', {})) {
  const saved = stored<unknown>('deckPrefs', null)
  return validDeckPrefs(saved) ? compactDeckPrefs(saved, custom) : undefined
}

export function editGuestDeckPrefs(edit: PreferenceEdit) {
  const custom = stored<Library>('custom', {})
  const deckPrefs = compactDeckPrefs(edit(guestDeckPreferences(custom) ?? emptyDeckPrefs), custom)
  return { deckPrefs, saved: local.set('deckPrefs', JSON.stringify(deckPrefs)) }
}

// Guests may have either the original ID list or a history with a retired
// per-match limit. Only the IDs carry over, including at signup.
export function guestTips() {
  const saved = stored<{ seenTips?: GameTipId[] }>('tipHistory', {})
  return seenTips(stored('seenTips', []), saved.seenTips)
}

async function claimTip(session: Session, id: GameTipId, match?: string) {
  if (session.user !== null) {
    const result = await request<{ claimed: boolean }>('profile', {
      user: session.user, accountId: session.accountId, claimTip: id, match,
    })
    return result.claimed
  }
  const claim = () => {
    if (id === 'opponent-moves' && savedOpponentSteps(null, 'solo') !== undefined) return false
    const tips = guestTips()
    if (tips.includes(id)) return false
    local.set('tipHistory', JSON.stringify({ seenTips: [...tips, id].sort() }))
    return true
  }
  return navigator.locks ? navigator.locks.request('trace7-tips', claim) : claim()
}

// An older tab's backup may refer to printings outside the current catalog.
// Keep the rest of its pending changes available for reconciliation.
function pendingData(data: Data) {
  data = { ...data, ...setupPreferences(data) }
  if (typeof data.soloSteps !== 'boolean') delete data.soloSteps
  if (data.cardAnimations) data = { ...data, cardAnimations: sanitizeCardAnimations(data.cardAnimations) }
  if (!validPrintings(data.printings)) delete data.printings
  if (!validDeckPrefs(data.deckPrefs)) delete data.deckPrefs
  if (!validCardStyles(data.cardStyles)) delete data.cardStyles
  return data
}

// Display names can be reclaimed by a different account. Both conflict
// replies and background refreshes must belong to the active profile.
export function sameAccount(session: Session, other: Session | SessionIdentity) {
  return session.user !== null && other.user !== null &&
    session.user === other.user && session.accountId === other.accountId
}

export async function request<T>(op: string, body?: object): Promise<T> {
  // A proxy can still be receiving an upload when its game process exits.
  // Retry once only for reads and saves bound to both account and version.
  // A lost success becomes a 409 and follows the normal three-way merge.
  const payload = body && JSON.stringify(body)
  const replayable = (!body && ['account', 'account?passive', 'account?refresh'].includes(op)) ||
    (op === 'profile' && !!body && 'accountId' in body && !!body.accountId &&
      'version' in body && Number.isSafeInteger(body.version) && !('claimTip' in body))
  for (let attempt = 0; ; attempt++) {
    const retry = replayable && attempt === 0
    if (attempt) await new Promise(resolve => setTimeout(resolve, 1000))
    let response, result
    try {
      response = await fetch('/api/' + op, {
        method: body ? 'POST' : 'GET',
        headers: body ? { 'Content-Type': 'application/json' } : undefined,
        body: payload,
        cache: 'no-store',
        signal: AbortSignal.timeout(20000),
      })
      if (retry && ([502, 503, 504].includes(response.status) ||
          (response.status === 429 && response.headers.get('Retry-After') === '1'))) {
        await response.body?.cancel()
        continue
      }
      result = await response.json()
    } catch {
      if (retry && (!response || response.ok)) continue
      throw Error('Could not reach the account service. Please try again.')
    }
    if (!response.ok)
      throw Object.assign(Error(result.error || 'Please try again.'), { status: response.status, result })
    return result
  }
}

export function storyPlace(s: Save | undefined, t: Translate, other?: Save) {
  if (!s) return t('No progress')
  const phase = {
    opening: 'Opening',
    brief: 'Briefing',
    closing: 'Aftermath',
    choice: 'Decision',
    response: 'Response',
    end: 'Complete',
  } as const
  const parts = [t('Ch. {0}', { 0: s.number }), t(phase[s.phase])]
  if (s.line) parts.push(t('Line {0}', { 0: s.line + 1 }))
  if (other && !same(s.flags, other.flags)) {
    for (let i = 1; i <= s.number; i++) {
      const choice = getChapter(i, s.flags).choice
      if (!choice || other.flags[choice.key] === s.flags[choice.key]) continue
      const picked = choice.options.find((o) => o.value === s.flags[choice.key])
      if (picked) parts.push(t(catalogKey(picked.label)))
    }
  }
  return parts.join(' · ')
}
type ProfileText = Pick<Language, 't' | 'card'>
const english: ProfileText = language('en')

function deckInfo({ t, card }: ProfileText, d?: Deck, other?: Deck, before?: Deck) {
  if (!d) return t('Deleted') + ' · ' + (before?.name || t('Untitled deck'))
  const parts = [d.name, card(cards[d.identity]).title, formatLabel(d.format, t)]
  if (other) {
    const ids = Object.keys({ ...d.cards, ...other.cards })
      .filter((k) => d.cards[k] !== other.cards[k])
      .sort()
    for (const id of ids.slice(0, 3)) parts.push((d.cards[id] ?? 0) + '× ' + card(cards[id]).title)
    if (ids.length > 3) parts.push('…')
  }
  return parts.join(' · ')
}

// A story run is one indivisible save. Decks are independent. Keep changes
// on either side unless both changed the same item since the last sync.
export function reconcile({ base, data }: Changes, remote: Profile, keepLocal = false, language = english) {
  const { t, card } = language
  const conflicts: { local: string; remote: string }[] = []
  const merge = <T,>(before: T, here: T, there: T, describe: (t: T, other: T, before: T) => string): T => {
    if (same(here, before) || same(here, there)) return there
    if (same(there, before)) return here
    conflicts.push({ local: describe(here, there, before), remote: describe(there, here, before) })
    return keepLocal ? here : there
  }
  // A missing ID on either side can represent a deletion. IDs missing
  // from both have already been deleted and need no decision.
  const custom: Library = {}
  for (const id of Object.keys({ ...remote.data.custom, ...data.custom })) {
    const pick = merge(base.data.custom?.[id], data.custom?.[id], remote.data.custom?.[id],
      (deck, other, before) => deckInfo(language, deck, other, before))
    if (pick) custom[id] = pick
  }
  const campaign = merge(base.data.campaign, data.campaign, remote.data.campaign,
    (save, other) => storyPlace(save, t, other))
  const cardBack = merge(base.data.cardBack, data.cardBack ?? base.data.cardBack, remote.data.cardBack,
    back => t('Card back') + ' · ' + t(back ?? defaultCardBack))
  // Omission by an older client preserves the original choices. A missing
  // card within a submitted map resets just that card to the standard reveal.
  const original = base.data.cardAnimations
  const here = data.cardAnimations ?? original, there = remote.data.cardAnimations ?? original
  const cardAnimations = (here || there) && sanitizeCardAnimations(Object.fromEntries(animatedCards.map(id =>
    [id, merge(original?.[id], here?.[id], there?.[id],
      name => card(cards[id]).title + ' · ' + t(name ?? 'Standard reveal'))])))
  const portrait = merge(base.data.portrait, data.portrait ?? base.data.portrait, remote.data.portrait,
    v => t('Portrait') + ' · ' + (v && cards[v] ? card(cards[v]).title : t(catalogKey(v ?? 'Koi'))))
  const banner = merge(base.data.banner, data.banner ?? base.data.banner, remote.data.banner,
    v => t('Banner') + ' · ' + t(v ?? 'Dusk'))
  const playmat = merge(base.data.playmat, data.playmat ?? base.data.playmat, remote.data.playmat,
    v => t('Playmat') + ' · ' + t(v ?? 'Default'))
  const autoShareReplay = merge(base.data.autoShareReplay, data.autoShareReplay ?? base.data.autoShareReplay,
    remote.data.autoShareReplay, enabled => t(enabled === false ? 'Automatic replay sharing off' : 'Automatic replay sharing on'))
  // Clearing a printing is an explicit edit. An older tab that omitted
  // the whole field did not change any selection.
  const before = base.data.cardStyles ?? emptyCardStyles
  const cardStyles = mergeStyles(before, data.cardStyles ?? before, remote.data.cardStyles ?? before)
  const printings = mergePrintings(base.data.printings, data.printings, remote.data.printings)
  const heist = merge(base.data.heist, data.heist ?? base.data.heist, remote.data.heist, c =>
    c ? [t('Heist {0}', { 0: c.attempts }), c.unlocked.map(id => card(cards[id]).title).join(', '),
      ...contactIds.filter(id => c.favors?.[id] !== undefined)
        .map(id => t(network[id].name) + ' ' + (c.favors![id] || t('Loan')) +
          (c.crews?.[id]?.length ? ' (' + c.crews[id]!.map(r => t(catalogKey(runnerKitFor(r).title))).join(', ') + ')' : ''))].join(' · ') : t('No heists'))
  const tips = seenTips(base.data.seenTips, data.seenTips, remote.data.seenTips)
  // Last-used setup defaults should never interrupt deck or campaign sync.
  // Commit a local change in its own mode; otherwise follow the server.
  const savedChoice = <K extends keyof SetupPreferences | 'soloSteps'>(k: K) =>
    data[k] !== undefined && !same(data[k], base.data[k]) ? data[k] : remote.data[k]
  const deckChoice = savedChoice('deckChoice'), skirmishChoice = savedChoice('skirmishChoice')
  const soloSteps = savedChoice('soloSteps')
  const deckPrefs = mergeDeckPrefs(custom, base.data, data, remote.data)
  return { conflicts, data: { custom, campaign, ...(heist && { heist }), ...(cardBack && { cardBack }),
    ...(deckPrefs && { deckPrefs }),
    ...(deckChoice && { deckChoice }), ...(skirmishChoice !== undefined && { skirmishChoice }),
    ...(soloSteps !== undefined && { soloSteps }),
    ...(cardAnimations && { cardAnimations }),
    ...(printings && { printings }),
    ...(portrait && { portrait }), ...(banner && { banner }), ...(playmat && { playmat }),
    ...(tips.length && { seenTips: tips }),
    ...(autoShareReplay !== undefined && { autoShareReplay }),
    ...(cardStyles.unlocked.length && { cardStyles }) } }
}

export function useProfile({ session, check }: SessionControl, conn: Connection, language: ProfileText) {
  const { user } = session
  const key = session.user !== null ? accountStorageKey(session) + '.pending' : ''
  const [initial] = useState(fresh)
  const [dataState, set] = useState<{ data: Data; base?: Profile; remote?: Profile }>(() => {
    if (!session.user)
      return { data: { heist: guestHeist(), custom: stored('custom', {}), campaign: stored(campaignKey, initial),
        deckPrefs: guestDeckPreferences(), soloSteps: savedOpponentSteps(null, 'solo'),
        cardStyles: guestCardStyles(), printings: guestPrintings(), seenTips: guestTips(), ...guestChoices() } }
    // Import an explicit browser choice only until a synced preference exists.
    const saved = session.data.soloSteps ?? savedOpponentSteps(accountStorageKey(session), 'solo')
    const withPace = (data: Data) => data.soloSteps === undefined && saved !== undefined
      ? { ...data, soloSteps: saved } : data
    const local = stored<Changes | null>(key, null, tab)
    if (local && (session.accountId || local.base.user === session.user))
      return { data: withPace(pendingData(local.data)), remote: session,
        base: { ...local.base, user: session.user, data: pendingData(local.base.data) } }
    return { base: session, data: withPace(session.data) }
  })
  const { data, base, remote } = dataState
  const setSoloSteps = useCallback((soloSteps: boolean) => {
    if (!user) local.set(opponentPaceKey(null, 'solo'), String(soloSteps))
    set(s => s.data.soloSteps === soloSteps ? s : { ...s, data: { ...s.data, soloSteps } })
  }, [user])
  const ruleChoices = useMemo(() => {
    const { deckChoice, skirmishChoice } = setupPreferences(data)
    function remember(key: keyof SetupPreferences, choice: RuleChoice | null) {
      if (!user) local.set(key, JSON.stringify(choice))
      set(s => same(s.data[key], choice) ? s : { ...s, data: { ...s.data, [key]: choice } })
    }
    return {
      deckChoice: deckChoice ?? defaultChoice, skirmishChoice,
      setDeckChoice: (choice: RuleChoice) => remember('deckChoice', choice),
      setSkirmishChoice: (choice: RuleChoice | null) => remember('skirmishChoice', choice),
    }
  }, [user, data.deckChoice, data.skirmishChoice])
  // Existing Overdrive collections predate server awards. Count both sources
  // and keep equipped printings. Animation ownership comes only from play.
  const cardStyles = useMemo(() => {
    const owned = grantStyles(data.cardStyles ?? emptyCardStyles, conn.lobby.rewards ?? [])
    // Keep pre-account choices available to signup, without displaying them in guest games.
    return user ? owned : { ...owned, equipped: emptyCardStyles.equipped }
  }, [user, data.cardStyles, conn.lobby.rewards])
  const rewards = useMemo(() => [...new Set([...(conn.lobby.rewards ?? []), ...cardStyles.unlocked])],
    [conn.lobby.rewards, cardStyles.unlocked])
  const cardAnimations = useMemo(() => eligibleAnimations(data.cardAnimations ?? {}, rewards),
    [data.cardAnimations, rewards])
  const knownTips = useMemo(() => seenTips(data.seenTips, remote?.data.seenTips), [data.seenTips, remote?.data.seenTips])
  const claimingTips = useRef(new Set<GameTipId>())
  const saveTip = useCallback(async (id: GameTipId, match?: string) => {
    if (knownTips.includes(id) || claimingTips.current.has(id)) return false
    claimingTips.current.add(id)
    try {
      const saved = await claimTip(session, id, match)
      if (!session.user) change({ seenTips: guestTips() })
      return saved
    } finally {
      claimingTips.current.delete(id)
    }
  }, [session, knownTips])
  const recheck = useRef(true)
  const [error, report] = useState('')
  const [sending, send] = useState(false)
  const dirty = !!base && base.data !== data
  const conflicts = useMemo(
    () => (base && remote ? reconcile({ base, data }, remote, false, language).conflicts : []),
    [dataState, language],
  )
  function resolve(local: boolean) {
    if (!base || !remote) return
    const merged = reconcile({ base, data }, remote, local).data
    set({ base: remote, data: same(merged, remote.data) ? remote.data : merged })
  }
  function change(patch: Data) {
    report('')
    set((s) => ({ ...s, data: { ...s.data, ...patch } }))
  }
  const editPreferences = useCallback((edit: PreferenceEdit) => {
    const guest = user ? undefined : editGuestDeckPrefs(edit)
    if (guest && !guest.saved)
      conn.report('Browser storage unavailable. Guest decks may be lost when you leave.')
    report('')
    set(s => {
      const current = s.data.deckPrefs ?? emptyDeckPrefs
      const deckPrefs = guest?.deckPrefs ?? compactDeckPrefs(edit(current), s.data.custom)
      return same(current, deckPrefs) ? s : { ...s, data: { ...s.data, deckPrefs } }
    })
  }, [user, conn.report])
  const updateOrganization = useCallback((edit: OrganizationEdit) =>
    editPreferences(prev => ({ ...prev, decks: edit(prev.decks) })), [editPreferences])
  const editLabel = useCallback<LabelEdit>((id, name, color) => editPreferences(prev => {
    const label = prev.labels[id]
    return label ? editDeckLabel(prev, id, name === undefined ? label.name : name, color ?? label.color) : prev
  }), [editPreferences])
  const deckOrganization = useMemo(() => {
    const prefs = data.deckPrefs ?? emptyDeckPrefs
    return [prefs.decks, updateOrganization, prefs.labels, editLabel, editPreferences, prefs.deleted] as const
  }, [data.deckPrefs, updateOrganization, editLabel, editPreferences])
  function put(id: string, deck?: Deck) {
    // A storage event may still be queued in a background guest tab.
    // Apply just this deck's change to the latest library at write time.
    const custom: Library = user ? { ...data.custom } : stored('custom', {})
    if (deck) custom[id] = deck
    else delete custom[id]
    if (!user && !local.set('custom', JSON.stringify(custom)))
      conn.report('Browser storage unavailable. Guest decks may be lost when you leave.')
    change({ custom })
    if (!deck || (data.custom?.[id] && data.custom[id].side !== deck.side)) updateOrganization(org => org)
  }
  // A guest tab can receive a storage event after its next click. Read the
  // latest ownership before writing. Account changes compose in React's queue
  // so a simultaneous history backfill and debrief keep both grants.
  function editStyles(edit: (current: CardStyles) => CardStyles, heist?: Collection) {
    const saved = !user ? guestCardStyles() ?? emptyCardStyles : undefined
    const guest = saved && edit(saved)
    if (guest && !same(guest, saved) && !local.set('cardStyles', JSON.stringify(guest)))
      conn.report('Browser storage unavailable. Guest card styles may reset when you leave.')
    report('')
    set(s => {
      const current = s.data.cardStyles ?? emptyCardStyles
      const cardStyles = guest ?? edit(current)
      if (!heist && same(current, cardStyles)) return s
      return { ...s, data: { ...s.data, ...(heist && { heist }), cardStyles } }
    })
  }
  function setCardStyles(styles: CardStyles) {
    if (!validCardStyles(styles)) return conn.report('Unknown card style.')
    const before = data.cardStyles ?? emptyCardStyles
    editStyles(current => user ? mergeStyles(before, styles, current) : grantStyles(current, styles.unlocked))
  }
  const setPrintings = useCallback((edits: PrintingEdits) => {
    const guest = !user ? editPrintings(guestPrintings(), edits) : undefined
    if (guest && !local.set('printings', JSON.stringify(guest)))
      conn.report('Browser storage unavailable. Guest card styles may reset when you leave.')
    report('')
    set(s => {
      const printings = guest ?? editPrintings(s.data.printings, edits)
      return same(s.data.printings ?? automaticArt, printings) ? s : { ...s, data: { ...s.data, printings } }
    })
  }, [user, conn.report])
  function setHeist(heist: Collection, unlocks: string[] = []) {
    if (!user) {
      const saved = guestHeist()
      if (saved && saved.attempts >= heist.attempts) return change({ heist: saved })
      if (!local.set('heist', JSON.stringify(heist)))
        conn.report('Browser storage unavailable. Your heist collection may reset when you leave.')
    }
    if (unlocks.length) editStyles(current => grantStyles(current, unlocks), heist)
    else change({ heist })
  }
  function setAppearance(patch: Partial<Appearance>) {
    if (!user) return
    // Editors send only touched cards, with undefined for an explicit reset.
    if (patch.cardAnimations)
      patch = { ...patch, cardAnimations: sanitizeCardAnimations({ ...data.cardAnimations, ...patch.cardAnimations }) }
    change(patch)
  }
  useLayoutEffect(() => {
    if (user) return
    function refresh(e: StorageEvent) {
      if (e.key === 'deckChoice' || e.key === 'skirmishChoice' || e.key === null) change(guestChoices())
      if (e.key === opponentPaceKey(null, 'solo') || e.key === opponentPaceKey(null, 'skirmish') || e.key === null)
        change({ soloSteps: savedOpponentSteps(null, 'solo') })
      if (e.key === 'heist' || e.key === null) change({ heist: guestHeist() })
      if (e.key === 'custom' || e.key === null) change({ custom: stored('custom', {}) })
      if (e.key === 'custom' || e.key === 'deckPrefs' || e.key === null)
        change({ deckPrefs: guestDeckPreferences() })
      if (e.key === 'cardStyles' || e.key === null) change({ cardStyles: guestCardStyles() })
      if (e.key === 'printings' || e.key === null) change({ printings: guestPrintings() })
      if (e.key === 'tipHistory' || e.key === 'seenTips' || e.key === null) change({ seenTips: guestTips() })
    }
    window.addEventListener('storage', refresh)
    return () => window.removeEventListener('storage', refresh)
  }, [user])
  useLayoutEffect(() => {
    if (!user && !local.set(campaignKey, JSON.stringify(data.campaign)))
      conn.report('Browser storage unavailable. Guest progress may be lost when you leave.')
  }, [data.campaign])
  useLayoutEffect(() => {
    if (!user) return
    if (dirty) {
      // The initial base is an account response. Cache only the profile
      // fields needed for merging, without email or authentication details.
      const backup = { user, version: base.version, data: base.data }
      if (!tab.set(key, JSON.stringify({ data, base: backup })))
        conn.report('Browser backup unavailable. Keep this tab open until your changes sync.')
    } else tab.set(key, null)
  }, [base, data])
  useEffect(() => {
    if (!dirty) return
    const warn = (e: BeforeUnloadEvent) => e.preventDefault()
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [dirty])
  useEffect(() => {
    if (!base || sending || error) return
    if (remote) {
      if (!conflicts.length) resolve(false)
      return
    }
    if (!dirty || !conn.online) return
    const timer = setTimeout(async () => {
      send(true)
      try {
        const confirmArtwork = !!(data.portrait || data.banner || data.playmat)
        const result = await request<{
          version: number; autoShareReplay?: boolean | null; artworkSaved?: boolean
          cardAnimationsSaved?: boolean; printingsSaved?: boolean; deckPrefsSaved?: boolean
        }>('profile', {
          user, ...(session.user !== null && { accountId: session.accountId }), version: base.version, data, confirmArtwork,
        })
        // An older server may acknowledge the profile but ignore this setting.
        if (data.deckPrefs && !result.deckPrefsSaved)
          throw Error('The server could not save your deck preferences.')
        if (data.autoShareReplay !== undefined && result.autoShareReplay !== data.autoShareReplay)
          throw Error('The server could not confirm replay sharing. Retry sync before finishing your game.')
        if ((confirmArtwork && !result.artworkSaved) || (data.cardAnimations && !result.cardAnimationsSaved)
          || (data.printings && !result.printingsSaved))
          throw Error('The server could not save your artwork. Retry sync.')
        set((s) => ({ ...s, base: { user: base.user, version: result.version, data } }))
      } catch (e: any) {
        if (e.status === 409 && sameAccount(session, e.result)) set((s) => ({ ...s, remote: e.result }))
        else if ([401, 403, 409].includes(e.status)) check()
        else report(e.message)
      } finally {
        send(false)
      }
    }, 250)
    return () => clearTimeout(timer)
  }, [dataState, sending, error, conn.online])
  useEffect(() => {
    if (conn.online) {
      recheck.current = true
      report('')
    }
  }, [conn.online, conn.handoffs])
  useEffect(() => {
    if (!base || !conn.online || dirty || sending || (!recheck.current && conn.version <= base.version))
      return
    // Other seats broadcast only a revision. Recheck on reconnect as well,
    // since broadcasts while disconnected may have been missed.
    let alive = true
    request<Session>('account?passive')
      .then((next) => {
        if (!alive) return
        if (!next.user || !sameAccount(session, next)) return check()
        recheck.current = false
        set((s) =>
          s.base && next.version > s.base.version && s.data === s.base.data
            ? { base: next, data: next.data }
            : s,
        )
      })
      .catch((e) => {
        if (alive) report(e.message)
      })
    return () => {
      alive = false
    }
  }, [conn.online, conn.handoffs, conn.version, dirty, sending])
  return {
    custom: data.custom ?? emptyLibrary,
    deckOrganization,
    ruleChoices,
    soloSteps: data.soloSteps, setSoloSteps,
    save: data.campaign || initial,
    cardBack: isCardBack(data.cardBack) ? data.cardBack : defaultCardBack,
    canPersonalize: !!user, cardAnimations, rewards,
    art: profileArt(data),
    playmat: isPlaymat(data.playmat) ? data.playmat : 'Default' as const,
    cardStyles,
    printings: data.printings ?? automaticArt, setPrintings,
    heist: data.heist ? upgradeCollection(data.heist) : emptyCollection,
    setHeist,
    setCardStyles,
    setCardBack: (cardBack: CardBack) => setAppearance({ cardBack }),
    setAppearance,
    saveTip, seenTips: knownTips,
    // The room describes the saved setting used by the match server.
    autoShareReplay: (remote ?? base)?.data.autoShareReplay !== false,
    setAutoShareReplay: (autoShareReplay: boolean) => change({ autoShareReplay }),
    put,
    update: (campaign: Save) => change({ campaign }),
    data,
    dirty,
    error,
    conflicts,
    resolve,
    retry: () => (dirty ? report('') : check()),
  }
}
