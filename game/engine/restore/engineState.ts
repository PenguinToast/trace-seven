import { registry } from '../api.ts'
import { cardPool, legacyCardPool } from '../cardPool.ts'
import { Match as Game } from '../../engine.ts'
import { installsFaceup } from '../pieces.ts'
import { puzzleInstallSerial } from '../puzzle.ts'
import { loadResolution, saveResolution, type ResolutionState } from './obligations.ts'
import { loadPosition, savePosition, type Position, type Boards, type RestoreContext } from './position.ts'
import { PositionLinks, type SavedCard } from './positionLinks.ts'
import { expect } from './positionSchema.ts'

// Private position at an accepted decision boundary. The observable board
// owns seat-visible balances, pile order and audience-specific event streams.
export type EngineImage = {
  schema: 2
  deal: string
  root: Position
  pieces: Record<string, SavedCard>
  resolution: ResolutionState
}

export function captureEngine(game: Game, boards: Boards): EngineImage {
  if (!(game instanceof Game)) throw Error('The live match does not use resumable rules')
  const links = new PositionLinks()
  const root = savePosition(game, boards, links)
  const resolution = saveResolution(game, data => {
    const row = links.write(data)
    if ('g' in data && data.g === game) delete row.g
    return row
  })
  links.finish(resolution)
  return { schema: 2, deal: game.dealFingerprint(), root, pieces: links.saveCards(), resolution }
}

export function restoreBoard(
  image: Omit<EngineImage, 'resolution'>, boards: Boards, context: RestoreContext, links: PositionLinks,
): Game {
  if (image.schema !== 2) throw Error('Unsupported rule state')
  // Allocate an empty board without invoking the opening deal, an RNG
  // sample or a timing decision. Every input to play has a named owner.
  const game: Game = Object.create(Game.prototype)
  links.loadCards(image.pieces)
  links.index(image.root)
  loadPosition(game, image.root, boards, links, context)
  Object.assign(game, {
    seed: context.seed,
    cardPoolVersion: image.root.cardPoolVersion ?? legacyCardPool(context.legacyPool, context.legacyBuild),
    lists: {
      corp: Object.freeze({ ...context.lists.corp }),
      runner: Object.freeze({ ...context.lists.runner }),
    },
    transitions: 0, responsePlayed: false,
    spectators: !!context.spectators,
  })
  cardPool(game) // Fail closed on a missing registry, even outside a naming decision.
  if (image.deal !== game.dealFingerprint()) throw Error('Saved deal does not match the position')
  if (!game.spectators) game.transcript.closeSpectators()
  return game
}

export function legacySelectionPool(resolution?: ResolutionState) {
  const card = resolution?.choice?.card
  return card ? registry[card]?.legacySelectionPool?.(resolution?.selection) : undefined
}

export function restoreEngine(image: EngineImage, boards: Boards, context: RestoreContext): Game {
  const links = new PositionLinks()
  links.index(image.resolution)
  const legacyPool = context.legacyPool ?? legacySelectionPool(image.resolution)
  const game = restoreBoard(image, boards, { ...context, legacyPool }, links)
  // Older setups also marked rezzed cards faceup. Repair only live setup
  // pieces before rebuilding choices. Leave recorded boards untouched.
  const puzzle = image.root.objective
  const setupSerial = puzzle ? puzzleInstallSerial(puzzle.side) : context.job ? 0 : undefined
  if (setupSerial !== undefined) for (const p of game.installed('corp')) {
    if (p.installed === setupSerial && p.faceup && p.card.type !== 'agenda' && !installsFaceup(p))
      p.faceup = false
  }
  const current = loadResolution(game, image.resolution, links.read)
  expect(current.options.length, 'decision')
  Object.assign(game, { current })
  return game
}
