// Development-only inventory. TypeScript owns scenario selection and shipped
// content. Rust owns all verdicts about definitions, admission and opening.
import assert from 'node:assert/strict'
import { selectSetup } from '../story/setup.ts'
import { spawnSync } from 'node:child_process'
import { cardLegality, cards, deckCopies, fixedList, formatId, formats, validate } from '../catalog.ts'
import { samples, take } from './deal.mjs'
import { historyPools } from '../formatHistory.ts'
import { bots, canPair, library, sparringSets } from '../lists.ts'
import { puzzles } from '../puzzles/index.ts'
import { campaign, seats } from './campaign.mjs'
import { getChapter, scenarioFor } from '../story/index.ts'
import { course } from '../story/course.ts'
import { lessons } from '../story/lessons.ts'

const unique = values => [...new Set(values)].sort()
const names = deck => [deck.identity, ...Object.keys(deck.cards)]
const formatIds = unique([
  ...Object.keys(formats),
  ...historyPools.flatMap(pool => ['', ...pool.lists].map(list => formatId(pool, list))),
])
// Like native/rooms/deck.rs clean(), strip coaching, publication and editor fields.
const deck = ({ name, side, format, identity, cards }) => ({ name, side, format, identity, cards })
const registrations = Object.fromEntries(Object.entries(library).map(([key, d]) => [key, deck(d)]))

// Apply the lesson's own opponent edit after selecting
// the default chapter. Keep the stock list in the AI library unchanged.
const exercises = course.map(({ key, side, setup, chapter }) => {
  const base = setup ?? getChapter(chapter)
  const lists = base === 'starter' ? { corp: 'starter-corp', runner: 'starter-runner' }
    : seats(side, base.deck, base.enemyDeck)
  const lesson = lessons[key]
  if (lesson.opponent) {
    const enemy = side === 'corp' ? 'runner' : 'corp'
    const preset = lesson.opponent(library[lists[enemy]])
    lists[enemy] = 'lesson/' + key
    registrations[lists[enemy]] = deck(preset)
  }
  const mission = base === 'starter' || lesson.decksOnly ? undefined : base.mission
  return { key, side, mission, ...lists }
})
const prints = unique([
  ...Object.getOwnPropertyNames(cards), ...Object.values(registrations).flatMap(names),
])
// Test actual mission setup separately from card coverage. This includes
// each private deal, face-down server, and the next random draw position.
const chapters = campaign()
const cases = [...chapters, ...exercises].map(({ corp, runner, mission, fullGame, key }) => ({
  seed: key ? lessons[key].seed : 'campaign-coverage', corp, runner,
  ...scenarioFor({ mission, fullGame, setup: key ? lessons[key].setup : undefined }),
}))
const binary = process.env.TRACE7_COVERAGE_DRIVER
const probe = spawnSync(binary || 'cargo', binary ? [] : ['run', '--locked', '--quiet', '-p', 'trace7-live',
  '--features', 'manual', '--example', 'coverage'], {
  cwd: new URL('.', import.meta.url),
  input: JSON.stringify({ prints, formats: formatIds, decks: registrations, cases, puzzles }),
  stdio: ['pipe', 'pipe', 'inherit'], maxBuffer: 16 * 1024 * 1024,
})
if (probe.status) process.exit(probe.status)
if (probe.error) throw probe.error
if (probe.signal) throw Error('Coverage process stopped by ' + probe.signal)
const native = JSON.parse(probe.stdout)
const missing = new Set([...native.missing, ...native.unknown])

function coverage(ids) {
  const keys = unique(ids)
  const gaps = keys.filter(id => missing.has(id))
  const identities = keys.filter(id => cards[id]?.type === 'identity')
  const missingIdentities = identities.filter(id => missing.has(id))
  return { total: keys.length, defined: keys.length - gaps.length, identities: identities.length,
    definedIdentities: identities.length - missingIdentities.length, missing: gaps, missingIdentities }
}

