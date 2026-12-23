// A few reference UI omissions have an independent answer in the TS rules.
// Never consult a native result here. The raw reference remains available
// for auditing the exact differences with TRACE7_RAW_REFERENCE=1.
import { cardName } from '../../engine/messages.ts'
import { def } from '../../engine/pieces.ts'
import { publicCard } from '../../engine/projection.ts'

// These definitions consult marks.used but omit their turn display metadata.
const limits = new Map([
  ['quetzal_free_spirit', 'Break 1'],
  ['security_nexus', 'Bypass'],
])

export function referenceView(game, side, interactive) {
  const view = game.project(side, interactive)
  if (process.env.TRACE7_RAW_REFERENCE === '1') return view
  const candidates = new Map()
  for (const piece of [game.runner.identity, ...game.rig, ...game.servers.flatMap(s => s.ice)]) {
    if (limits.has(piece.id) || piece.card.strength === null && def(piece).strength)
      candidates.set(piece.uid, piece)
  }
  if (!candidates.size) return view
  function visit(face) {
    for (const child of face.hosted ?? []) visit(child)
    const piece = candidates.get(face.uid)
    if (!piece || piece.id !== face.id) return
    if (piece.installedOrEncountered && piece.card.strength === null &&
        def(piece).strength && face.strength === undefined) {
      // projection.ts only checks printed numerals. The engine computes
      // variable strength from observed counters, modifiers and defenders.
      face.strength = game.strength(piece, (source, amount, label, until) => {
        if (source === piece || publicCard(source))
          (face.strengthSources ??= []).push({ label: label ?? cardName(source), amount, ...(until && { until }) })
      })
    }
    const label = limits.get(piece.id)
    if (label && game.serial > 0 && !face.suppressed && game.activeCards().includes(piece))
      face.turnLimits ??= [{ label, used: piece.marks.used === game.serial }]
  }
  visit(view.runner.identity)
  if (view.focus) visit(view.focus)
  if (view.accessing) visit(view.accessing)
  for (const face of view.rig) visit(face)
  for (const server of view.servers) for (const face of server.ice) visit(face)
  return view
}
