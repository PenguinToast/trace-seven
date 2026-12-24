import test from 'node:test'
import assert from 'node:assert/strict'
import { language } from '../../ui/i18n/translator.ts'
import zhPack from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { library } from '../../lists.ts'
import { editDeckLabel, labelColor, newLabelId, validDeckPrefs, type DeckLabelColor, type DeckPrefs } from '../../deckOrganization.ts'
import { applyLabels } from '../../ui/workshop/labelChanges.ts'
import { fresh } from '../../ui/campaign/save.ts'
import type { Library } from '../../ui/deckPicker.tsx'
import { reconcile, request } from '../../ui/profile.ts'

const corp = library['spar-hb']
const runner = library['spar-anarch']

test('An interrupted profile save retries its original version once and reconciles a lost success', async t => {
  const base = { user: 'Player', accountId: 'account', version: 2, data: {} }
  const data = { custom: {}, soloSteps: true }
  const save = { ...base, data }
  const saved = { ...save, version: 3 }
  const sent: unknown[] = []
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    sent.push(JSON.parse(String(init.body)))
    if (sent.length === 1) throw Error('socket closed after commit')
    return Response.json(saved, { status: 409 })
  })
  const result = request('profile', save)
  save.data = { custom: {}, soloSteps: false }
  await assert.rejects(result, (error: any) => {
    assert.equal(error.status, 409)
    const merge = reconcile({ base, data }, error.result)
    assert.deepEqual(merge.conflicts, [])
    assert.deepEqual(JSON.parse(JSON.stringify(merge.data)), data)
    return true
  })
  assert.deepEqual(sent, [{ ...base, data }, { ...base, data }])
})

test('Only versioned saves and account reads retry a deployment interruption', async t => {
  let requests = 0
  t.mock.method(globalThis, 'fetch', async () => {
    requests++
    return Response.json({ error: 'busy' }, { status: 429, headers: { 'Retry-After': '1' } })
  })
  for (const [op, body, expected] of [
    ['profile', { accountId: 'id', version: 3, data: {} }, 2],
    ['profile', { accountId: 'id', claimTip: 'tip' }, 1],
    ['profile', { version: 3, data: {} }, 1],
    ['display-name', { accountId: 'id', version: 3 }, 1],
  ] as const) {
    requests = 0
    await assert.rejects(request(op, body), { status: 429 })
    assert.equal(requests, expected)
  }
})

test('Returning a card to its pool art preserves independent printing edits from the other device', () => {
  const base = { user: 'player', version: 1, data: { printings: { sure_gamble: '01050' } } }
  const remote = { ...base, version: 2, data: { printings: { sure_gamble: '30030', hedge_fund: '01110' } } }
  const data = { printings: { diesel: '01034' } }
  const merged = reconcile({ base, data }, remote)
  assert.deepEqual(merged.conflicts, [])
  assert.deepEqual(merged.data.printings, { diesel: '01034', hedge_fund: '01110' })
  assert.deepEqual(reconcile({ base, data: {} }, remote).data.printings, remote.data.printings)
})

test('Simultaneous setup choices in different modes merge without changing or blocking the saved decks', () => {
  const current = { current: 'standard' } as const
  const exact = { exact: 'standard' }
  const base = { user: 'player', version: 1, data: { deckChoice: current, skirmishChoice: current } }
  const data = { ...base.data, deckChoice: exact }
  const remote = { ...base, version: 2, data: { ...base.data, custom: { runner }, skirmishChoice: null } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data.deckChoice, exact)
  assert.equal(result.data.skirmishChoice, null)
  assert.deepEqual(result.data.custom, { runner })
})

