// The socket suites can't be instrumented. Bind the public fixture inputs
// and keep the native traversal over every resulting position as one check.
import { readFileSync } from 'node:fs'

function catalog() {
  return ['catalog', 'expansion']
    .flatMap(name => JSON.parse(readFileSync(new URL('../../puzzles/' + name + '.json', import.meta.url))))
    .sort((a, b) => a.difficulty - b.difficulty)
}

const traversals = new Map([
  ['puzzleSolution.test.ts:287:5', 'for (const { move } of recording.steps)'],
  ['puzzleSolution.test.ts:292:5', 'for (const [i, v] of tape.views.entries())'],
  ['puzzleSolution.test.ts:295:9', 'for (const f of [...server.ice, ...server.root])'],
])

export function puzzleCases(at, header, source) {
  if (!at.startsWith('tests/server/puzzle')) return
  const key = at.slice('tests/server/'.length)
  const book = catalog()
  const find = id => book.find(p => p.id === id)
  const lines = book.flatMap(p => [p, ...p.alternatives ?? []].map((_, line) =>
    ({ puzzle: p.id, line, side: p.side })))
  const move = ({ kind }, index) => ({ move: index, kind })
  if (traversals.get(key) === header) return (_, path, check) =>
    lines.filter(({ side }) => !check.endsWith(':297:13') || side === 'runner')
      .map(line => ({ ...line, traversal: header }))
  switch (key) {
    case 'puzzleAuthorPlay.test.ts:57:3':
      if (header === 'for (const move of secondRun)' && source.includes('const secondRun = puzzle.moves.slice(3)'))
        return (_, path, check) => find('cover-charge').moves.slice(3).map(move)
          .filter(m => !check.endsWith(':61:35') || m.kind === 'approach')
      break
    case 'puzzleAuthorPlay.test.ts:234:5':
      if (header === 'for (const move of moves)') return ({ id }) => find(id).moves.map(move)
      break
    case 'puzzleAuthorPlay.test.ts:259:3':
      if (header === 'for (const [i, copy] of copies.entries())' && source.includes('assert.equal(copies.length, 2)'))
        return [{ i: 0 }, { i: 1 }]
      break
    case 'puzzleAuthorPlay.test.ts:297:3':
      if (header === 'for (const { action, move } of puzzleOptions(order.view))' &&
          source.includes("puzzle.servers![0].ice = ['winchester', 'afshar', 'winchester']"))
        return ['winchester', 'afshar', 'winchester'].map((target, slot) => ({ target, slot }))
      break
    case 'puzzleDecisions.test.ts:361:3':
      if (header === 'for (const [i, line] of [p, ...p.alternatives].entries())' &&
          source.includes('p.alternatives.push({\n    defense: true'))
        return [{ line: 0 }, { line: 1 }, { line: 2, defense: true }]
      break
    case 'puzzleDecisions.test.ts:577:5':
      if (header === 'for (const { move, clicks } of line.replies!)') {
        const p = find('match-point')
        return [p, ...p.alternatives].flatMap((plan, line) => plan.replies.map(({ move, clicks }, reply) =>
          ({ line, reply, clicks, kind: move.kind })))
      }
      break
    case 'puzzleSolution.test.ts:59:3':
      if (header === 'for (const p of puzzles)') return (_, path, check) =>
        book.filter(p => !/:(64|65):7$/.test(check) || p.id === 'leapfrog').map(p => ({ puzzle: p.id }))
      break
    case 'puzzleSolution.test.ts:71:5':
      if (header === 'for (let version = 6; version < currentSolutionVersion; version++)')
        return book.flatMap(p => Array.from({ length: p.solutionVersion - 6 },
          (_, i) => ({ puzzle: p.id, version: i + 6 })))
      break
    case 'puzzleSolution.test.ts:272:28':
      if (header === 'for (let line = 0; line <= (p.alternatives?.length ?? 0); line++)')
        return (_, path, check) => lines.filter(({ puzzle }) => !/:(284|285):7$/.test(check) || puzzle === 'cold-call')
  }
}
