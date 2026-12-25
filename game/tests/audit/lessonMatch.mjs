import { library } from '../../lists.ts'
import { rival } from '../../protocol.ts'
import { getChapter } from '../../story/index.ts'
import { lessons } from '../../story/lessons.ts'

export function lessonMatch({ key, side, setup, chapter }) {
  const lesson = lessons[key]
  setup ??= getChapter(chapter)
  const other = rival(side)
  const deck = library[setup === 'starter' ? 'starter-' + side : setup.deck]
  const base = library[setup === 'starter' ? 'starter-' + other : setup.enemyDeck]
  const opponent = lesson.opponent?.(base) ?? base
  return {
    id: 'reference', branch: 0, revision: 0, level: 0, runId: 'lessons', lesson: key,
    chapter, campaign: chapter ? 'second-shift' : undefined, setup: lesson.setup,
    mission: setup !== 'starter' && !lesson.decksOnly ? setup.mission : undefined,
    seed: lesson.seed, seats: { [side]: { owner: 'student', deck }, [other]: { owner: 'AI', deck: opponent } },
  }
}
