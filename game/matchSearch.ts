import { winCondition } from './outcomes.ts'
import { catalogKey } from './engine/messageFormat.ts'
import { cards } from './catalog.ts'
import { difficulty, isSkirmish, openExpired, playerName, retiredChapter, type Brief } from './protocol.ts'
import { isCommunityPuzzle } from './puzzles/author.ts'
import { getChapter } from './story/index.ts'
import { exercise } from './story/course.ts'
import { jobName, type Heist } from './heist/model.ts'
import { normalize } from './searchText.ts'

// Older Audit trail matches stored the name of the site they replaced.
export function heistTitle(h: Heist, t: (label: string) => string) {
  return t('Heist') + ' · ' + t(jobName(h))
}

export function skirmishTitle(level: number, t: (label: string) => string = label => label) {
  return t('Skirmish') + ' · ' + t(difficulty[level])
}

export function matchTitle(b: Brief, t?: (label: string) => string) {
  // Older Skirmishes saved "Practice" in the title. Derive both labels
  // from the setup, leaving room names and titles without a level alone.
  if (isSkirmish(b) && b.level !== undefined) return skirmishTitle(b.level, t)
  if (retiredChapter(b)) return 'The Last Address · ' + b.title
  if (b.runId === 'lessons') return exercise(b)?.name ?? b.title
  return b.chapter ? getChapter(b.chapter, b.storyFlags).title : b.title
}

function matchChapter(game: Brief) {
  return game.runId !== 'lessons' && game.chapter && !retiredChapter(game)
    ? getChapter(game.chapter, game.storyFlags) : undefined
}

// A native solo brief includes the bot as an unregistered seat. Only rooms
// have player-supplied opponents, even when a guest uses a difficulty name.
export function matchOpponent(game: Brief, t: (label: string) => string, chapter = matchChapter(game)) {
  if (game.room || game.archivedRoom) return game.opponent ? playerName(game.opponent, t) : t('Opponent')
  if (game.runId === 'lessons') return t('Opponent')
  return chapter ? t(catalogKey(chapter.opponent)) : t(difficulty[game.level ?? 0] ?? 'Opponent')
}

// Keep search terms canonical. Localize only fixed labels for display, never
// free-form room titles, player names or saved game data.
export function matchSummary(game: Brief, t: (label: string) => string = label => label, now = Date.now()) {
  const lesson = game.runId === 'lessons'
  const chapter = matchChapter(game)
  const mode = game.room ? t('Multiplayer') + ' · ' + game.title
    : game.puzzle ? t('Puzzle') + ' · ' + (isCommunityPuzzle(game.puzzle) ? game.title : t(catalogKey(game.title)))
    : game.heist ? heistTitle(game.heist, t)
    : lesson ? t('Lesson') + ' · ' + t(catalogKey(matchTitle(game)))
    : game.chapter ? t('Chapter') + ' ' + game.chapter + ' · ' + t(catalogKey(chapter?.title ?? matchTitle(game)))
    : t('Skirmish')
  const opponent = matchOpponent(game, t, chapter)
  const status = openExpired(game, now) ? 'Expired' : game.heistAbandoned ? 'Abandoned'
    : !game.winner ? 'In progress' : game.winner === 'draw' ? 'Game drawn' : game.winner === game.side ? 'Victory' : 'Defeat'
  const detail = game.heistAbandoned && winCondition(game) === 'concession' ? undefined
    : game.winner ? game.reason?.split(' · ')[0]
    : !game.score ? undefined : game.score.turn ? t('Turn') + ' ' + game.score.turn : t('Opening hands')
  return { mode, opponent, status, detail }
}

export function matchSearchText(game: Brief, now = Date.now()) {
  const { mode, opponent, status, detail } = matchSummary(game, undefined, now)
  const identities = Object.values(game.identities ?? {}).map(id => cards[id]?.title)
  const campaign = game.chapter && game.runId !== 'lessons' ? 'campaign' : ''
  return normalize([mode, campaign, opponent, game.side, status, game.reason ?? detail, ...identities].join(' '))
}
