import type { Face, Side, View } from '../../types.ts'
import type { Language } from '../i18n/translator.ts'
import { identityName, nameKey, nameMatcher, title } from '../cards/names.ts'

type Copy = { uid: string; location: string; score?: Side }
type Reference = { face?: Face; copies: Copy[]; server?: string; serverLabel?: string }

// Only the current seat's readable cards can supply a name. Never resolve a
// guess about a facedown card from the lesson script, decklist or old log.
export function boardReferences(view: View, selected?: string, openHands?: boolean, language?: Pick<Language, 't' | 'title'>) {
  const names = new Map<string, Reference>()
  const add = (face: Face, location: string, score?: Side, name = title(face)) => {
    if (!face.id) return
    name = nameKey(name)
    let ref = names.get(name)
    if (!ref) {
      ref = { face, copies: [] }
      names.set(name, ref)
    }
    if (!ref.copies.some(c => c.uid === face.uid)) ref.copies.push({ uid: face.uid, location, score })
  }
  for (const side of ['runner', 'corp'] as const) {
    const { identity, scored } = view[side]
    const who = side === 'runner' ? 'Runner' : 'Corp'
    add(identity, who + ' identity')
    add(identity, who + ' identity', undefined, identityName(title(identity)))
    for (const f of scored) add(f, who + ' score area', side)
  }
  for (const server of view.servers) {
    const ref = { server: server.id, serverLabel: server.label, copies: [] }
    names.set(server.label, ref)
    const local = language?.t(server.label)
    if (local && local !== server.label) {
      names.set(nameKey(local), ref)
      names.set(nameKey(local.toLowerCase()), ref)
    }
    for (const f of server.ice) add(f, 'Ice protecting ' + server.label)
    for (const f of server.root) add(f, 'Root of ' + server.label)
  }
  for (const f of view.rig) add(f, 'Runner’s rig')
  for (const f of view[view.side].hand) add(f, 'Your hand')
  if (openHands) {
    const opponent = view.side === 'runner' ? 'corp' : 'runner'
    for (const f of view[opponent].hand) add(f, 'Opponent’s hand')
  }
  if (view.phase === 'access' && view.focus) add(view.focus, 'Card being accessed')

  // A replay may already contain the localized printing. Only alias cards
  // that are visible in this view, without shadowing canonical names.
  if (language) {
    for (const ref of new Set(names.values())) {
      if (!ref.face) continue
      const local = nameKey(language.title(ref.face))
      if (!names.has(local)) names.set(local, ref)
    }
  }

  // Prefer an exact lesson/action target or the ice being encountered.
  // Without such a cue, show the matching copies together.
  const priority = [selected, view.focus?.uid, view.run?.ice]
  for (const ref of names.values()) {
    if (ref.copies.length < 2) continue
    const uid = priority.find(id => ref.copies.some(c => c.uid === id))
    if (uid) ref.copies = ref.copies.filter(c => c.uid === uid)
  }
  return { find: (name: string) => names.get(nameKey(name)), split: nameMatcher(names) }
}
export type References = ReturnType<typeof boardReferences>