test('An explicit Auto choice merges with a new deck without a conflict, even on first use', () => {
  const base = { user: 'player', version: 1, data: {} }
  const remote = { ...base, version: 2, data: { soloSteps: true, custom: { runner } } }
  const result = reconcile({ base, data: { soloSteps: false } }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.equal(result.data.soloSteps, false)
  assert.deepEqual(result.data.custom, { runner })
  assert.equal(reconcile({ base, data: {} }, remote).data.soloSteps, true)
})

const primary = 'spar-anarch', other = 'spar-hb'
const empty: DeckPrefs = { decks: {}, labels: {} }

function create(prefs: DeckPrefs, deck: string, name: string, color: DeckLabelColor = 'purple') {
  const id = newLabelId(name, prefs.labels, prefs.deleted)
  const assignment = { checked: true, create: { name, color } }
  const next = applyLabels(prefs, [deck], new Map([[id, assignment]]))!
  assert.ok(validDeckPrefs(next))
  return { id, prefs: next }
}

const { id: league, prefs: original } = create(empty, primary, 'League')

// Restore a disconnected tab from its backup. Exercise either write order
// with the same reconciliation path used after a profile revision conflict.
function reconnect(before: DeckPrefs, a: DeckPrefs, b: DeckPrefs) {
  return [[a, b], [b, a]].map(([local, synced]) => {
    const base = { user: 'player', version: 1, data: { deckPrefs: before } }
    const backup = JSON.parse(JSON.stringify({ base, data: { deckPrefs: local } }))
    const result = reconcile(backup, { ...base, version: 2, data: { deckPrefs: synced } })
    assert.deepEqual(result.conflicts, [])
    assert.ok(validDeckPrefs(result.data.deckPrefs))
    return result.data.deckPrefs
  })
}

test('Equivalent offline creations merge assignments in either order with the first accepted spelling and color', () => {
  const { prefs: second, id } = create(empty, other, 'ＬＥＡＧＵＥ', 'blue')
  assert.equal(id, league)
  const results = reconnect(empty, original, second)
  assert.deepEqual(results.map(p => p.labels), [second.labels, original.labels])
  for (const result of results) {
    assert.deepEqual(result.decks, { [primary]: { labels: [league] }, [other]: { labels: [league] } })
    // A third device can still assign the same ID after a rename.
    const renamed = editDeckLabel(result, league, 'Fridays', 'mint')
    const delayed = { ...second, decks: { ...second.decks, [primary]: { favorite: true, labels: [league] } } }
    for (const merged of reconnect(second, delayed, renamed)) {
      assert.deepEqual(merged.labels, renamed.labels)
      assert.deepEqual(merged.decks[primary], { favorite: true, labels: [league] })
    }
  }
})

test('Independent creations on the same deck consume one slot and keep unrelated choices', () => {
  const a = create(original, primary, 'Paris').prefs
  const b = create(original, primary, 'PARIS').prefs
  b.decks[primary].recent = 200
  a.decks[primary].favorite = true
  for (const result of reconnect(original, a, b)) {
    assert.deepEqual(result.decks[primary], { ...a.decks[primary], recent: 200 })
    assert.equal(Object.keys(result.labels).length, 2)
  }
})

test('A global rename preserves archived memberships, and reusing the former name cannot change them', () => {
  const archived = 'f'.repeat(64)
  const flags = { archived: true, favorite: true, recent: 700 }
  const prefs = { ...original, decks: { ...original.decks, [archived]: { ...flags, labels: [league] } } }
  assert.equal(labelColor('League'), 'yellow')
  assert.equal(labelColor('東京 👩‍🚀'), 'pink')
  const upper = editDeckLabel(prefs, league, 'LEAGUE', 'blue')
  const renamed = editDeckLabel(upper, league, 'Friends', 'pink')
  assert.equal(renamed.decks, prefs.decks)
  const fresh = create(renamed, other, 'league')
  assert.notEqual(fresh.id, league)
  assert.equal(editDeckLabel(fresh.prefs, league, 'ＬＥＡＧＵＥ', 'pink'), fresh.prefs)
  assert.equal(editDeckLabel(fresh.prefs, 'missing', 'New', 'pink'), fresh.prefs)
  const removed = editDeckLabel(fresh.prefs, league, null, 'pink')
  assert.deepEqual(removed.decks[archived], flags)
  assert.deepEqual(removed.decks[other].labels, [fresh.id])
  assert.deepEqual(removed.deleted, [league])
})

test('Offline assignment, unassignment and recoloring follow a rename in either sync order', () => {
  const renamed = editDeckLabel(original, league, 'Friday', 'purple')
  const moved: DeckPrefs = {
    labels: { [league]: { name: 'League', color: 'blue' } },
    decks: { [other]: { favorite: true, labels: [league] } },
  }
  for (const result of reconnect(original, renamed, moved)) {
    assert.deepEqual(result.labels, { [league]: { name: 'Friday', color: 'blue' } })
    assert.deepEqual(result.decks, moved.decks)
  }
})

test('Deletion wins over stale edits, including an independent creation that never observed the deletion', () => {
  const retired = editDeckLabel(original, league, null, 'purple')
  const fresh = create(retired, primary, 'League')
  assert.notEqual(league, fresh.id)
  const pending = editDeckLabel(original, league, 'Offline rename', 'orange')
  const offline = { ...pending, decks: { ...pending.decks, [other]: { favorite: true, labels: [league] } } }
  for (const updated of [retired, fresh.prefs]) {
    for (const base of [original, empty]) {
      for (const result of reconnect(base, updated, offline)) {
        assert.deepEqual(result, { ...updated, decks: { ...updated.decks, [other]: { favorite: true } } })
      }
    }
    const blind = create(empty, other, 'ＬＥＡＧＵＥ')
    for (const result of reconnect(empty, updated, blind.prefs)) assert.deepEqual(result, updated)
  }
})

test('After repeated deletions even simultaneous recreations share a fresh ID', () => {
  let retired = editDeckLabel(original, league, null, 'purple')
  for (let i = 0; i < 3; i++) {
    const a = create(retired, primary, 'League'), b = create(retired, other, 'league')
    assert.equal(a.id, b.id)
    assert(!retired.deleted!.includes(a.id))
    for (const result of reconnect(retired, a.prefs, b.prefs)) {
      assert.deepEqual(Object.keys(result.labels), [a.id])
      assert.deepEqual(result.decks, { ...a.prefs.decks, ...b.prefs.decks })
      assert.deepEqual(result.deleted, retired.deleted)
    }
    retired = editDeckLabel(a.prefs, a.id, null, 'purple')
  }
})

test('Unassigning the last deck does not cancel a concurrent assignment to another deck', () => {
  const assigned = { ...original, decks: { ...original.decks, [other]: { labels: [league] } } }
  for (const result of reconnect(original, empty, assigned)) {
    assert.deepEqual(result.decks, { [other]: { labels: [league] } })
    assert.deepEqual(result.labels, original.labels)
  }
})

test('A conflicting rename of an established label keeps the old name and assignments apart from a creation', () => {
  const renamed = editDeckLabel(original, league, 'Cup', 'pink')
  const created = create(original, other, 'Cup', 'mint')
  for (const result of reconnect(original, renamed, created.prefs)) {
    assert.deepEqual(result.decks, created.prefs.decks)
    assert.deepEqual(result.labels[league], { name: 'League', color: 'pink' })
    assert.deepEqual(result.labels[created.id], { name: 'Cup', color: 'mint' })
  }
})

test('If two existing labels are renamed alike, the later rename keeps its original name', () => {
  const { id, prefs } = create(original, other, 'Testing')
  const a = editDeckLabel(prefs, league, 'Finals', 'blue')
  const b = editDeckLabel(prefs, id, 'FINALS', 'mint')
  const [firstB, firstA] = reconnect(prefs, a, b)
  assert.deepEqual(firstB.labels[league], { name: 'League', color: 'blue' })
  assert.deepEqual(firstA.labels[id], { name: 'Testing', color: 'mint' })
  assert.equal(firstB.labels[id].name, 'FINALS')
  assert.equal(firstA.labels[league].name, 'Finals')
  for (const result of [firstA, firstB]) assert.deepEqual(result.decks, prefs.decks)
})

test('Profile sync combines deck deletions, new decks and campaign progress across devices', () => {
  const campaign = fresh()
  const base = { user: 'player', version: 1, data: { custom: { corp, runner, old: corp }, campaign } }
  const data = { custom: { runner, copy: runner }, campaign }
  const next = { ...campaign, line: 3 }
  const remote = { ...base, version: 2, data: { custom: { corp, new: corp }, campaign: next } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data, { custom: { copy: runner, new: corp }, campaign: next })
})

test('Keeping an edited deck over a deletion preserves its organization in either sync order', () => {
  const id = 'a'.repeat(64)
  const flags = { favorite: true, archived: true, recent: 700 }
  const deckPrefs = { labels: original.labels, decks: { [id]: { ...flags, labels: [league] } } }
  const base = { user: 'player', version: 1, data: { custom: { [id]: corp }, deckPrefs } }
  const edited = { custom: { [id]: { ...corp, name: 'Offline edits' } }, deckPrefs }
  // Removing the deck prunes all its preferences. Explicit global label
  // deletion on the same device must still prevail if the deck is restored.
  for (const deleted of [empty, { ...empty, deleted: [league] }]) {
    const removed = { custom: {}, deckPrefs: deleted }
    for (const local of [true, false]) {
      const backup = { base, data: local ? edited : removed }
      const remote = { ...base, version: 2, data: local ? removed : edited }
      const kept = reconcile(backup, remote, local)
      assert.equal(kept.conflicts.length, 1)
      assert.deepEqual(kept.data.custom, edited.custom)
      assert.deepEqual(kept.data.deckPrefs, deleted.deleted ? { ...deleted, decks: { [id]: flags } } : deckPrefs)
      const dropped = reconcile(backup, remote, !local)
      assert.deepEqual(dropped.data.custom, {})
      assert.deepEqual(dropped.data.deckPrefs, deleted)
    }
  }
})

test('Changing decks in one tab preserves a replay sharing opt-out in another', () => {
  const base = { user: 'player', version: 1, data: {} }
  const decks = { custom: { runner } }
  const privacy = { autoShareReplay: false }
  for (const [here, there] of [[decks, privacy], [privacy, decks]]) {
    const result = reconcile({ base, data: here }, { ...base, version: 2, data: there })
    assert.deepEqual(result.conflicts, [])
    assert.equal(result.data.autoShareReplay, false)
    assert.deepEqual(result.data.custom, decks.custom)
  }
})

test('Deleting a deck while another device edits it requires a choice in either direction', () => {
  const base = { user: 'player', version: 1, data: { custom: { corp } } }
  const edited: Library = { corp: { ...corp, name: 'North Tower' } }
  const deleted: Library = {}
  for (const deletedHere of [true, false]) {
    const data = { custom: deletedHere ? deleted : edited }
    const remote = { ...base, version: 2, data: { custom: { runner, ...(deletedHere ? edited : deleted) } } }
    const keepRemote = reconcile({ base, data }, remote)
    const keepLocal = reconcile({ base, data }, remote, true)
    assert.equal(keepRemote.conflicts.length, 1)
    assert.equal(keepRemote.conflicts[0][deletedHere ? 'local' : 'remote'], 'Deleted · ' + corp.name)
    assert.match(keepRemote.conflicts[0][deletedHere ? 'remote' : 'local'], /North Tower/)
    assert.deepEqual(keepRemote.data.custom, remote.data.custom)
    assert.deepEqual(keepLocal.data.custom, { ...data.custom, runner })
  }
})

test('Conflict summaries localize the saved cards and story without changing deck names or save data', () => {
  const zh = language('zh-Hant', zhPack)
  const campaign = fresh()
  const base = { user: 'player', version: 1, data: { custom: { corp }, campaign } }
  const edited = { ...corp, name: 'Opening · Hedge Fund' }
  const data = { custom: { corp: edited }, campaign: { ...campaign, line: 2 } }
  const remote = { ...base, version: 2, data: { custom: {}, campaign: { ...campaign, line: 5 } } }
  const result = reconcile({ base, data }, remote, true, zh)
  assert.equal(result.conflicts[0].local, [edited.name, zh.name('Haas-Bioroid: Precision Design'), '標準賽制', '制高點', '26.08'].join(' · '))
  assert.equal(result.conflicts[0].remote, zh.t('Deleted') + ' · ' + corp.name)
  assert.equal(result.conflicts[1].local, '第1章 · 開場 · 第3句臺詞')
  assert.equal(result.conflicts[1].remote, '第1章 · 開場 · 第6句臺詞')
  assert.deepEqual(result.data, data)
})

test('Card back conflicts can be resolved without losing either device’s other edits', () => {
  const base = { user: 'player', version: 1, data: { cardBack: 'Trace' as const } }
  const data = { custom: { runner }, cardBack: 'Classic' as const }
  const campaign = fresh()
  const remote = { ...base, version: 2, data: { campaign, cardBack: 'Orbit' as const } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [{ local: 'Card back · Classic', remote: 'Card back · Orbit' }])
  assert.deepEqual(result.data, { ...data, campaign, cardBack: 'Orbit' })
  assert.deepEqual(reconcile({ base, data }, remote, true).data, { ...data, campaign })
  const pending = reconcile({ base, data: { custom: { runner } } }, remote)
  assert.deepEqual(pending.conflicts, [])
  assert.deepEqual(pending.data, result.data)
})

test('Style ownership and independent printing edits survive either choice of a conflicting save', () => {
  const a = 'overdrive_switchboard', b = 'overdrive_probe', c = 'overdrive_index'
  const base = { user: 'player', version: 1, data: {
    cardStyles: { unlocked: [a], equipped: [a] }, cardBack: 'Trace' as const,
  } }
  const data = { cardStyles: { unlocked: [a, b], equipped: [b] }, cardBack: 'Classic' as const }
  const remote = { ...base, version: 2, data: {
    cardStyles: { unlocked: [a, c], equipped: [a, c] }, cardBack: 'Orbit' as const,
  } }
  for (const keepLocal of [false, true]) {
    const result = reconcile({ base, data }, remote, keepLocal)
    assert.equal(result.conflicts.length, 1)
    assert.equal(result.data.cardBack, keepLocal ? 'Classic' : 'Orbit')
    assert.deepEqual(new Set(result.data.cardStyles!.unlocked), new Set([a, b, c]))
    assert.deepEqual(new Set(result.data.cardStyles!.equipped), new Set([b, c]))
  }
  // A previously opened tab saves a deck with no knowledge of styles.
  const earlier = reconcile({ base, data: { custom: { runner } } }, remote)
  assert.deepEqual(earlier.data.cardStyles, remote.data.cardStyles)
})

test('Profile artwork merges per choice, including edits from tabs that predate personalization', () => {
  const base = { user: 'player', version: 1, data: { portrait: 'Koi', playmat: 'Plain' as const } }
  const remote = { ...base, version: 2, data: { ...base.data, portrait: 'Orbit', banner: 'Dawn' as const } }
  const result = reconcile({ base, data: { playmat: 'Default' } }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.equal(result.data.portrait, 'Orbit')
  assert.equal(result.data.banner, 'Dawn')
  assert.equal(result.data.playmat, 'Default')
  const conflict = reconcile({ base, data: { portrait: 'Vault' } }, remote, true)
  assert.equal(conflict.conflicts.length, 1)
  assert.equal(conflict.data.portrait, 'Vault')
  assert.equal(conflict.data.banner, 'Dawn')
})

test('Animation sync keeps independent edits and distinguishes a reset from an older client', () => {
  const base = { user: 'player', version: 1, data: { cardAnimations: { sure_gamble: 'Chip toss' } } } as const
  const remote = { ...base, version: 2, data: { cardAnimations: {
    sure_gamble: 'Chip toss', hedge_fund: 'Vault lock',
  } } } as const
  const reset = { base, data: { cardAnimations: {} } }
  const result = reconcile(reset, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data.cardAnimations, { hedge_fund: 'Vault lock' })
  assert.deepEqual(reconcile({ base, data: {} }, remote).data.cardAnimations, remote.data.cardAnimations)

  const other = { ...remote, data: { cardAnimations: { ...remote.data.cardAnimations, sure_gamble: 'High cards' } } } as const
  const conflict = reconcile(reset, other, true)
  assert.deepEqual(conflict.conflicts, [{ local: 'Sure Gamble · Standard reveal', remote: 'Sure Gamble · High cards' }])
  assert.deepEqual(conflict.data.cardAnimations, { hedge_fund: 'Vault lock' })
  assert.deepEqual(reconcile(reset, other).data.cardAnimations, other.data.cardAnimations)
})
