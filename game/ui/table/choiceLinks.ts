import { rigCopies } from '../../decisionLabels.ts'
import { cards } from '../../catalog.ts'
import type { Face, View } from '../../types.ts'
import { identityName, title } from '../cards/names.ts'
import { text } from '../symbols.ts'

export type ChoiceEnd = { key?: string; name: string; label: string; face?: Face; location?: string }
export type ChoiceLink = { key: string; from: ChoiceEnd; to: ChoiceEnd; effect: string }
export type LinkGroup = { key: string; label: string; portrait?: Face; links: ChoiceLink[]; note: string }
const describe = (end: ChoiceEnd) => [end.name, end.location].filter(Boolean).join(' · ')
// Use a quoted alias on a short plate, keeping the printed name in the inspector.
const compact = (name: string) => name.match(/["“]([^"”]+)["”]/)?.[1] ?? identityName(name)
const short = (label: string) => label.replace(/^Server (\d+)$/, 'S$1')

// Locate a physical card in this seat's projection. Store neither the printed
// name of hidden ice nor its position at the moment the choice was made.
export function choiceLinks(v: View) {
  const groups = new Map<string, LinkGroup>()
  const separate: string[] = []
  const links: ChoiceLink[] = []
  if (!v.choices?.length) return { groups, separate, links }

  const faces = new Map<string, ChoiceEnd>()
  const servers = new Map<string, ChoiceEnd>()
  const hosted = new Set<string>()
  function add(face: Face, location?: string, label?: string, hidden = 'Facedown card') {
    const name = face.id ? title(face) : hidden
    faces.set(face.uid, { key: face.uid, face, name, location, label: label ?? compact(name) })
    for (const child of face.hosted ?? []) {
      hosted.add(child.uid)
      add(child, 'Hosted on ' + name)
    }
  }
  const copies = rigCopies(v.rig)
  for (const f of v.rig) add(f, copies.has(f.uid) ? 'Copy #' + copies.get(f.uid) : undefined)
  for (const s of v.servers) {
    servers.set(s.id, { key: 'server:' + s.id, name: s.label, label: short(s.label) })
    for (const f of s.root) add(f, s.label)
    s.ice.forEach((f, i) => {
      const count = s.ice.length
      const depth = count === 1 ? '' : !i ? 'inner' : i === count - 1 ? 'outer' : '#' + (count - i)
      const where = depth.startsWith('#') ? 'ice ' + depth.slice(1) + ' from outside' : depth && depth + 'most'
      add(f, [s.label, where].filter(Boolean).join(' · '), [short(s.label), depth].filter(Boolean).join(' · '), 'Facedown ice')
    })
  }
  const register = (key: string | undefined, there: ChoiceEnd, link: ChoiceLink) => {
    if (!key) return
    const group = groups.get(key)
    if (group) group.links.push(link)
    else groups.set(key, {
      key, label: there.label, portrait: key === 'rail' || there === link.from ? there.face : undefined, links: [link], note: '',
    })
  }
  for (const choice of v.choices) {
    const { source, card, server, value, effect, id } = choice
    const name = cards[id].title
    const from: ChoiceEnd = faces.get(source) ?? {
      key: source, name, label: compact(name), face: { uid: source, id },
    }
    const target = card ? faces.get(card) : server ? servers.get(server) : undefined
    const to: ChoiceEnd = target ?? { name: value ?? 'Chosen card', label: value ?? 'Chosen card' }
    const link = { key: JSON.stringify([source, card, server, value]), from, to, effect }
    links.push(link)
    register(from.key, to, link)
    if (from.key !== to.key) register(to.key, from, link)
    // Events, scored agendas and identities don't always have a visible
    // card. Keep their choices available from the turn divider as well.
    if (!faces.has(source) || hosted.has(source)) register('rail', { ...from, label: to.label }, link)
  }
  for (const s of v.servers) {
    if (groups.has('server:' + s.id) || s.root.some(f => groups.has(f.uid))) separate.push(s.id)
  }
  for (const group of groups.values()) {
    group.note = group.links.slice(0, 2).map(({ from, to, effect }) =>
      (group.key === from.key ? describe(to) : group.key === to.key ? describe(from) :
        from.name + ' → ' + describe(to)) + ' · ' + text(effect)).join('\n')
    if (group.links.length > 2) group.note += ' · +' + (group.links.length - 2) + ' more'
  }
  return { groups, separate, links }
}
