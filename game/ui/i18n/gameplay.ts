import { choiceText, primaryIceSets } from '../../engine/gameplayMessages.ts'
import { recordedChoice } from '../../engine/legacyMessages.ts'
import type { Translate } from './messages.ts'

export { recordedChoice }
const subtypeLists = new Map<string, readonly string[]>()
for (const types of primaryIceSets) subtypeLists.set(types.join(', '), types)

// A menu may put the choice between a source and an explanation. Resolve
// it before a generic capture treats the list as an opaque card name.
export function gameplayFragment(label: string, t: Translate) {
  const choice = recordedChoice(label)
  if (choice) return choiceText(choice, t)
  return subtypeLists.get(label)?.map(type => t(type)).join(', ')
}
