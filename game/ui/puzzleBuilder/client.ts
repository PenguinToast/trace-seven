import type { AuthorInput, AuthorResult, CommunityPuzzle, DraftSummary, PuzzleDraft } from '../../puzzles/author.ts'
import type { PublishedPuzzle } from '../../puzzles/types.ts'
import { rpc } from '../client.ts'

// Reserve room for the command envelope under the 64 KiB socket limit.
const tooLarge = 'This puzzle is too large. Shorten the solution, notes or card lists.'
function authorRequest<T>(op: string, body: object) {
  if (new TextEncoder().encode(JSON.stringify(body)).length > 64_000)
    return Promise.reject(new Error(tooLarge))
  return rpc<T>(op, body)
}

// Allow indentation in exported files. The compact request still has the
// usual size limit. Only the server validates and opens the new draft.
export async function importDraft(file: File) {
  if (file.size > 1024 * 1024) throw Error(tooLarge)
  let puzzle: unknown
  const invalid = 'Choose a JSON file containing one puzzle.'
  try { puzzle = JSON.parse(await file.text()) }
  catch { throw Error(invalid) }
  if (!puzzle || typeof puzzle !== 'object' || Array.isArray(puzzle)) throw Error(invalid)
  // Keep the deal seed in puzzle.id. Never take a draft address from the file.
  return authorRequest<DraftSummary>('savePuzzleDraft', { puzzle })
}

export const communityPuzzles = (before?: string) => rpc<CommunityPuzzle[]>('communityPuzzles', { before })
export const sharedPuzzle = (puzzle: string, puzzleKey?: string) =>
  rpc<CommunityPuzzle>('communityPuzzle', { puzzle, puzzleKey })
export const drafts = () => rpc<DraftSummary[]>('puzzleDrafts')
export const getDraft = (draft: string) => rpc<PuzzleDraft>('puzzleDraft', { draft })
export const saveDraft = (puzzle: PublishedPuzzle, previous?: DraftSummary) =>
  authorRequest<DraftSummary>('savePuzzleDraft', { puzzle, draft: previous?.id, revision: previous?.revision })
export const deleteDraft = ({ id: draft, revision }: DraftSummary) =>
  rpc<void>('deletePuzzleDraft', { draft, revision })
export const publish = ({ id: draft, revision }: DraftSummary, visibility: 'public' | 'link' | 'private') =>
  rpc<DraftSummary>('publishPuzzle', { draft, revision, visibility })
export const simulate = (input: AuthorInput) => authorRequest<AuthorResult>('puzzleAuthorPlay', input)
