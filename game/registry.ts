import { editorHosting } from './engine/hostingData.ts'
import hints from './data/browserHints.ts'

export const supported = new Set(hints.supported)
export const advanceable = new Set(hints.advanceable)
export const { assetTriggers, cardHints, icePreview, breakerRates, turnStamps, turnActions, lockdowns } = hints
export const hosting = editorHosting([...supported])
