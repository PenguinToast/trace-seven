import { pending as pendingRequest } from '../disabled.ts'
import { useEffect, useRef, useState } from 'react'
import { errorMessage, MessageError } from '../../engine/messageError.ts'
import type { Message } from '../../engine/messages.ts'
import { authorLines, hasRecording, withLines, type AuthorInput, type AuthorResult, type ReplyOffer } from '../../puzzles/author.ts'
import { openingSide, type PublishedPuzzle, type Puzzle, type PuzzleLine } from '../../puzzles/types.ts'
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
  const [reviews, setReviews] = useState<AuthorResult[]>([])
  const [index, setIndex] = useState(0)
  const [capture, setCapture] = useState(false)
  const review = reviews[index]
  // A full review can expand an old implicit install into a separate
  // decision. Every cursor, timeline and fork uses the server's sequence.
  // Keep the stored script intact until the author changes the line.
  const saved = authorLines(draft)
  const lines = saved.map((line, i) => {
    const moves = reviews[i]?.moves
    return moves && moves.length > line.moves.length ? { ...line, moves } : line
  })
  const working = lines.some((line, i) => line !== saved[i]) ? withLines(draft, lines) : draft
  const verified = lines.some(line => !line.defense) && lines.every((_, i) => reviews[i]?.verified)
  const [error, fail] = useState<string | Message>()
  const [busy, setBusy] = useState(false)
  const [branch, setBranch] = useState(0)
  const [previous, setPrevious] = useState<{ draft: PublishedPuzzle; index: number }>()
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

  async function checkLines(next: PublishedPuzzle, current: () => boolean, reuse?: { index: number; result: AuthorResult }) {
    const checked: AuthorResult[] = []
    for (const [i, line] of authorLines(next).entries()) {
      if (!current()) return
      if (reuse?.index === i && !reuse.result.offer) checked[i] = reuse.result
      else if (hasRecording(line))
        checked[i] = await simulate({ puzzle: next, line: i, mode: 'record' })
    }
    if (current()) setReviews(checked)
  }

  function show(next = draft, perspective: 'edit' | 'preview' = 'edit') {
    const puzzle = withLines(next, [{ moves: [] }])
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
      await checkLines(next, current)
    })
  }
  useEffect(() => {
    void show()
    return () => { invalidate() }
  }, [])

  function edit(value: Puzzle, undo = false) {
    const old = withLines(draft, [{ moves: [] }])
    const next = withLines({ ...value, moves: [], solutionVersion: draft.solutionVersion }, saved)
    setHistory(undo ? history.slice(0, -1) : [...history.slice(-69), old])
    change(next)
    invalidate()
    setReviews([])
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

  function restore() {
    if (!previous) return
    const next = withLines({ ...draft, solutionVersion: previous.draft.solutionVersion }, authorLines(previous.draft))
    setPrevious({ draft, index })
    setIndex(previous.index)
    setReviews([])
    change(next)
    return show(next)
  }

  function recording(next: PuzzleLine[]) {
    // An opponent reply may be recorded before the first solver action.
    // Keep the edition that produced that offer, even on a new branch.
    const start = mode === 'record' && lines.length === 1 && !hasRecording(lines[0]) && board?.solutionVersion != null
      ? { ...draft, solutionVersion: board.solutionVersion } : draft
    return withLines(start, next)
  }

  // A server from before cursor support replays the entire recording.
  // Never treat that board (or an action appended there) as a prefix.
  async function rehearse(input: AuthorInput, position: number, length: number) {
    if (position >= length) return simulate(input)
    const result = await simulate({ ...input, cursor: position })
    if (result.cursor !== position) throw Error('This draft changed. Reopen it before saving.')
    return result
  }

  async function inspectReply(query: Pick<AuthorInput, 'reply' | 'condition'>) {
    const stop = board?.steps?.length ?? 0
    const puzzle = recording(lines)
    const result = await rehearse({ puzzle, mode: 'record', line: index, stop, ...query }, cursor, lines[index].moves.length)
    if (result.error) throw new MessageError(result.error)
    const offer = result.offer
    if (!offer || stableJSON(offer.step.at) !== stableJSON(board?.offer?.step.at))
      throw Error('This draft changed. Reopen it before saving.')
    return offer
  }

  async function previewCondition(condition: NonNullable<AuthorInput['condition']>) {
    const { evaluation } = await inspectReply({ condition })
    // An old server may ignore the request. Never guess that the line
    // matches or rewind an author's cursor based on a missing result.
    if (!evaluation) throw Error('This draft changed. Reopen it before saving.')
    return evaluation
  }

  function previewReply(reply: NonNullable<AuthorInput['reply']>, ready: (preview: ReplyOffer['preview']) => void) {
    if (busy || !board?.offer) return Promise.resolve()
    return request(async current => {
      const offer = await inspectReply({ reply })
      if (!current()) return
      // An older server can show this menu but cannot authorize the
      // selection. Keep the offer intact and show the ordinary choices.
      ready(offer.preview)
    })
  }

  type Seek = { index?: number; lines?: PuzzleLine[]; capture?: boolean; stop?: number }
  function play(position: number, action?: AuthorInput['action'], seek: Seek = {}) {
    if (busy) return Promise.resolve()
    const chosen = seek.index ?? index
    const next = seek.lines ?? lines
    const moves = next[chosen].moves
    return request(async current => {
      const puzzle = recording(next)
      // Both Record buttons and a fork at the starting position should let
      // the author direct the opponent before Architect takes the first move.
      const newLine = seek.lines ? chosen >= lines.length : mode !== 'record'
      const captureOpening = newLine && !moves.length && openingSide(draft) !== draft.side && seek.stop === undefined
      const r = await rehearse({ puzzle, mode: 'record', line: chosen, action, includeLog: true,
        stop: seek.stop, capture: seek.capture ?? (captureOpening || (!!action && capture)) }, position, moves.length)
      if (!current()) return
      if (captureOpening && seek.capture === undefined) setCapture(true)
      let updated = seek.lines ? puzzle : undefined
      let full = !action && position === moves.length && !r.offer
      if (action && r.moves.length > position) {
        const { solutionVersion } = r
        const split = position < moves.length && (
          puzzle.solutionVersion !== solutionVersion ||
          stableJSON(r.moves) !== stableJSON(moves.slice(0, r.moves.length)) ||
          !!r.view.winner && r.moves.length < moves.length
        )
        if (split) setPrevious({ draft, index })
        full = split || r.moves.length >= moves.length
        if (split || r.moves.length > moves.length) {
          updated = withLines({ ...puzzle, solutionVersion },
            next.map((line, i) => i === chosen ? { ...line, moves: r.moves } : line))
        }
      }
      // A solver edit can create or resolve a duplicate of another win.
      if (updated && (seek.lines || next.length > 1 && (next[chosen].defense || r.view.winner || reviews[chosen]?.view.winner))) {
        // A new rule may change which opening wins on every line. Keep the
        // old board until the new actions can actually be played.
        await checkLines(updated, current, full ? { index: chosen, result: r } : undefined)
        if (!current()) return
        if (seek.lines) setPrevious({ draft, index })
      } else if (full) {
        setReviews(old => Object.assign(old.slice(), { [chosen]: r }))
      }
      if (!action) setBranch(branch + 1)
      setIndex(chosen)
      if (updated) change(updated)
      setMode('record')
      setBoard(r)
      // Rewinding a defense can temporarily leave a later reply unreached.
      if (r.error && !r.view.winner && !(next[chosen].defense && !full &&
          r.error.key === 'Check the conditions and replay this line.')) fail(r.error)
    })
  }

  function setDefense(i: number, enabled: boolean) {
    const next = lines.slice()
    next[i] = { ...lines[i], defense: enabled || undefined }
    return play(lines[i].moves.length, undefined, { index: i, lines: next })
  }

  return { mode, board, review, reviews, verified, working, lines, index, capture, setCapture, cursor, branch, previous, history, busy: pendingRequest(busy), error, fail, edit, play, previewReply, previewCondition, setDefense, show, restore, finishEdits }
}
