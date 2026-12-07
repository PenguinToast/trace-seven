import { winCondition } from './outcomes.ts'
import { cards } from './catalog.ts'
import { difficulty, playerName, retiredChapter, type Brief } from './protocol.ts'
import { getChapter } from './story/index.ts'
import { exercise } from './story/course.ts'
import { normalize } from './searchText.ts'

export function matchTitle(b: Brief) {
  if (retiredChapter(b)) return 'The Last Address · ' + b.title
  if (b.runId === 'lessons') return exercise(b)?.name ?? b.title
  return b.chapter ? getChapter(b.chapter, b.storyFlags).title : b.title
}

// Keep search terms canonical. Localize only fixed labels for display, never
// free-form room titles, player names or saved game data.
export function matchSummary(game: Brief, t: (label: string) => string = label => label) {
  const lesson = game.runId === 'lessons'
  const chapter = !lesson && game.chapter && !retiredChapter(game) ? getChapter(game.chapter, game.storyFlags) : undefined
  const mode = game.room ? t('Multiplayer') + ' · ' + game.title
    : game.heist ? t(game.title)
    : lesson ? t('Lesson') + ' · ' + t(matchTitle(game))
    : game.chapter ? t('Chapter') + ' ' + game.chapter + ' · ' + t(chapter?.title ?? matchTitle(game))
    : t('Skirmish')
  const opponent = game.opponent ? playerName(game.opponent)
    : lesson ? t('Opponent') : t(chapter?.opponent ?? difficulty[game.level ?? 0])
  const status = game.heistAbandoned ? 'Abandoned' : !game.winner ? 'In progress' : game.winner === game.side ? 'Victory' : 'Defeat'
  const detail = game.heistAbandoned && winCondition(game) === 'concession' ? undefined
    : game.winner ? game.reason?.split(' · ')[0]
    : !game.score ? undefined : game.score.turn ? t('Turn') + ' ' + game.score.turn : t('Opening hands')
  return { mode, opponent, status, detail }
}

export function matchSearchText(game: Brief) {
  const { mode, opponent, status, detail } = matchSummary(game)
  const identities = Object.values(game.identities ?? {}).map(id => cards[id]?.title)
  const campaign = game.chapter && game.runId !== 'lessons' ? 'campaign' : ''
  return normalize([mode, campaign, opponent, game.side, status, game.reason ?? detail, ...identities].join(' '))
}
