import { catalogKey } from '../i18n/messages.ts'
import { english, msg } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import { systemId, type SystemPrinting } from '../../heist/physical.ts'
import { safeExitCredits } from '../../heist/rules.ts'
import { systems } from '../../heist/systems.ts'
import { displayKeywords } from '../table/keywordText.tsx'
import { systemPrintingForId } from './systemArt.ts'
import './systemRules.css'

// Only a revealed scenario printing has these branches. A regular agenda
// serving as an Audit project keeps its own rules and never grants hardware.
function outcomes({ form, card, system }: SystemPrinting) {
  const { boonMessage, threat } = systems[system]
  if (form === 'hardware') return [
    { side: 'runner', title: 'While installed', note: msg('Hardware'), text: boonMessage },
  ]
  if (form === 'upgrade') return [
    { side: 'corp', title: 'While rezzed', note: msg('Trash {0}₡', card.trash!), text: msg(threat) },
  ]
  const contract = form === 'contract'
  const upgrade = systemPrintingForId(systemId(system, 'upgrade'))!.card
  return [
    {
      side: 'runner', title: contract ? 'You trash it and win' : 'Steal it and win',
      note: msg(contract ? 'Hardware + favor' : 'Hardware'),
      text: msg('Starts installed in every later job. {0}', boonMessage),
    },
    {
      side: 'corp', title: contract ? 'Lose the raid' : 'If scored or the raid fails',
      note: msg('Finale upgrade · Trash {0}₡', upgrade.trash!), text: msg('Starts rezzed. {0}', msg(threat)),
    },
    {
      side: 'off', title: 'Win without it', note: msg('+{0}₡ in the finale', safeExitCredits),
      text: msg(contract ? 'It goes offline. No favor if the Corp trashes it.' : 'It goes offline unless the Corp scored it.'),
    },
  ]
}

export function SystemRules({ print }: { print: SystemPrinting }) {
  const language = useLanguage()
  const { t, translate } = language
  return <div className="systemRules">
    {outcomes(print).map(({ title, note, text, side }) => <div key={side} data-result={side}>
      <span><b>{t(catalogKey(title))}</b><span>{translate(note)}</span></span>
      {displayKeywords(translate(text), undefined, language, english(text))}
    </div>)}
  </div>
}

// The delegated hover and long-press preview is outside React. Build only
// inert text there so a held card can't trigger a keyword or board action.
export function systemPreview(print: SystemPrinting, { t, translate }: Language) {
  const notes = document.createElement('div')
  notes.className = 'previewNotes'
  const rows = document.createElement('div')
  rows.className = 'systemRules'
  for (const { title, note, text, side } of outcomes(print)) {
    const row = document.createElement('div')
    row.dataset.result = side
    const heading = document.createElement('span')
    const label = document.createElement('b')
    const tag = document.createElement('span')
    label.textContent = t(catalogKey(title))
    tag.textContent = translate(note)
    heading.append(label, tag)
    row.append(heading, translate(text))
    rows.append(row)
  }
  notes.append(rows)
  return notes
}
