/** Compact 7 revises a few Corp caption templates, using only the projected
 * move, source, public prompt progress and available options. No label,
 * translation or action-key parsing. Keep in sync with src/captions.rs. */
import type { View } from '../../types.ts'
import type { compact } from './tensor.ts'

type Row = ReturnType<typeof compact>

function stamp(row: number[], text: string, start = 22, bits = 6) {
  let code = 0
  for (let i = 0; i < text.length; i++) code = Math.imul(code, 31) + text.charCodeAt(i)
  const size = 1 << bits
  row[start] = (code & (size - 1)) - size / 2
  row[start + 1] = ((code >>> bits) & (size - 1)) - size / 2
}

const wall: Readonly<Record<string, string>> = {
  draw: 'Draw 1 card',
  gain: 'Gain 1₡',
  advance: 'Place 1 advancement on ice',
  return: 'Return Wall to Wall to HQ',
}
const kpi: Readonly<Record<string, string>> = {
  'draw-and-shuffle': 'Draw 1, then shuffle 1 from HQ into R&D',
  'install-ice-for-free': 'Install ice from HQ for free',
  'place-1-advancement-counter': 'Place 1 advancement',
  'gain-2-credits': 'Gain 2₡',
}

/** Apply after the v5 caption pass and before storing the chosen action.
 * Unknown families and incomplete templates retain the original code. */
export function corpText(v: View, row: Row): void {
  if (v.side !== 'corp') return
  if (v.phase === 'action') {
    for (const [i, a] of v.actions.entries()) {
      if (a.kind !== 'ability' || a.id !== 'regolith_mining_license') continue
      const source = row.board[row.actions[i][2] - 1]
      if (source?.[1] !== 16 || !source[5] || source[8] <= 0) continue
      stamp(row.actions[i], 'Spend 1[click] · Take ' + Math.min(3, source[8]) + '₡ · Trashed when empty')
    }
    return
  }
  if (v.phase !== 'choice') return
  if (v.focus?.id === 'mavirus' &&
      v.actions.every(a => a.kind === 'choice' && a.pickPurpose === 'purge' && typeof a.answer === 'boolean')) {
    const prompt = v.focus.rezzed ? 'Purge virus counters? Mavirus does 1 net damage either way.' : 'Purge virus counters?'
    stamp(row.state, prompt, 44, 5)
    v.actions.forEach((a, i) => stamp(row.actions[i], a.answer ? 'Purge' : 'Decline'))
    return
  }
  const group = v.focus?.id === 'wall_to_wall' ? 'wall'
    : v.focus?.id === 'key_performance_indicators' ? 'kpi' : undefined
  if (!group || !v.effectChoices) return
  const { step, limit } = v.effectChoices
  const labels = group === 'wall' ? wall : kpi
  if (!v.actions.every(a => a.kind === 'choice' && a.pickPurpose === 'mode' && typeof a.mode === 'string'
        && (Object.hasOwn(labels, a.mode) || (group === 'wall' && a.mode === 'done')))) return
  const prompt = step > 1 ? (v.actions.length === 1 ? 'Resolve the last effect' : 'Choose a different effect')
    : group === 'kpi' ? 'Choose what happens first'
    : limit === 1 ? 'Another asset is rezzed. Choose one effect.' : 'Choose up to 3 different effects'
  stamp(row.state, prompt, 44, 5)
  v.actions.forEach((a, i) => {
    const text = a.mode === 'done' ? (step === 1 ? 'Skip all' : 'Done') : labels[a.mode as string]
    stamp(row.actions[i], text)
  })
}
