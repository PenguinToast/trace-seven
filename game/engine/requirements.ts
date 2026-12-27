import type { View } from '../types.ts'

// Hint estimates use the tags visible to the deciding player.
export function iceBreakRestriction(view: View, restriction?: 'untagged') {
  return restriction === 'untagged' && (view.runner.tags ?? 0) > 0
}
