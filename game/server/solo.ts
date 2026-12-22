import { randomInt } from 'node:crypto'
import { puzzlePlan } from '../puzzles/moves.ts'
import { availableRunners, signaturesFor } from '../heist/roster.ts'
import { equipmentFor, runnerFor, validGear, validSideboard } from '../heist/kits.ts'
import { chooseLender, isContact } from '../heist/contacts.ts'
import { nextChoices } from '../heist/routes.ts'
import { ended, planHeist, validCollection, recruited, supplyFor, emptyCollection, heistEdition, heistLevel, jobName, leadsFor, nextHeist, offers, raidCount, usesEquipment, validSecurity, type Heist, type Prep } from '../heist/model.ts'
import { drawOpponent } from '../heist/corp.ts'
import { heistDeal } from '../heist/setup.ts'
import { bots, canPair, library } from '../lists.ts'
import { skirmishTitle } from '../matchSearch.ts'
import { legacyAdaptiveLevel, campaignId, difficulty, isSkirmish, levels, rival, sides } from '../protocol.ts'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { chapterCount, getChapter } from '../story/index.ts'
import { course, lessonFor } from '../story/course.ts'
import { lessons } from '../story/lessons.ts'
import type { Side } from '../types.ts'
import type { Limits } from './limits.ts'
import type { MatchStore, MatchOptions } from './matchStore.ts'
import { id, matchChoices, priorChoices, rewindRestriction, skirmishBot, type Match, type PracticeMatch, type Seat } from './model.ts'
import { check, cleanDeck, identifier, isRecord, selectCardBack, selectPrintings, selectSide, type Fields } from './validation.ts'

export { skirmishBot }

// Players can inspect every Skirmish list. Only fixed Hard uses it to plan.
export function practiceOpponentList(m: PracticeMatch, side: Side) {
  if (!skirmishBot(m, side) || m.level !== levels.indexOf('hard')) return
  return m.seats[rival(side)].deck?.cards
}

function seatsFor(side: Side, player: Seat, bot: Seat) {
  return side === 'corp' ? { corp: player, runner: bot } : { corp: bot, runner: player }
}

// Puzzle decks describe a position and need not be legal constructed lists.
// Only checked publications may enter this branch. Existing seats retain
// their snapshot even after the author revokes the grant for new attempts.
async function startPuzzle(store: MatchStore, quota: Limits, player: Seat, { puzzle: id, puzzleKey, restartPuzzle }: Fields, pace: Pick<MatchOptions, 'opponentSteps'>) {
  check(identifier(id), 'Unknown puzzle')
  const existing = await store.puzzleAttempt(player.owner, id)
  // Keep the result available for review until the solver asks to restart
  // this specific attempt. A stale tab returns to the newer attempt.
  if (existing) {
    if (restartPuzzle !== existing) return { value: existing }
    // Lock the result before deciding, in case another tab just rewound.
    const attempt = await store.get('matches', existing)
    if (!rewindRestriction(attempt)) return { value: existing }
  }
  const edition = isCommunityPuzzle(id) ? await store.readEdition(player.owner, id, puzzleKey) : undefined
  const puzzle = edition?.definition ?? await store.getPuzzle(id)
  check(puzzle, 'Unknown puzzle')
  await quota.start(player.owner)
  const decks = puzzleDecks(puzzle)
  player.deck = decks[puzzle.side]
  const bot = { owner: 'AI', ready: true, name: difficulty[2], deck: decks[rival(puzzle.side)] }
  const tieBreak = puzzle.alternatives?.length ? randomInt(1 + puzzle.alternatives.length) : 0
  const match = await store.create(seatsFor(puzzle.side, player, bot), puzzle.title, {
    puzzle: id, seed: puzzleSeed(puzzle), level: 2, ...pace,
    puzzlePlan: puzzlePlan(puzzle, tieBreak),
  }, { ...puzzle, id })
  if (edition) await store.recordEdition(match.id, edition)
  return { match, value: match.id }
}

