import { renderToStaticMarkup } from 'react-dom/server'
import { cards } from '../catalog.ts'
import { language } from '../ui/i18n/translator.ts'
import { Glyph } from '../ui/icons.tsx'
import { symbolParts } from '../ui/symbols.ts'
import traditional from './languages/zh-Hant.json' with { type: 'json' }

// Use the same named-card substitutions and symbols as the inspector, including identity backs.
const pack = language('zh-Hant', traditional)
const rules: Record<string, string> = {}
const symbols: Record<string, string> = {}
for (const card of Object.values(cards)) {
  const localized = pack.card(card)
  for (const [i, face] of [localized, ...localized.faces].entries()) {
    rules[i ? card.code + '/' + i : card.code] = face.text
    for (const part of symbolParts(face.text) ?? []) {
      if (typeof part !== 'string') {
        const key = part.raw.match(/\[[\w-]+\]/)?.[0]
        if (key) symbols[key] ??= renderToStaticMarkup(<Glyph name={part.icon} />)
      }
    }
  }
}
console.log(JSON.stringify({ rules, symbols }))
