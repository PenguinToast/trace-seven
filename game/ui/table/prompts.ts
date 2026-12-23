import { msg } from '../../engine/messages.ts'
import type { View } from '../../types.ts'

// Old imported recordings sometimes have only the original text.
export function decisionPrompt(v: View) {
  return v.promptMessage ?? (v.prompt ? msg('@legacy', v.prompt) : undefined)
}

export function decisionHint(v: View) {
  return v.pickHintMessage ?? (v.pickHint ? msg('@legacy', v.pickHint) : undefined)
}
