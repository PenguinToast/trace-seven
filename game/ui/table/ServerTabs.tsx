import { msg, serverName, type Message } from '../../engine/messages.ts'
import type { Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Action, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { installFollowup, runDestination } from './board.ts'
import type { installIntent } from './installIntent.ts'
import { priceLabel } from './presentation.ts'
import { Readout } from './Readout.tsx'
import { RunWarningTip } from './RunWarning.tsx'
import type { BoardControls } from './useTableControls.ts'
import './serverTabs.css'

export function destinationLabel(a: Action, t: Translate, compact?: boolean) {
  const run = runDestination(a)
  const verb = run ? 'Run'
    : a.replaces?.length ? 'Replace'
    : a.kind === 'play' || a.installCost != null ? 'Install'
    : 'Select'
  // A free install fits on one line even in the narrowest ice lane.
  const freeInstall = compact && verb === 'Install' && (a.installCost ?? a.creditCost) === 0
  const price = freeInstall ? '' : priceLabel(a)
  const clicks = run && a.clickCost
  return <span>
    {run && <><Glyph name="up" /> </>}{t(verb)}
    {price && ' · ' + price}
    {!!clicks && (a.kind === 'run' || clicks > 1) && <> · {clicks}<Glyph name="click" /></>}
  </span>
}

type Status = { role?: 'breach' | 'success'; label: Message }

export function serverStatus(run: View['run'], id: string): Status | undefined {
  if (!run?.traversal || run.phase === 'run-end') return
  const { replacement } = run
  if (replacement?.target === id) {
    const count = replacement.total ?? 0
    return { role: 'breach', label: count > 1 ? msg('Breach ×{0}', count) : msg('Breach') }
  }
  if (run.server !== id) return
  return replacement ? { role: 'success', label: msg('Success') } : { label: msg('Running') }
}

type Props = {
  controls: BoardControls
  name: string
  dest?: Action
  warning?: Message
  prohibited?: Message
  install: ReturnType<typeof installIntent>
  pile: boolean
  status?: Status
  compact?: boolean
}

// The section handles primary clicks and drops. Its name button provides
// the same action to keyboard users. Tooltip taps never select the site.
export function ServerTabs({ controls, name, dest, install, pile, status, compact, warning, prohibited }: Props) {
  const { t, translate } = useLanguage()
  const { chooseInstall, zone, v } = controls
  if (dest && install) {
    const manage = install.manageMessage && translate(install.manageMessage)
    const secondary = install.secondaryMessage && translate(install.secondaryMessage)
    const shortInstall = compact && !dest.serverInstall && dest.installCost === 0
    return <div className="siteEdge installActions" title={translate(install.hintMessage)}>
      <span className="siteVerb" aria-hidden="true">{shortInstall ? t('Install') : translate(install.labelMessage)}</span>
      {secondary && (
        <button
          className="manageInstall"
          aria-label={secondary + ' · ' + translate(serverName(name))}
          aria-description={manage}
          title={manage}
          data-drop={controls.drag && controls.drag === dest.card ? dest.key : undefined}
          aria-haspopup="dialog"
          onClick={e => {
            e.stopPropagation()
            if (e.detail <= 1 || installFollowup(e.detail, dest, controls.chosen)) chooseInstall(dest)
          }}
        >{compact ? t('Trash installed…') : secondary}</button>
      )}
    </div>
  }
  if (warning) return <div className="siteEdge">
    <span className="siteVerb">
      <span aria-hidden="true">{t('Run')}</span>
      <span onClick={e => e.stopPropagation()}><RunWarningTip reason={warning} /></span>
    </span>
  </div>
  if (prohibited) return <div className="siteEdge" onClick={e => e.stopPropagation()}>
    <Readout className="siteVerb unavailableAction" aria-disabled="true" localizedLabel label={translate(msg('Run {0}', serverName(name)))}
      heading={false} help={<>{richText(translate(prohibited))}</>}>
      <span><Glyph name="up" /> {t('Run')}</span>
    </Readout>
  </div>
  if (!dest && !pile && !status) return null
  // A decision on the attacked server takes precedence over its status.
  return <div className="siteEdge" aria-hidden="true">
    {dest ? <span className="siteVerb">{destinationLabel(dest, t, compact)}</span>
      : pile ? <span className="siteVerb discardCue">
          {zone?.discard === 'corp' ? t('Choosing') : (
            <span>{v.phase === 'choice' ? t('Choose') : t('Plays')} <Glyph name="launch" /></span>
          )}
        </span>
      : <span className="siteVerb runningTab">
          <span>{status?.role === 'success' && <Glyph name="check" />}{status && translate(status.label)}</span>
        </span>}
  </div>
}
