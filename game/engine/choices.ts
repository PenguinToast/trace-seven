import { choiceValue, type Decision, type Option } from './api.ts'

// These identities are persisted, so changes to the tuple require a replay
// version change. Include the rule's mode or target for otherwise identical
// actions. Failing on ambiguity is safer than guessing from text or position.
export function semanticId(d: Decision, option: Option) {
  return JSON.stringify([
    d.side,
    d.phase,
    d.window,
    d.focus?.uid,
    option.kind,
    option.card,
    option.id,
    option.target,
    option.server,
    option.dynamic,
    option[choiceValue],
  ])
}

export function semanticIds(d: Decision): string[] {
  const found = new Set<string>()
  return d.options.map((option) => {
    const id = semanticId(d, option)
    if (found.has(id)) throw new Error('Ambiguous rule choice in ' + d.phase)
    found.add(id)
    return id
  })
}
