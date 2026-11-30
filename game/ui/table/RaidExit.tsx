import { useState } from 'react'
import { missionName, payloadText } from '../heistContracts.tsx'
import { type Heist, type Site } from '../../heist/model.ts'
import { safeExitCredits } from '../../heist/rules.ts'
import { pushBy, raceRaid } from '../../heist/timing.ts'
import { cards } from '../../catalog.ts'
import { theftWarning } from '../../heist/reinforcement.ts'
import { systems } from '../../heist/systems.ts'
import type { Action } from '../../types.ts'
import { shortThreat, systemIcons } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { HeistCard } from '../heistCards.tsx'
import { Modal } from '../shared.tsx'
import { ScoutClues } from './RaidBoard.tsx'
import { bonusGoal, bonusTargets, thinGrip, timeLeft } from './raidGoals.ts'
import type { TableControls } from './useTableControls.ts'

type Props = {
  controls: Pick<TableControls, 'board' | 'options'>; disabled: boolean
  h: Heist; site: Site; extract: Action; push: Action
}

export function RaidExit({ controls, disabled, h, site, extract, push }: Props) {
  const { v, pressed, control, chosen, cancel } = controls.board
  const { advice, requestHint } = controls.options
  const [review, show] = useState(true)
  const system = systems[site.system]
  const targets = bonusTargets(v.heist!)
  const secured = push.mode === 'theft'
  const due = pushBy(v.heist!, v.turn)
  const grip = thinGrip(v)
  const guard = theftWarning(h, site, v.heist!.scouts)
  function inspect() {
    show(false)
    requestAnimationFrame(() => {
      const target = document.querySelector<HTMLElement>('.arena [data-site="' + targets[0] + '"]')
      target?.scrollIntoView({ block: 'center', inline: 'center' })
      target?.querySelector<HTMLElement>('.sitename')?.focus({ preventScroll: true })
    })
  }
  const hint = advice && <p className="hint" role="status">{advice.reason}</p>
  return <>
    <div className="task raidReview">
      <button aria-haspopup="dialog" onClick={() => { if (chosen) cancel(); show(true) }}>
        <Glyph name="heist" /> Review exit options <Glyph name="arrow" />
      </button>
      {!review && hint}
    </div>
    {review && !chosen && <Modal close={() => show(false)} label="Heist exit options">
      <section className="raidExit">
        <div className="raidOffer">
          <div className="raidLeave">
            <small><Glyph name="check" /> {missionName(site)} · Objective met</small>
            <h2>{secured ? 'Choose your payout' : 'Leave or push?'}</h2>
            <HeistCard id={site.loot} unlock={site.loot} preview note={secured ? 'Loot secured' : 'Loot at stake'} />
            <p><b>Leave</b> · Card + {safeExitCredits}₡ at HQ. {system.name} goes offline.</p>
            {(v.heist!.plan || v.heist!.ice) && <div className="raidSignals">
              Saved intel <ScoutClues report={v.heist!} />
            </div>}
          </div>
          <div className="raidPush">
            <h3><Glyph name={systemIcons[site.system]} /> {site.audit ? 'Push for the project' : (secured ? 'Take ' : 'Push for ') + system.name + ' · No cash'}</h3>
            {!secured && <>
            <p><b>{bonusGoal(v)}</b> by the end of turn {due}.</p>
            <p className="raidTime" data-final={v.turn === due || undefined}><Glyph name="lock" /> {timeLeft(v, due)}{raceRaid(v.heist!) && ' · Corp ' + v.corp.points + '/' + v.corp.goal}</p>
            <div className="raidTargets">
              {targets.map(id => {
                const server = v.servers.find(s => s.id === id)
                if (!server) return null
                const hidden = server.ice.filter(ice => !ice.id).length
                const count = server.ice.length
                const ice = !count ? 'No ice' : count === hidden ? count + ' hidden ice'
                  : count + ' ice' + (hidden ? ' (' + hidden + ' hidden)' : '')
                const visible = server.ice.filter(f => f.id)
                const single = visible.length === 1 && count === 1 ? cards[visible[0].id!] : undefined
                return <span key={id}>{server.label} · {single ? single.title + ' · ' + single.subtypes[0] : ice}</span>
              })}
              <button onClick={inspect} aria-label="Inspect board"><Glyph name="search" /> <span>Inspect board</span></button>
            </div>
            </>}
            <div className="raidEffect" data-side="runner">
              <Glyph name="check" /><span><strong>{secured ? 'Keep both' : 'Success · Keep both'}</strong><span>{site.audit ? payloadText(undefined) : system.boon}</span>{guard && <span className="guardCost">{guard}</span>}</span>
            </div>
            {!secured && <div className="raidEffect" data-side="corp">
              <Glyph name="close" /><span><strong>Miss · No card. Corp keeps {system.name}</strong><span>{system.threat}</span><span className="briefThreat">{shortThreat[site.system]}</span></span>
            </div>}
          </div>
        </div>
        {!secured && <p className="raidWarning">{grip ? grip.label + ' · ' + grip.tip : 'Flatlining ends the whole heist.'}</p>}
        {hint}
        <div className="raidDecision">
          <button aria-pressed={!!advice} onClick={advice ? cancel : requestHint}>{advice ? 'Hide hint' : 'Hint'}</button>
          {[extract, push].map(a => <button key={a.key} {...control(a)} data-exit={a.mode}
            disabled={disabled} onClick={e => { if (e.detail < 2) pressed(a.key) }}>{a.mode === 'extract' ? 'Card + ' + safeExitCredits + '₡' : a.mode === 'theft' ? 'Take both' : 'Risk it'}</button>)}
        </div>
      </section>
    </Modal>}
  </>
}
