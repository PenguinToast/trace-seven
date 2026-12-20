import test from 'node:test'
import assert from 'node:assert/strict'
import { language } from '../../ui/i18n/translator.ts'
import zhPack from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { library } from '../../lists.ts'
import { editDeckLabel, labelColor, newLabelId, readDeckPrefs, validDeckPrefs, type DeckPreferences, type DeckPrefs } from '../../deckOrganization.ts'
import { fresh } from '../../ui/campaign/save.ts'
import type { Library } from '../../ui/deckPicker.tsx'
import { reconcile } from '../../ui/profile.ts'

const corp = library['spar-hb']
const runner = library['spar-anarch']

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

test('Old backups migrate consistently and merge by membership, independently of flags and recent choices', () => {
  const id = 'c'.repeat(64), custom = { [id]: runner }
  const base = { user: 'player', version: 1, data: { custom,
    deckOrganization: { [id]: { favorite: true, recent: 100, labels: ['Test', 'League'] } } } }
  const data = { custom, deckOrganization: { [id]: { recent: 300, labels: ['League', 'Paris'] } } }
  const remote = { ...base, version: 2, data: { custom,
    deckOrganization: { [id]: { favorite: true, archived: true, recent: 200, labels: ['Test', 'Friends'] } } } }
  const merged = reconcile({ base, data }, remote)
  assert.deepEqual(merged.conflicts, [])
  assert.deepEqual(merged.data.deckPrefs, readDeckPrefs({
    deckOrganization: { [id]: { recent: 300, archived: true, labels: ['Friends', 'Paris'] } },
  }))
  assert.deepEqual(reconcile({ base, data: { custom } }, remote).data.deckPrefs, readDeckPrefs(remote.data))
  assert.deepEqual(reconcile({ base, data: { custom: {} } }, remote).data.deckPrefs, { decks: {}, labels: {} })
})

const primary = 'spar-anarch', other = 'spar-hb'
const legacy: DeckPreferences = {
  deckOrganization: { [primary]: { labels: ['League'] } },
  deckLabelColors: { ':league': 'purple' },
}
const migrated = readDeckPrefs(legacy)!
const [league] = migrated.decks[primary].labels!

test('Legacy spellings share a stable ID and color across upgrades, devices and renamed archived decks', () => {
  const archived = 'f'.repeat(64)
  const flags = { archived: true, favorite: true, recent: 700 }
  const prefs = readDeckPrefs({ ...legacy, deckOrganization: {
    [archived]: { ...flags, labels: ['ＬＥＡＧＵＥ'] },
    [primary]: { labels: ['League'] },
    [other]: { labels: ['Test', 'league'] },
  } })!
  assert.equal(labelColor('League'), 'yellow')
  assert.equal(labelColor('東京 👩‍🚀'), 'pink')
  assert.deepEqual(prefs.decks[archived], { ...flags, labels: [league] })
  assert.equal(prefs.labels[league].color, 'purple')
  assert.equal(editDeckLabel(prefs, league, 'ＴＥＳＴ', 'pink'), prefs)
  assert.equal(editDeckLabel(prefs, 'missing', 'New', 'pink'), prefs)
  const upper = editDeckLabel(prefs, league, 'LEAGUE', 'blue')
  const renamed = editDeckLabel(upper, league, 'Friends', 'pink')
  assert.equal(renamed.decks, prefs.decks)
  assert.deepEqual(renamed.labels[league], { name: 'Friends', color: 'pink' })
  const removed = editDeckLabel(renamed, league, null, 'pink')
  assert.deepEqual(removed.decks[archived], flags)
  assert.deepEqual(removed.deleted, [league])
  assert.equal(removed.labels[league], undefined)
})

// Either device may sync first. Both paths must work after serializing a
// disconnected tab's pending edits and its last acknowledged revision.
function reconnect(before: DeckPreferences, a: DeckPreferences, b: DeckPreferences) {
  return [[a, b], [b, a]].map(([data, remote]) => {
    const base = { user: 'player', version: 1, data: before }
    const result = reconcile(JSON.parse(JSON.stringify({ base, data })), { ...base, version: 2, data: remote })
    assert.deepEqual(result.conflicts, [])
    assert.ok(validDeckPrefs(result.data.deckPrefs))
    return result.data.deckPrefs
  })
}

