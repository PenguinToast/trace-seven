import type { Language } from '../i18n/translator.ts'
import { identityName } from '../cards/names.ts'
import { cardLanguage } from '../i18n/cards.ts'
import { cardReference, type CardTitle, english, type Message } from '../../engine/messages.ts'

// Imperative animation layers share the document's one mounted table.
// Bind before measuring the next frame, including delayed flights.
let active: Language | undefined
const original = cardLanguage('en')
export function bindMotionText(language: Language) {
  active = language
  return () => { active = undefined }
}

export function motionText(message: Message) {
  return active ? active.translate(message) : english(message)
}

export function motionIdentity(id: string, message: Message) {
  const ref = cardReference(message) ?? { id }
  return identityName((active ?? original).title(ref), { title: english(message) })
}

export function motionCard({ id, face }: Pick<CardTitle, 'id' | 'face'>) {
  return (active ?? original).title({ id, face })
}

export function motionSpeech(message: Message) {
  return active ? active.text(active.translate(message)) : english(message)
}