// Permanent unlocks live with the player's solo profile. Only the server
// chooses the package and carries earned loot from one board to the next.
async function startHeist(store: MatchStore, quota: Limits, player: Seat, p: unknown, pace: Pick<MatchOptions, 'opponentSteps'>) {
  check(isRecord(p))
  check(p.division === undefined, 'The Corp identity is drawn at entry.')
  check(p.suppliers === undefined && p.kitCount === undefined && p.guests === undefined, 'Sideboard contacts and kits come from your collection.')
  const latest = await store.latestHeist(player.owner)
  let heist: Heist, heistSeed: string
  if (p.previous !== undefined) {
    check(latest && latest.id === p.previous, 'Open the latest job to continue this heist.')
    const prev = await store.get('matches', latest.id)
    check(prev.heist && !prev.heistAbandoned && prev.winner && !ended(prev) && prev.heistSeed, 'This job cannot advance.')
    if (prev.winner === 'runner')
      check(typeof p.reward === 'string' && offers(prev.heist).includes(p.reward), 'Choose a reward from this job.')
    else check(p.reward === undefined, 'No loot recovered on this job.')
    check(p.runner === undefined && p.corp === undefined, 'Identities stay fixed for a heist.')
    check(p.signature === undefined, 'Your starting signature stays fixed for this heist.')
    check(p.contact === undefined && p.lender === undefined && p.collection === undefined, 'Choose your contact before the first raid.')
    const { focus } = p
    check(focus === undefined || (prev.heist.edition === 2 && typeof focus === 'string' &&
      (focus === prev.heist.signature || prev.heist.loot.includes(focus) || focus === p.reward)),
    'Refit around your signature or a card you took on this heist.')
    if (prev.heist.sites && prev.heist.stage < raidCount(prev.heist))
      check(nextChoices(prev.heist).some(site => site.job === p.job), 'Choose a reachable site.')
    else check(p.job === undefined, 'This job has a fixed destination.')
    heist = nextHeist(prev.heist, p.reward, focus, p.job as Prep | undefined)
    if (p.lead !== undefined) {
      check((heist.edition ?? 1) >= 16 && typeof p.lead === 'string' && leadsFor(heist).includes(p.lead),
        'Choose your starting signature or a kit recovered on this heist as your lead.')
      heist.lead = p.lead
    }
    if (usesEquipment(heist) && heist.job === 'hq') {
      const gear = p.gear
      check(validGear(gear, heist), 'Choose two different slots. Pick a breaker and either a tool or another ice class.')
      // Slot order cannot be used to manipulate the shuffle.
      heist.gear = equipmentFor(heist).filter(id => gear.includes(id))
    }
    heistSeed = prev.heistSeed
  } else {
    check(p.edition === heistEdition, 'Reload Trace Seven to use the updated heist decks.')
    check(p.lead === undefined, 'Your starting signature leads the first raid.')
    const { signature, security, job, attempt } = p
    check(typeof signature === 'string', 'Choose a heist signature.')
    check(validSecurity(security))
    check(typeof attempt === 'number' && Number.isSafeInteger(attempt) && attempt > 0)
    // Abandoning discards only the unbanked attempt. Repeating its
    // number keeps the same route, but gets a new server-owned deal.
    check(!latest || (latest.heistAbandoned
      ? attempt >= latest.heist!.attempt
      : ended(latest) && attempt > latest.heist!.attempt), 'Finish your current heist first.')
    const { contact, collection, lender } = p
    if (contact !== undefined || lender !== undefined || collection !== undefined) {
      // Guest unlocks live with the local profile. Validate the contact
      // and the loan independently, even when the route is open.
      check(validCollection(collection) && attempt > 1 && attempt === collection.attempts + 1,
        'Use the collection from your last heist.')
      check(contact === undefined || (isContact(contact) && recruited(collection, contact)), 'Invite an unlocked contact.')
      check(lender === undefined || (isContact(lender) && recruited(collection, lender) &&
        chooseLender(collection, contact, lender) === lender), 'Open an outpost to borrow on another route.')
      heist = { ...planHeist(signature, security, collection, job as Prep, contact), ...supplyFor(collection) }
      const selected = chooseLender(collection, contact, lender)
      if (selected) heist.lender = selected
    } else {
      heist = { ...planHeist(signature, security, attempt, job as Prep), ...supplyFor(emptyCollection) }
    }
    const saved = validCollection(collection) ? collection : emptyCollection
    check(job === heist.job, 'Choose a site on the current route.')
    if (p.runner !== undefined) {
      const runner = availableRunners(saved).find(id => id === p.runner)
      check(runner, attempt === 1 ? 'Zahya leads your first heist.' : 'Recruit this Runner at the Safehouse first.')
      heist.runner = runner
    }
    check(signaturesFor(saved, heist.runner!).includes(signature),
      'Choose a signature from your collection for this faction.')
    check(p.corp === undefined, 'The Corp is drawn when you enter your first raid. Reload to start.')
    heistSeed = id()
    Object.assign(heist, drawOpponent(heistSeed, saved, latest?.heist?.corp))
  }
  if ((heist.edition ?? 0) < 14 && heist.job === 'relay' && p.gear !== undefined) {
    const loan = p.gear
    check(Array.isArray(loan) && loan.length === 1 && runnerFor(heist).breakers.includes(loan[0]),
      'Borrow one of your own icebreakers at Relay.')
    heist.gear = [loan[0]]
  } else if (heist.job !== 'hq') check(p.gear === undefined, 'Choose tools before headquarters.')
  if (p.sideboard !== undefined) {
    check(validSideboard(p.sideboard, heist), 'Choose six cards available on this heist within their copy limits.')
    heist.sideboard = p.sideboard
  }
  await quota.start(player.owner)
  const { corp, runner, setup } = heistDeal(heist, heistSeed)
  const level = heistLevel(heist)
  player.deck = runner
  const bot = { owner: 'AI', ready: true, name: difficulty[level], deck: corp }
  const match = await store.create({ runner: player, corp: bot }, 'Heist · ' + jobName(heist), {
    // Latest heist is ordered by start time, including retries of the
    // same attempt. Keep that order even if two starts share a millisecond.
    at: Math.max(Date.now(), (latest?.at ?? 0) + 1),
    heist, heistSeed, setup, level, ...pace,
  })
  return { match, value: match.id }
}

