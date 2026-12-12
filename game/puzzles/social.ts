export const puzzleStatsLimit = 100
export const puzzleCommentLimit = 500
export const puzzleCommentPageSize = 25

export type PuzzleStats = { players: number; solvers: number; rewinds: number; restarts: number }
export type PuzzleSummaryStats = PuzzleStats & { comments: number }
export type PuzzleComment = {
  n: number
  name: string
  text: string
  at: number
  author: boolean
  canDelete: boolean
}
export type PuzzleComments = { comments: PuzzleComment[]; more: boolean }