test('Offline assignment, unassignment and recoloring follow a rename in either sync order', () => {
  const renamed = editDeckLabel(migrated, league, 'Friday', 'purple')
  const moved: DeckPrefs = {
    labels: { [league]: { name: 'League', color: 'blue' } },
    decks: { [other]: { favorite: true, labels: [league] } },
  }
  for (const result of reconnect({ deckPrefs: migrated }, { deckPrefs: renamed }, { deckPrefs: moved })) {
    assert.deepEqual(result.labels, { [league]: { name: 'Friday', color: 'blue' } })
    assert.deepEqual(result.decks, moved.decks)
  }
})

test('A pending name-based backup follows a modern rename and cannot undo a modern deletion', () => {
  const pending = { ...legacy, deckOrganization: {
    [other]: { favorite: true, labels: ['ＬＥＡＧＵＥ'] }, ...legacy.deckOrganization,
  } }
  for (const to of ['Friday', null]) {
    const updated = editDeckLabel(migrated, league, to, 'mint')
    for (const result of reconnect(legacy, pending, { deckPrefs: updated })) {
      assert.deepEqual(result.labels, updated.labels)
      assert.deepEqual(result.decks[other], to ? { favorite: true, labels: [league] } : { favorite: true })
    }
  }
})

test('Global deletion wins over stale assignment and edits, even if a new label has the same name', () => {
  const retired = editDeckLabel(migrated, league, null, 'purple')
  const freshId = newLabelId()
  const recreated: DeckPrefs = {
    ...retired, labels: { [freshId]: migrated.labels[league] }, decks: { [primary]: { labels: [freshId] } },
  }
  const pending = editDeckLabel(migrated, league, 'Offline rename', 'orange')
  const offline = { ...pending, decks: { ...pending.decks, [other]: { favorite: true, labels: [league] } } }
  for (const updated of [retired, recreated]) {
    // Also cover a lost acknowledgment: the old ID is absent from the
    // disconnected device's baseline but the other device has deleted it.
    for (const base of [{ deckPrefs: migrated }, {}]) {
      for (const result of reconnect(base, { deckPrefs: updated }, { deckPrefs: offline })) {
        assert.deepEqual(result, { ...updated, decks: { ...updated.decks, [other]: { favorite: true } } })
      }
    }
  }
})

test('Unassigning the last deck does not cancel a concurrent assignment to another deck', () => {
  const unassigned = { decks: {}, labels: {} }
  const assigned = { ...migrated, decks: { ...migrated.decks, [other]: { labels: [league] } } }
  for (const result of reconnect({ deckPrefs: migrated }, { deckPrefs: unassigned }, { deckPrefs: assigned })) {
    assert.deepEqual(result.decks, { [other]: { labels: [league] } })
    assert.deepEqual(result.labels, migrated.labels)
  }
})

test('When disconnected devices choose the same name, distinct IDs retain their own memberships', () => {
  const id = newLabelId()
  const name = 'a'.repeat(27) + '👩abc'
  const renamed = editDeckLabel(migrated, league, name, 'pink')
  const created: DeckPrefs = {
    decks: { ...migrated.decks, [other]: { labels: [id] } },
    labels: { ...migrated.labels, [id]: { name, color: 'mint' } },
  }
  for (const result of reconnect({ deckPrefs: migrated }, { deckPrefs: renamed }, { deckPrefs: created })) {
    assert.deepEqual(result.decks, created.decks)
    assert.equal(result.labels[league].color, 'pink')
    assert.equal(result.labels[id].color, 'mint')
    assert.deepEqual(new Set(Object.values(result.labels).map(l => l.name)), new Set([name, 'a'.repeat(27) + ' (2)']))
  }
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
