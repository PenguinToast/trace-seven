import { catalogKey } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { useCardArt } from './cards/artwork.ts'
import { useState } from 'react'
import { cards } from '../catalog.ts'
import type { Collection, Heist } from '../heist/model.ts'
import { bossFor, corps, corpPlans, divisions, factionFor, factionKeys, lineups, opponent, type CorpKey, type Division } from '../heist/plans.ts'
import { identityName } from './cards/names.ts'
import { CardLink, useHeistText } from './heistCards.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'
import { Readout } from './table/Readout.tsx'
import './heistOpposition.css'

export function RivalName({ h, faction }: { h: Heist; faction: CorpKey }) {
  const { t, cardName, names } = useHeistText()
  const boss = h.job === 'hq' && bossFor(h)
  const rival = boss || opponent(h)
  const title = cardName(rival.identity)
  const short = faction === 'hb' ? 'HB' : corps[faction].name
  return <Readout className="heistTipLink rivalName" label={title} help={names(t(catalogKey(rival.summary)))}>
    <span>{identityName(title)}</span>
    <span>{t(catalogKey(short))}</span>
  </Readout>
}

export function CorpBrief({ id, faction }: { id: Division; faction: CorpKey }) {
  const { t, names } = useLanguage()
  const { identity, summary } = divisions[id]
  return <div className="corpBrief">
    <CardLink id={identity} note={t(catalogKey(corps[faction].name))} />
    <span>{names(t(catalogKey(summary)))}</span>
  </div>
}

export function CorpFiles({ seen = {}, recent }: { seen: Collection['opposition']; recent?: Division }) {
  const { t, cardName, names } = useHeistText()
  const cardArt = useCardArt()
  const known = (id: Division) => seen[id] !== undefined
  const initial = recent && known(recent) ? recent : factionKeys.flatMap(f => lineups[f]).find(known) ?? 'jinteki'
  const [faction, show] = useState(() => factionFor(divisions[initial].identity)!)
  const [files, pick] = useState<Partial<Record<CorpKey, Division>>>({ [faction]: initial })
  const selected = files[faction] ?? lineups[faction].find(known) ?? faction
  return <section className="corpFiles" aria-label={t('Corp files')}>
    <div className="corpTeams" role="group" aria-label={t('Corp factions')}>
      {factionKeys.map(f => {
        const found = lineups[f].filter(known)
        return <button key={f} aria-pressed={faction === f} data-faction={f}
          onClick={() => show(f)}>
          {t(catalogKey(f === 'hb' ? 'HB' : corps[f].name))}<span>{found.length}/{lineups[f].length}</span>
        </button>
      })}
    </div>
    <div className="divisionChoices" role="group" aria-label={t(catalogKey(corps[faction].name))} data-faction={faction}>
      {lineups[faction].map(id => {
        const best = seen[id]
        if (best === undefined) return <div key={id} className="sealedFile">
          <Glyph name="lock" />{t('Unknown')}
        </div>
        return <button key={id} aria-pressed={id === selected} onClick={() => pick({ ...files, [faction]: id })}>
          <span className="divisionArt" style={{ backgroundImage: 'url(' + cardArt(cards[divisions[id].identity].art) + ')' }} />
          <span>{identityName(cardName(divisions[id].identity))}</span><small>{best ? t('Cleared') + ' ' + levels[best - 1] : t('Met')}</small>
        </button>
      })}
    </div>
    {known(selected) ? <div className="divisionDetail" key={selected} aria-live="polite">
      <CorpBrief id={selected} faction={faction} />
      <div className="possiblePlans">
        <small>{t('Possible plans')}</small>
        {divisions[selected].plans.map(plan => <Readout key={plan} className="heistTipLink"
          label={t(corpPlans[plan].title)} help={names(t(corpPlans[plan].summary))}>{t(corpPlans[plan].title)}</Readout>)}
      </div>
    </div> : <p className="divisionDetail">{t('Finish a heist against')} {t(catalogKey(corps[faction].name))} {t('to open a file, win or lose.')}</p>}
    <p className="fileRule">
      {t(lineups[faction].every(known) ? 'At Security IV, a commander takes over the finale.' :
        'Each faction sends a different opponent until you’ve met all three.')}
    </p>
  </section>
}
