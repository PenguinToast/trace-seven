import { guideTitle, labels } from './publicGuides/copy.ts'
import { preferredLocale, translated } from './i18n/messages.ts'

// The HTML and links already work. Apply the same device preference as the
// game without starting an account session or downloading the game bundle.
let saved: string | null = null
try { saved = localStorage.getItem('language') } catch { /* Storage can be disabled. */ }
const locale = preferredLocale(saved, navigator.languages)
if (locale !== 'en') {
  document.documentElement.lang = locale
  const index = translated.indexOf(locale)
  for (const element of document.querySelectorAll('.playGuide :is(h1, h2, p, .guideAction)')) {
    const label = labels[element.textContent ?? '']
    if (label) element.textContent = label[index]
  }
  document.title = guideTitle(document.querySelector('h1')!.textContent!)
  document.querySelector('meta[name="description"]')!.setAttribute('content', document.querySelector('header p')!.textContent!)
  document.querySelector('.entryLogo')?.setAttribute('aria-label', labels['Trace Seven home'][index])
}
