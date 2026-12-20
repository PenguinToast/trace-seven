import { readFileSync } from 'node:fs'
import { cards, rebootIds } from '../catalog.ts'
import { baseDesign } from '../reboot.ts'
import type { Locale } from '../ui/i18n/messages.ts'

type Side = { title: string; text: string }
type Local = Side & { alias?: string; faces: Side[] }
type Translation = { title?: string; text: string }

// Some reverse sides also act as standalone cards on the board. Keep just
// one translation for both presentations. Echo's two faces share a name
// but have different rules, so a match must include the full English text.
const faceKey = (face: Side) => JSON.stringify([face.title, face.text])
const designs = new Map([...rebootIds].map(id => [faceKey(cards[id]), id]))

export function rebootTranslations(locale: Exclude<Locale, 'en'>, base: (id: string) => Local) {
  const rows: Record<string, Translation> = JSON.parse(readFileSync(
    new URL('rebootTranslations/' + locale + '.json', import.meta.url), 'utf8'))
  const out: Record<string, string> = {}
  const unused = new Set(Object.keys(rows))
  for (const id of rebootIds) {
    const c = cards[id]
    const originalId = baseDesign(id)
    const original = originalId === id ? undefined : cards[originalId]
    const local = original && base(original.id)
    for (const [i, face] of [c, ...c.faces].entries()) {
      const suffix = i ? '/' + i : ''
      const key = 'local/' + c.code + suffix
      const design = (i && designs.get(faceKey(face))) || id + suffix
      const source = i ? original?.faces[i - 1] : original
      const translated = i ? local?.faces[i - 1] : local
      // Inherit only from the exact FFG design, and only if its rules still
      // agree. A change to an ability requires an explicit translation.
      const title = translated ? translated.title + ' (Reboot)' : rows[design]?.title
      const inherit = source?.text === face.text
      const text = inherit ? translated?.text : rows[design]?.text
      if (!title || !text) throw new Error('Missing Reboot translation: ' + locale + '/' + design)
      if (!inherit) unused.delete(design)
      out[key + '/title'] = title
      out[key + '/text'] = text
    }
    if (local?.alias) out['local/' + c.code + '/alias'] = local.alias + ' (Reboot)'
  }
  if (unused.size) throw new Error('Stale Reboot translation: ' + locale + '/' + [...unused].join(', '))
  return out
}
