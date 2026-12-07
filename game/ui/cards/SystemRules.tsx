import type { Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { systemId, type SystemPrinting } from '../../heist/physical.ts'
import { safeExitCredits } from '../../heist/rules.ts'
import { systems } from '../../heist/systems.ts'
import { keywordText } from '../table/keywordText.tsx'
import { systemPrintingForId } from './systemArt.ts'
import './systemRules.css'

// Only a revealed scenario printing has these branches. A regular agenda
// serving as an Audit project keeps its own rules and never grants hardware.
function outcomes({ form, card, system }: SystemPrinting) {
  const { boon, threat } = systems[system]
  if (form === 'hardware') return [
    { side: 'runner', title: 'While installed', note: 'Hardware', text: boon },
  ]
  if (form === 'upgrade') return [
    { side: 'corp', title: 'While rezzed', note: 'Trash ' + card.trash + '₡', text: threat },
  ]
  const contract = form === 'contract'
  const upgrade = systemPrintingForId(systemId(system, 'upgrade'))!.card
  return [
    {
      side: 'runner', title: contract ? 'You trash it and win' : 'Steal it and win',
      note: contract ? 'Hardware + favor' : 'Hardware',
      text: 'Starts installed in every later job. ' + boon,
    },
    {
      side: 'corp', title: contract ? 'Lose the raid' : 'If scored or the raid fails',
      note: 'Finale upgrade · Trash ' + upgrade.trash + '₡', text: 'Starts rezzed. ' + threat,
    },
    {
      side: 'off', title: 'Win without it', note: '+' + safeExitCredits + '₡ in the finale',
      text: contract ? 'It goes offline. No favor if the Corp trashes it.' : 'It goes offline unless the Corp scored it.',
    },
  ]
}

export function SystemRules({ print }: { print: SystemPrinting }) {
  const { t } = useLanguage()
  return <div className="systemRules">
    {outcomes(print).map(({ title, note, text, side }) => <div key={side} data-result={side}>
      <span><b>{t(title)}</b><span>{t(note)}</span></span>
      {keywordText(text)}
    </div>)}
  </div>
}

// The delegated hover and long-press preview is outside React. Build only
// inert text there so a held card can't trigger a keyword or board action.
export function systemPreview(print: SystemPrinting, t: Translate) {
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
    label.textContent = t(title)
    tag.textContent = t(note)
    heading.append(label, tag)
    row.append(heading, t(text))
    rows.append(row)
  }
  notes.append(rows)
  return notes
}
