import type { Face, Side, View } from '../../types.ts'
import { msg, serverName, type Message } from '../../engine/messages.ts'
import type { MessagePart } from '../i18n/log.ts'
import type { Language } from '../i18n/translator.ts'
import { glossaryForms } from '../i18n/glossaryForms.ts'
import { originalIdentityName, nameKey, nameMatcher, title } from '../cards/names.ts'

type Names = Pick<Language, 'locale' | 'translate' | 'title'>
type Copy = { uid: string; location: Message; score?: Side }
type Reference = { key: string; face?: Face; copies: Copy[]; server?: string; serverLabel?: string }

// Only the current seat's readable cards can supply a name. Never resolve a
// guess about a facedown card from the lesson script, decklist or old log.
export function boardReferences(view: View, selected?: string, openHands?: boolean, language?: Names) {
  const targets = new Map<string, Reference>()
  const names = new Map<string, Reference | undefined>()
  const cardKey = (id: string, face?: number) => id + ':' + (face ?? 0)
  function alias(name: string, ref: Reference) {
    const key = nameKey(name)
    // Keep an ambiguous spelling in the matcher to block shorter matches.
    names.set(key, names.has(key) && names.get(key) !== ref ? undefined : ref)
  }
  const add = (face: Face, location: Message, score?: Side, name = title(face)) => {
    if (!face.id) return
    const key = cardKey(face.id, face.face)
    let ref = targets.get(key)
    if (!ref) {
      ref = { key, face, copies: [] }
      targets.set(key, ref)
      if (language) alias(language.title(face), ref)
    }
    alias(name, ref)
    if (!ref.copies.some(c => c.uid === face.uid)) ref.copies.push({ uid: face.uid, location, score })
  }
  for (const side of ['runner', 'corp'] as const) {
    const { identity, scored } = view[side]
    const who = msg('{0} identity', msg(side === 'runner' ? 'Runner' : 'Corp'))
    add(identity, who)
    add(identity, who, undefined, originalIdentityName(title(identity)))
    for (const f of scored) add(f, msg(side === 'runner' ? 'Runner score area' : 'Corp score area'), side)
  }
  for (const server of view.servers) {
    const key = 'server:' + server.label
    const ref = { key, server: server.id, serverLabel: server.label, copies: [] }
    targets.set(key, ref)
    alias(server.label, ref)
    const site = serverName(server.label)
    const local = language?.translate(site)
    if (local && local !== server.label) {
      alias(local, ref)
      alias(local.toLowerCase(), ref)
    }
    // Inflected forms still point at Archives. The Korean word for HQ
    // also names the Heist finale, so keep that alias in the guide only.
    if (language && server.label === 'Archives')
      for (const name of glossaryForms[language.locale]?.Archives ?? []) alias(name, ref)
    for (const f of server.ice) add(f, msg('Ice protecting {0}', site))
    for (const f of server.root) add(f, msg('Root of {0}', site))
  }
  for (const f of view.rig) add(f, msg('Runner’s rig'))
  for (const f of view[view.side].hand) add(f, msg('Your hand'))
  if (openHands) {
    const opponent = view.side === 'runner' ? 'corp' : 'runner'
    for (const f of view[opponent].hand) add(f, msg('Opponent’s hand'))
  }
  if (view.run?.temporaryIce) add(view.run.temporaryIce, msg('Card being accessed'))
  if (view.phase === 'access' && view.focus) add(view.focus, msg('Card being accessed'))

  // Prefer an exact lesson/action target or the ice being encountered.
  // Without such a cue, show the matching copies together.
  const priority = [selected, view.focus?.uid, view.run?.ice]
  for (const ref of targets.values()) {
    if (ref.copies.length < 2) continue
    const uid = priority.find(id => ref.copies.some(c => c.uid === id))
    if (uid) ref.copies = ref.copies.filter(c => c.uid === uid)
  }
  const target = (key: string) => targets.get(key)
  const resolve = (part: MessagePart) => part.id ? target(cardKey(part.id, part.face))
    : part.server ? target('server:' + part.server) : undefined
  return { resolve, target, find: (name: string) => names.get(nameKey(name)), split: nameMatcher(names) }
}
export type References = ReturnType<typeof boardReferences>
