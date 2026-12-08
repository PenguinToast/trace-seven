import type { Language } from '../i18n/translator.ts'
import { cardName, type CardTitle, english, type Message } from '../../engine/messages.ts'

// Imperative animation layers share the document's one mounted table.
// Bind before measuring the next frame, including delayed flights.
let active: Language | undefined
export function bindMotionText(language: Language) {
  active = language
  return () => { active = undefined }
}

export function motionText(message: Message) {
  return active ? active.translate(message) : english(message)
}

export function motionCard(title: CardTitle) {
  return motionText(cardName(title))
}

export function motionSpeech(message: Message) {
  return active ? active.text(active.translate(message)) : english(message)
}
