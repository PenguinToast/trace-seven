import { useEffect, useRef, useState } from 'react'
import { errorMessage } from '../../engine/messageError.ts'
import type { Message } from '../../engine/messages.ts'
import type { AuthorInput, AuthorResult } from '../../puzzles/author.ts'
import type { PublishedPuzzle, Puzzle } from '../../puzzles/types.ts'
import { stableJSON } from '../../stableJSON.ts'

export type RecorderProps = {
  draft: PublishedPuzzle
  change: (draft: PublishedPuzzle) => void
  simulate: (input: AuthorInput) => Promise<AuthorResult>
}

// Replaying a prefix moves the cursor without modifying the saved recording.
// Only a different play replaces the suffix, with the old line kept for undo.
export function useRecorder({ draft, change, simulate }: RecorderProps) {
  const [mode, setMode] = useState<AuthorInput['mode']>('edit')
  const [board, setBoard] = useState<AuthorResult>()
  const [review, setReview] = useState<AuthorResult>()
  const [error, fail] = useState<string | Message>()
  const [busy, setBusy] = useState(false)
  const [branch, setBranch] = useState(0)
  const [previous, setPrevious] = useState<Pick<PublishedPuzzle, 'moves' | 'solutionVersion'>>()
  const [history, setHistory] = useState<Puzzle[]>([])
  const sequence = useRef(0)
  const pending = useRef<PublishedPuzzle>(undefined)
  const cursor = board?.validCount ?? 0

  function invalidate() {
    return ++sequence.current
  }

  async function request(task: (current: () => boolean) => Promise<void>) {
    const id = invalidate()
    const current = () => sequence.current === id
    setBusy(true)
    fail(undefined)
    try { await task(current) }
    catch (e) { if (current()) fail(errorMessage(e)) }
    finally { if (current()) setBusy(false) }
  }

  function show(next = draft, perspective: 'edit' | 'preview' = 'edit') {
    const { moves, ...puzzle } = next
    return request(async current => {
      // The panel renders the notes locally. Keep the board editable even
      // when a recovered draft exceeds the save or playback size limit.
      const opening = await simulate({
        puzzle: { ...puzzle, intel: [], hints: ['', ''], insight: '' },
        mode: perspective,
      })
      if (!current()) return
      setMode(perspective)
      setBoard(opening)
      if (moves.length) {
        const checked = await simulate({ puzzle, moves, mode: 'record' })
        if (current()) setReview(checked)
      }
    })
  }
  useEffect(() => {
    void show()
    return () => { invalidate() }
  }, [])

  function edit(value: Puzzle, undo = false) {
    const { moves, ...old } = draft
    const next = { ...value, moves, solutionVersion: draft.solutionVersion }
    setHistory(undo ? history.slice(0, -1) : [...history.slice(-69), old])
    change(next)
    invalidate()
    setReview(undefined)
    setBusy(true)
    pending.current = next
    if (undo) finishEdits()
  }

  // Position changes and typing are saved by the draft owner as usual.
  // Wait until the editing dialog closes before replaying a long solution.
  function finishEdits() {
    const next = pending.current
    if (!next) return
    pending.current = undefined
    void show(next)
  }

  function replaceLine(line: Pick<PublishedPuzzle, 'moves' | 'solutionVersion'>) {
    setPrevious({ moves: draft.moves, solutionVersion: draft.solutionVersion })
    const next = { ...draft, ...line }
    change(next)
    setReview(undefined)
    return show(next)
  }

  function play(position: number, action?: AuthorInput['action']) {
    if (busy) return Promise.resolve()
    const { moves, ...puzzle } = draft
    return request(async current => {
      const r = await simulate({ puzzle, mode: 'record', moves: moves.slice(0, position), action })
      if (!current()) return
      if (!action) setBranch(branch + 1)
      if (action && r.moves.length > position) {
        const { solutionVersion } = r
        const split = position < moves.length && (
          puzzle.solutionVersion !== solutionVersion ||
          stableJSON(r.moves) !== stableJSON(moves.slice(0, r.moves.length)) ||
          !!r.view.winner && r.moves.length < moves.length
        )
        if (split) setPrevious({ moves, solutionVersion: puzzle.solutionVersion })
        if (split || r.moves.length >= moves.length) {
          change({ ...puzzle, moves: r.moves, solutionVersion })
          setReview(r)
        }
      } else if (!action && position === moves.length) setReview(r)
      setMode('record')
      setBoard(r)
      if (r.error && !r.view.winner) fail(r.error)
    })
  }

  return { mode, board, review, cursor, branch, previous, history, busy, error, fail, edit, play, show, replaceLine, finishEdits }
}
