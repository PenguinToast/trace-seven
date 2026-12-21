import { msg, serverName, type Message } from '../../engine/messages.ts'
import { namedCard } from '../../engine/logMessages.ts'
import { cardReference, requiresCardId } from '../../catalog.ts'
import type { Language } from '../i18n/translator.ts'
import { rigCopies } from '../../decisionLabels.ts'
import type { Face, View } from '../../types.ts'
import { display, type DisplayText, type LocalizedTitle } from '../i18n/slots.ts'
import { titleMessage, plateName } from '../cards/names.ts'

type ChoiceLabel = LocalizedTitle | DisplayText
export type ChoiceEnd = { key?: string; label: ChoiceLabel; location?: string } & (
  | { face: Face; name: LocalizedTitle }
  | { face?: undefined; name: DisplayText }
)
export type ChoiceLink = { key: string; from: ChoiceEnd; to: ChoiceEnd; effect: string }
export type LinkGroup = { key: string; label: ChoiceLabel; portrait?: Face; links: ChoiceLink[]; note: string; named?: true }
const describe = (end: ChoiceEnd) => [end.name, end.location].filter(Boolean).join(' · ')

function declaration(m?: Message) {
  if (m?.key !== '@card' || typeof m.args?.[0] !== 'string') return
  if (m.args.id !== undefined) return cardReference(m)
  if (!requiresCardId(m.args[0])) return namedCard(m.args[0])
}

// Locate a physical card in this seat's projection. Store neither the printed
// name of hidden ice nor its position at the moment the choice was made.
export function choiceLinks(v: View, language: Language, ...docked: (Face | undefined)[]) {
  const { title, t, translate, text } = language
  const groups = new Map<string, LinkGroup>()
  const separate: string[] = []
  const links: ChoiceLink[] = []
  if (!v.choices?.length) return { groups, separate, links }

  const faces = new Map<string, ChoiceEnd>()
  const servers = new Map<string, ChoiceEnd>()
  const hosted = new Set<string>()
  function add(face: Face, location?: string, label?: DisplayText, hidden: 'Facedown card' | 'Facedown ice' = 'Facedown card') {
    const name = face.id ? title(face) : language.hiddenTitle(hidden)
    faces.set(face.uid, { key: face.uid, face, name, location, label: label ?? plateName(name) })
    for (const child of face.hosted ?? []) {
      hosted.add(child.uid)
      add(child, translate(msg('Hosted on {0}', face.id ? titleMessage(face) : msg(hidden))))
    }
  }
  for (const face of docked) if (face) add(face)
  const copies = rigCopies(v.rig)
  for (const f of v.rig) {
    const copy = copies.get(f.uid)
    add(f, copy ? translate(msg('Copy #{0}', copy)) : undefined)
  }
  for (const s of v.servers) {
    const site = serverName(s.label)
    const name = translate(site)
    const label = language.locale === 'en' && site.args?.n ? display('S' + site.args.n) : name
    servers.set(s.id, { key: 'server:' + s.id, name, label })
    for (const f of s.root) add(f, name)
    s.ice.forEach((f, i) => {
      const count = s.ice.length
      const position = !i ? 'Innermost' : i === count - 1 ? 'Outermost' : undefined
      const depth = count === 1 ? '' : position ? language.phrase(!i ? 'inner' : 'outer', position) : '#' + (count - i)
      const where = count === 1 ? '' : position ? t(position) : translate(msg('ice {0} from outside', count - i))
      add(f, [name, where].filter(Boolean).join(' · '), display([label, depth].filter(Boolean).join(' · ')), 'Facedown ice')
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
    const { source, card, server, value, id } = choice
    const name = title({ id })
    const effect = translate(choice.effectMessage ?? msg('@legacy', choice.effect))
    const from: ChoiceEnd = faces.get(source) ?? {
      key: source, name, label: plateName(name), face: { uid: source, id },
    }
    const target = card ? faces.get(card) : server ? servers.get(server) : undefined
    // A declared name is a public design, never a link to a physical copy.
    const named = card || server ? undefined : declaration(choice.valueMessage)
    let to: ChoiceEnd
    if (target) to = target
    else if (named?.id) {
      const name = title(named)
      to = { name, label: name, face: { uid: '', id: named.id, face: named.face } }
    } else {
      const name = value ? translate(choice.valueMessage ?? msg('@legacy', value)) : t('Chosen card')
      to = { name, label: name }
    }
    const link = { key: JSON.stringify([source, card, server, value]), from, to, effect }
    links.push(link)
    register(from.key, to, link)
    if (from.key !== to.key) register(to.key, from, link)
    // Events, scored agendas and identities don't always have a visible
    // card. Keep their choices available from the turn divider as well.
    const rail = groups.get('rail')
    if (named && !rail?.named) groups.set('rail', {
      key: 'rail', named: true, label: to.name, portrait: from.face, links: [link, ...(rail?.links ?? [])], note: '',
    })
    else if (named || !faces.has(source) || hosted.has(source)) register('rail', { ...from, label: to.label }, link)
  }
  for (const s of v.servers) {
    if (groups.has('server:' + s.id) || s.root.some(f => groups.has(f.uid))) separate.push(s.id)
  }
  for (const group of groups.values()) {
    group.note = group.links.slice(0, 2).map(({ from, to, effect }) =>
      (group.key === from.key ? describe(to) : group.key === to.key ? describe(from) :
        from.name + ' → ' + describe(to)) + ' · ' + text(effect)).join('\n')
    if (group.links.length > 2) group.note += ' · ' + translate(msg('+{0} more', group.links.length - 2))
  }
  return { groups, separate, links }
}