// Older guest clients and archived seats may still carry personal designs.
// Use the current session's account status, leaving the original deal alone.
async function soloAppearance(store: MatchStore, seat: Seat, choices: Fields) {
  // Printing preferences are free, including for guests. The actual
  // deck is assigned later and determines which pins the match keeps.
  if (choices.printings !== undefined) seat.printings = selectPrintings(choices.printings)
  if (!seat.account) {
    delete seat.cardBack
    delete seat.cardAnimations
    return
  }
  if (choices.cardBack !== undefined) seat.cardBack = selectCardBack(choices.cardBack)
  seat.cardAnimations = await store.selectCardAnimations(seat.owner,
    choices.cardAnimations === undefined ? seat.cardAnimations : choices.cardAnimations)
}

// Apply the client's pace preference only on a new deal. Resuming a
// puzzle or another saved board keeps the table's own setting.
function paceOptions(p: Fields): Pick<MatchOptions, 'opponentSteps'> {
  check(p.opponentSteps === undefined || typeof p.opponentSteps === 'boolean')
  return p.opponentSteps ? { opponentSteps: true } : {}
}

export async function startSolo(store: MatchStore, quota: Limits, player: Seat, p: Fields) {
  await soloAppearance(store, player, p)
  const pace = paceOptions(p)
  if (p.heist !== undefined) return startHeist(store, quota, player, p.heist, pace)
  if (p.puzzle !== undefined) return startPuzzle(store, quota, player, p, pace)

  const { chapter } = p
  // A tab opened before retirement may still request Adaptive.
  const level = p.level === legacyAdaptiveLevel && p.runId !== 'lessons' ? 1 : p.level
  check(typeof level === 'number' && Number.isInteger(level) && level >= 0 && level < levels.length)
  check(chapter === undefined || (typeof chapter === 'number' && Number.isInteger(chapter) && chapter >= 1 && chapter <= chapterCount))
  let side = selectSide(p.side)
  let deck = p.deck
  let enemy = typeof p.enemy === 'string' ? bots[p.enemy] : p.enemy
  let title = skirmishTitle(level)
  const options: MatchOptions = {}

  if (p.runId === 'lessons') {
    const exercise = p.lesson === undefined ? lessonFor(side, chapter) : course.find(e => e.key === p.lesson)
    check(exercise && exercise.side === side && (chapter === undefined || chapter === exercise.chapter),
      'No lesson for this setup')
    title = exercise.name
    options.runId = 'lessons'
    options.lesson = exercise.key
    const lesson = lessons[exercise.key]
    const setup = exercise.setup ?? getChapter(exercise.chapter)
    if (exercise.chapter) {
      options.chapter = exercise.chapter
      options.campaign = campaignId
      options.storyFlags = {}
    }
    if (setup !== 'starter' && !lesson.decksOnly) {
      options.mission = setup.mission
      options.fullGame = setup.fullGame
    }
    deck = library[setup === 'starter' ? 'starter-' + side : setup.deck]
    const base = library[setup === 'starter' ? 'starter-' + rival(side) : setup.enemyDeck]
    enemy = lesson.opponent?.(base) ?? base
  } else if (chapter !== undefined) {
    options.storyFlags = priorChoices(chapter, isRecord(p.flags) ? p.flags : undefined)
    const c = getChapter(chapter, options.storyFlags)
    options.chapter = chapter
    options.campaign = campaignId
    options.mission = c.mission
    options.fullGame = c.fullGame
    check(p.runId === undefined || identifier(p.runId))
    options.runId = p.runId
    side = c.side
    deck = deck || library[c.deck]
    enemy = library[c.enemyDeck]
    title = c.title
  }

  check(isRecord(enemy) && enemy.side === rival(side), 'Choose an opponent deck for the other side')
  player.deck = cleanDeck(deck, side)
  const botDeck = cleanDeck(enemy, rival(side))
  check(canPair(player.deck, botDeck), 'Pick matching introductory or constructed decks')
  const bot: Seat = { owner: 'AI', ready: true, name: difficulty[level], deck: botDeck }
  await quota.start(player.owner)
  const match = await store.create(seatsFor(side, player, bot), title, { ...options, level, ...pace })
  return { match, value: match.id }
}

