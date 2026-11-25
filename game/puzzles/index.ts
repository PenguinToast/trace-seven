import { runnerPuzzles } from './runner.ts'
import { corpPuzzles } from './corp.ts'
import { corpExpert } from './corpExpert.ts'
import { runnerExpert } from './runnerExpert.ts'

export const puzzles = [...runnerPuzzles, ...corpPuzzles, ...runnerExpert, ...corpExpert]
export const findPuzzle = (id: string) => puzzles.find((p) => p.id === id)
