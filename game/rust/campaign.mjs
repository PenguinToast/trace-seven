import { chapterCount, getChapter } from '../story/index.ts'

export const seats = (side, own, other) => side === 'corp' ? { corp: own, runner: other } : { corp: other, runner: own }

// Follow each available journal choice (and a skipped answer). Dialogue paths
// that give identical starting decks, seat and mission are one setup.
export function campaign() {
  let paths = [{}]
  const setups = new Map()
  for (let chapter = 1; chapter <= chapterCount; chapter++) {
    const next = []
    for (const flags of paths) {
      const c = getChapter(chapter, flags)
      const setup = { chapter, mission: c.mission, fullGame: !!c.fullGame, side: c.side,
        ...seats(c.side, c.deck, c.enemyDeck) }
      setups.set(JSON.stringify(setup), { ...setup, flags })
      next.push(flags)
      if (c.choice) for (const option of c.choice.options)
        next.push({ ...flags, [c.choice.key]: option.value })
    }
    paths = next
  }
  return [...setups.values()]
}
