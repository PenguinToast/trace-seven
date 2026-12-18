import { guideLabels } from './i18n/guides.ts'
import { preferredLocale, translated } from './i18n/messages.ts'

// The HTML and links already work. Apply the same device preference as the
// game without starting an account session or downloading the game bundle.
let saved: string | null = null
try { saved = localStorage.getItem('language') } catch { /* Storage can be disabled. */ }
const locale = preferredLocale(saved, navigator.languages)
if (locale !== 'en') {
  document.documentElement.lang = locale
  const index = translated.indexOf(locale)
  const labels = new Map(Object.entries(guideLabels))
  for (const element of document.querySelectorAll('.playGuide h1, .playGuide p, .guideAction')) {
    const label = labels.get(element.textContent ?? '')
    if (label) element.textContent = label[index]
  }
  document.querySelector('.entryLogo')?.setAttribute('aria-label', guideLabels['Trace Seven home'][index])
}