const decks = Object.fromEntries(Object.entries(registrations).map(([key, d]) => [key, {
  side: d.side, identity: d.identity, format: d.format, ...coverage(names(d)),
  validInTypeScript: validate(d).length === 0, ...native.decks[key],
}]))
const opened = (corp, runner) => native.pairs[corp]?.[runner]?.opened === true
function checkSetup(setup) {
  const { corp, runner } = setup
  return { ...setup, ...coverage([...names(registrations[corp]), ...names(registrations[runner])]),
    decksOpen: opened(corp, runner) }
}

const presets = Object.keys(bots).sort()
const pairable = presets.filter(c => bots[c].side === 'corp').flatMap(c =>
  presets.filter(r => canPair(bots[c], bots[r])).map(r => [c, r]))
const openedPairs = pairable.filter(([c, r]) => opened(c, r))
const openingFailures = pairable.filter(([c, r]) =>
  decks[c].registered && decks[r].registered && !opened(c, r))
  .map(([corp, runner]) => ({ corp, runner, error: native.pairs[corp][runner].error }))

function libraryStats(keys) {
  const registered = keys.filter(k => decks[k].registered)
  const included = new Set(keys)
  const within = ([c, r]) => included.has(c) && included.has(r)
  return { total: keys.length, registered: registered.length,
    compatiblePairs: pairable.filter(within).length, deals: openedPairs.filter(within).length,
    corp: registered.filter(k => decks[k].side === 'corp').length,
    runner: registered.filter(k => decks[k].side === 'runner').length }
}

const pools = Object.fromEntries(formatIds.map(format => {
  const keys = presets.filter(k => decks[k].format === format)
  // Fixed identities have no format tags. Only the actual list is permitted.
  const ids = fixedList(format) ? keys.flatMap(k => names(bots[k]))
    : Object.values(cards).filter(c => cardLegality(c, format) === 'legal').map(c => c.id)
  return [format, { recognized: native.formats[format], ...coverage(ids), library: libraryStats(keys) }]
}))
function checkOpening(item, index) {
  const result = checkSetup(item)
  const { corp, runner, mission, setup, seed } = cases[index]
  const actual = native.cases[index]
  if (!result.decksOpen) return result
  const label = JSON.stringify(item)
  assert(!actual.error, JSON.stringify([item, actual.error]))
  assert.equal(actual.mission?.id, mission, label)
  const lists = { corp: registrations[corp], runner: registrations[runner] }
  const stream = samples(seed)
  const plan = setup ?? (mission && selectSetup(mission, lists.corp, lists.runner, stream.random)) ?? {}
  const ids = pile => pile.map(([id]) => id)
  const sites = plan.servers ?? []
  for (const [site, root, ice] of actual.servers) {
    const expected = sites.find(s => s.id === site)
    assert.deepEqual(ids(ice), expected?.ice ?? [], label)
    assert.deepEqual(ids(root), expected?.root ?? [], label)
  }
  for (const site of sites) assert(actual.servers.some(([id]) => id === site.id), label)
  assert.deepEqual(ids(actual.rig), plan.rig ?? [], label)
  const handles = new Set()
  for (const side of ['corp', 'runner']) {
    const [deck, hand, discard] = actual[side]
    const placements = side === 'runner' ? actual.rig : actual.servers.flatMap(([, root, ice]) => [...root, ...ice])
    const pieces = [...deck, ...hand, ...discard, ...placements]
    for (const [, handle] of pieces) {
      assert.ok(handle && !handles.has(handle), 'Missing or duplicate copy in ' + label)
      handles.add(handle)
    }
    const expected = stream.shuffle(deckCopies(lists[side].cards))
    const heap = plan[side]?.discard ?? []
    const pinned = plan[side]?.hand ?? []
    take(expected, [...ids(placements), ...heap, ...pinned], label)
    assert.deepEqual(ids(discard), heap, label)
    assert.deepEqual([...ids(hand), ...ids(deck)], [...pinned, ...expected], label)
    assert.equal(hand.length, 5, label)
  }
  assert.equal(actual.index, stream.index, label)
  return { ...result, openingMatched: true }
}
const story = chapters.map(checkOpening)
const lessonReports = exercises.map((item, index) => checkOpening(item, chapters.length + index))
// Use the same recursive inventory as the native editor for hosted and scored cards.
assert.equal(native.puzzles.length, puzzles.length)
const puzzlePositions = puzzles.map(({ id, side }, i) => {
  for (const print of native.puzzles[i]) assert.ok(cards[print], id + ' unknown print ' + print)
  return { id, side, ...coverage(native.puzzles[i]) }
})
const groups = { library: presets.map(k => decks[k]), story, lessons: lessonReports, puzzles: puzzlePositions }
function impact(id) {
  const affected = Object.entries(groups).map(([group, cases]) => {
    const blocked = cases.filter(c => c.missing.includes(id))
    return [group, { blocked: blocked.length, lastGap: blocked.filter(c => c.missing.length === 1).length }]
  })
  return { id, side: cards[id]?.side, kind: cards[id]?.type, ...Object.fromEntries(affected) }
}
const priorities = [...missing].sort().map(impact).filter(p => Object.keys(groups).some(k => p[k].blocked))
const ai = { ...libraryStats(presets), presets, openedPairs, openingFailures,
  sparring: Object.fromEntries(Object.entries(sparringSets).map(([name, rows]) => [name, libraryStats(Object.keys(rows))])) }

