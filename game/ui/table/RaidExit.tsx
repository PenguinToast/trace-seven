import { useState } from 'react'
import { missionName, payloadText } from '../heistContracts.tsx'
import { type Site } from '../../heist/model.ts'
import { jobTurns, safeExitCredits } from '../../heist/rules.ts'
import { systems } from '../../heist/systems.ts'
import type { Action } from '../../types.ts'
import { systemIcons } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { HeistCard } from '../heistCards.tsx'
import { Modal } from '../shared.tsx'
import { ScoutClues } from './RaidBoard.tsx'
import { bonusGoal, bonusTargets, timeLeft } from './raidGoals.ts'
import type { TableControls } from './useTableControls.ts'

type Props = {
  controls: Pick<TableControls, 'board' | 'options'>; disabled: boolean
  site: Site; extract: Action; push: Action
}

export function RaidExit({ controls, disabled, site, extract, push }: Props) {
  const { v, pressed, control, chosen, cancel } = controls.board
  const { advice, requestHint } = controls.options
  const [review, show] = useState(true)
  const system = systems[site.system]
  const targets = bonusTargets(v.heist!)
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
            <h2>Leave or push?</h2>
            <HeistCard id={site.loot} unlock={site.loot} preview note="Loot at stake" />
            <p><b>Leave</b> with this card and {safeExitCredits}₡ for the finale. {system.name} goes offline.</p>
            {(v.heist!.plan || v.heist!.ice) && <div className="raidSignals">
              Saved intel <ScoutClues report={v.heist!} />
            </div>}
          </div>
          <div className="raidPush">
            <h3><Glyph name={systemIcons[site.system]} /> {site.audit ? 'Push for the project' : 'Push for ' + system.name + ' · No cash'}</h3>
            <p><b>{bonusGoal(v)}</b> by the end of turn {jobTurns(site.job)}.</p>
            <p className="raidTime" data-final={v.turn === jobTurns(site.job) || undefined}><Glyph name="lock" /> {timeLeft(v)}</p>
            <div className="raidTargets">
              {targets.map(id => {
                const server = v.servers.find(s => s.id === id)
                if (!server) return null
                const hidden = server.ice.filter(ice => !ice.id).length
                const count = server.ice.length
                const ice = !count ? 'No ice' : count === hidden ? count + ' hidden ice'
                  : count + ' ice' + (hidden ? ' (' + hidden + ' hidden)' : '')
                return <span key={id}>{server.label} · {ice}</span>
              })}
              <button onClick={inspect} aria-label="Inspect board"><Glyph name="search" /> <span>Inspect board</span></button>
            </div>
            <div className="raidEffect" data-side="runner">
              <Glyph name="check" /><span><strong>Success · Card and {site.audit ? 'project' : system.name}</strong><span>{site.audit ? payloadText(undefined) : system.boon}</span></span>
            </div>
            <div className="raidEffect" data-side="corp">
              <Glyph name="close" /><span><strong>Miss · No card. Corp keeps {system.name}</strong><span>{system.threat}</span></span>
            </div>
          </div>
        </div>
        <p className="raidWarning">Flatlining ends the whole heist.</p>
        {hint}
        <div className="raidDecision">
          <button aria-pressed={!!advice} onClick={advice ? cancel : requestHint}>{advice ? 'Hide hint' : 'Hint'}</button>
          {[extract, push].map(a => <button key={a.key} {...control(a)} data-exit={a.mode}
            disabled={disabled} onClick={e => { if (e.detail < 2) pressed(a.key) }}>{a.label}</button>)}
        </div>
      </section>
    </Modal>}
  </>
}
