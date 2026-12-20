/** Experimental compact-9 projection. Called only on a fresh, private
 * v2 observation with neither a focus nor an access placeholder.
 * Keep the v2 address checks and independent compact-8 history. */
import type { Action, View } from '../../types.ts'
import type { encode } from '../neural/encode2.ts'

type Rows = ReturnType<typeof encode>
type Link = { face?: { slot: number } }
type Paths = { prefix: number; resolve(a: Action): { source: Link; target: Link } }

export function linkedRows(view: View, full: Rows, { prefix, resolve }: Paths,
  ids: ReadonlyMap<string, number>, reduce: (input: Rows) => Rows) {
  if (view.focus !== undefined || view.accessing?.id) throw Error('Unexpected focus or access')
  // No detached row can be inserted or removed here. Reduction keeps the
  // entire face prefix in order. All absolute addresses must still refer to
  // these same objects. Validate fields reduction will overwrite first.
  for (let i = 0; i < prefix; i++) {
    const face = full.board[i], zone = face[1]
    if (zone >= 3 && zone !== 14 && face[15] !== 0) throw Error('Unexpected focus marker')
    if (zone === 14 ? face[20] || face[21] : zone !== 17 && face[20]) throw Error('Unexpected host')
  }
  const base = reduce({ state: full.state, board: full.board, actions: full.actions.map(a => a.slice()) })
  const { board } = base
  for (let i = 0; i < board.length; i++) {
    const b = board[i]
    if ((i < prefix ? b !== full.board[i] : b[1] <= 18) || b[20] > prefix || b[21] > prefix)
      throw Error('Compact fact would be retargeted')
  }
  // Compact-8 actions remain intact for the next observation. Reuse
  // the v2 action buffers for current links after independent validation.
  for (let i = 0; i < full.actions.length; i++) {
    const a = view.actions[i], { source, target } = resolve(a)
    const ref = full.actions[i], prior = base.actions[i]
    const src = source.face?.slot ?? 0, dst = target.face?.slot ?? 0
    const id = ids.get(a.id ?? a.accessSource ?? '') ?? board[src - 1]?.[0] ?? 0
    const pointed = board[(dst || src) - 1]
    if (ref[0] !== id || ref[1] !== prior[1] || ref[2] !== src || ref[3] !== dst ||
        ref[24] !== (pointed?.[2] ?? 0) || ref[25] !== (pointed?.[3] ?? 0))
      throw Error('Unaligned projected action ' + i)
    for (let k = 4; k < 24; k++) ref[k] = prior[k]
    for (let k = 26; k < ref.length; k++) ref[k] = prior[k]
  }
  return { state: base.state, board, actions: full.actions, historyActions: base.actions }
}