export async function soloRematch(store: MatchStore, quota: Limits, m: Match, side: Side, player: Seat, p: Fields) {
  check(!m.heist, 'Continue from the heist briefing.')
  // Replays keep the original lists. A retry of an old six-point chapter
  // needs the current lists to match its opening position and win condition.
  const seats = { ...m.seats }
  // A player may have registered since this game was dealt.
  seats[side] = { ...seats[side], printings: m.printings, account: player.account, name: player.account ? player.name : seats[side].name }
  await soloAppearance(store, seats[side], p)
  const storyFlags = matchChoices(m)
  const c = m.campaign === campaignId && m.chapter ? getChapter(m.chapter, storyFlags) : undefined
  if (c && seats.corp.deck?.format === 'starter') {
    for (const side of sides)
      seats[side] = { ...seats[side], deck: library[side === c.side ? c.deck : c.enemyDeck] }
  }
  for (const side of sides) cleanDeck(seats[side].deck, side)
  await quota.start(seats[side].owner)
  const title = isSkirmish(m) && m.level !== undefined ? skirmishTitle(m.level) : m.title
  const match = await store.create(seats, title, {
    ...paceOptions(p),
    level: m.level,
    chapter: m.chapter,
    campaign: m.campaign,
    runId: m.runId === 'lessons' ? 'lessons' : m.chapter ? 'practice' : undefined,
    storyFlags,
    mission: m.mission,
    fullGame: c?.fullGame ?? m.fullGame,
    lesson: m.runId === 'lessons' ? m.lesson : undefined,
  })
  return { match, value: match.id }
}
