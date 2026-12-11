import type { AuthorInput, AuthorResult, CommunityPuzzle, DraftSummary, PuzzleDraft } from '../../puzzles/author.ts'
import type { PublishedPuzzle } from '../../puzzles/types.ts'
import { rpc } from '../client.ts'

// Reserve room for the command envelope under the 64 KiB socket limit.
function authorRequest<T>(op: string, body: object) {
  if (new TextEncoder().encode(JSON.stringify(body)).length > 64_000)
    return Promise.reject(new Error('This puzzle is too large. Shorten the solution, notes or card lists.'))
  return rpc<T>(op, body)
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
