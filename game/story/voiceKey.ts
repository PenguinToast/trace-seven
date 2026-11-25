import type { Line } from './index.ts'

// Stable across scene edits. The audio export checks for collisions.
export function voiceKey(line: Line): string {
  const channel = line.recording ? 'recording' : line.wire ? 'wire' : 'room'
  let h = 0x811c9dc5
  for (const char of [channel, line.speaker, line.text].join('|'))
    h = Math.imul(h ^ char.codePointAt(0)!, 0x01000193)
  return 'r1-' + (h >>> 0).toString(16).padStart(8, '0')
}
