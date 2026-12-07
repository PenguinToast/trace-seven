import type { Language } from '../i18n/translator.ts'
import { feedbackLabel } from './feedbackText.ts'

// Imperative animation layers share the document's one mounted table.
// Bind before measuring the next frame, including delayed flights.
let active: Language | undefined
export function bindMotionText(language: Language) {
  active = language
  return () => { active = undefined }
}

export function motionText(label: string) {
  return active ? feedbackLabel(label, active) : label
}

export function motionSpeech(label: string) {
  return active ? active.text(motionText(label)) : label
}