const report = { catalog: coverage(prints), unknown: native.unknown, formats: pools,
  decks, ai, story, lessons: lessonReports, puzzles: puzzlePositions, priorities }

if (process.argv.includes('--summary')) {
  console.log('Prints including identities   Defined     Identities  Decks       Deals')
  for (const [name, pool] of [['catalog', report.catalog], ...Object.keys(formats).map(f => [f, pools[f]])]) {
    const lists = pool.library ?? ai
    console.log(name.padEnd(28), (pool.defined + '/' + pool.total).padEnd(11),
      (pool.definedIdentities + '/' + pool.identities).padEnd(11),
      (lists.registered + '/' + lists.total).padEnd(11), lists.deals + '/' + lists.compatiblePairs)
  }
  console.log('Unrecognized formats', formatIds.filter(f => !pools[f].recognized).length, 'of', formatIds.length)
  console.log('Deck validation disagreements', presets.filter(k => decks[k].valid !== decks[k].validInTypeScript).length)
  console.log('Registered pairs that failed to open', openingFailures.length)
  console.log('Story openings matched', story.filter(s => s.openingMatched).length, 'of', story.length)
  console.log('Lesson openings matched', lessonReports.filter(s => s.openingMatched).length, 'of', lessonReports.length)
  console.log('Complete puzzle inventories', puzzlePositions.filter(s => !s.missing.length).length, 'of', puzzlePositions.length)
  for (const group of Object.keys(groups)) {
    const top = priorities.filter(p => p[group].blocked)
      .sort((a, b) => b[group].blocked - a[group].blocked).slice(0, 5)
    console.log(group, top.map(p => p.id + ' (' + p[group].blocked + ')').join(', '))
  }
} else {
  console.log(JSON.stringify(report))
}

if (process.argv.includes('--require-all')) {
  assert.deepEqual(report.catalog.missing, [], 'Missing card definitions')
  assert.deepEqual(formatIds.filter(f => !pools[f].recognized), [], 'Unrecognized formats')
  assert.deepEqual(presets.filter(k => decks[k].valid !== decks[k].validInTypeScript), [], 'Deck validity')
  assert.equal(ai.registered, ai.total, 'Skirmish registration')
  assert.deepEqual(openingFailures, [], 'Skirmish opening')
  for (const item of [...story, ...lessonReports]) assert.ok(item.openingMatched, JSON.stringify(item))
  for (const puzzle of puzzlePositions) assert.deepEqual(puzzle.missing, [], puzzle.id)
}
