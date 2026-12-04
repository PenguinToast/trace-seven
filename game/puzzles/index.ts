import { runnerPuzzles } from './runner.ts'
import { corpPuzzles } from './corp.ts'
import { corpExpert } from './corpExpert.ts'
import { runnerExpert } from './runnerExpert.ts'
import { runnerExpansion } from './runnerExpansion.ts'
import { corpExpansion } from './corpExpansion.ts'
import { specialOps } from './specialOps.ts'

export const puzzles = [
  ...runnerPuzzles, ...corpPuzzles, ...runnerExpert, ...corpExpert,
  ...runnerExpansion, ...corpExpansion, ...specialOps,
].sort((a, b) => a.difficulty - b.difficulty)
export const findPuzzle = (id: string) => puzzles.find((p) => p.id === id)
