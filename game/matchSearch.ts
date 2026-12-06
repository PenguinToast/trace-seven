import { winCondition } from './outcomes.ts'
import { cards } from './catalog.ts'
import { playerName, retiredChapter, skillName, type Brief } from './protocol.ts'
import { getChapter } from './story/index.ts'
import { exercise } from './story/course.ts'
import { normalize } from './searchText.ts'

export function matchTitle(b: Brief) {
  if (retiredChapter(b)) return 'The Last Address · ' + b.title
  if (b.runId === 'lessons') return exercise(b)?.name ?? b.title
  return b.chapter ? getChapter(b.chapter, b.storyFlags).title : b.title
}

// History searches the same public labels the player sees in each row.
export function matchSummary(game: Brief) {
  const lesson = game.runId === 'lessons'
  const chapter = !lesson && game.chapter && !retiredChapter(game) ? getChapter(game.chapter, game.storyFlags) : undefined
  const mode = game.room ? 'Multiplayer · ' + game.title
    : game.heist ? game.title
    : lesson ? 'Lesson · ' + matchTitle(game)
    : game.chapter ? 'Chapter ' + game.chapter + ' · ' + (chapter?.title ?? matchTitle(game))
    : 'Skirmish'
  const opponent = game.opponent ? playerName(game.opponent)
    : lesson ? 'Opponent' : chapter?.opponent ?? skillName(game.level ?? 0) + ' AI'
  const status = game.heistAbandoned ? 'Abandoned' : !game.winner ? 'In progress' : game.winner === game.side ? 'Victory' : 'Defeat'
  const detail = game.heistAbandoned && winCondition(game) === 'concession' ? undefined
    : game.winner ? game.reason?.split(' · ')[0]
    : !game.score ? undefined : game.score.turn ? 'Turn ' + game.score.turn : 'Opening hands'
  return { mode, opponent, status, detail }
}

export function matchSearchText(game: Brief) {
  const { mode, opponent, status, detail } = matchSummary(game)
  const identities = Object.values(game.identities ?? {}).map(id => cards[id]?.title)
  const campaign = game.chapter && game.runId !== 'lessons' ? 'campaign' : ''
  return normalize([mode, campaign, opponent, game.side, status, game.reason ?? detail, ...identities].join(' '))
}
