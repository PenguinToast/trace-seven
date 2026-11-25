import { runnerPuzzles } from './runner.ts'
import { corpPuzzles } from './corp.ts'

export const puzzles = [...runnerPuzzles, ...corpPuzzles]
export const findPuzzle = (id: string) => puzzles.find((p) => p.id === id)
