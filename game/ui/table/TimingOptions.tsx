import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { alwaysReviewPrograms, pauseSettings, stops, timingChoices, timingMode, timingModes, type Stop, type TimingChoice } from '../../engine/timing.ts'
import type { View } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Select } from '../Select.tsx'
import { Glyph } from '../icons.tsx'
import { Readout } from './Readout.tsx'

const windows = Object.keys(stops) as Stop[]
const runStart = windows.indexOf('initiation')
const windowGroups = { Turn: windows.slice(0, runStart), Run: windows.slice(runStart) }

const windowHelp = {
  'start-window': 'Before turn-start abilities resolve.',
  response: 'Before and after either player takes an action.',
  'end-window': 'After discarding to hand size, before the turn ends.',
  initiation: 'As the run starts, before the first approach.',
  'approach-ice': 'When the Corp can rez the ice being approached.',
  'encounter-ice': 'When the Runner can break subroutines.',
  movement: 'Before the Runner decides whether to jack out.',
  inward: 'After continuing, before approaching the next ice.',
  'approach-server': 'Before reaching the attacked server.',
} as const satisfies Record<Stop, string>

type Props = {
  view: Pick<View, 'side' | 'stops' | 'manualFunding' | 'manualWindows'>
  disabled?: NativeDisabled
  pressed: (key: string) => void
}

export function TimingOptions({ view: v, disabled, pressed }: Props) {
  const { t } = useLanguage()
  const { label, key } = pauseSettings.all
  function option(id: TimingChoice) {
    const mode = timingMode(v, id)
    const name = t(timingChoices[id])
    const help = id === 'payment'
      ? t('Smart asks when the source matters. Always asks whenever you can pay more than one way.')
      : id === 'program-install'
      ? <>{t('Smart asks only when you need memory or request a review. Always asks whenever you could trash a program.')}
          <span>{alwaysReviewPrograms(v)
            ? t('Timing already reviews every install where you can trash programs.')
            : t('The memory meter’s “{0}” option applies once in this match.', { 0: t('Review next program install') })}</span></>
      : <>{t(windowHelp[id])}
          <span>{t('Smart pauses for likely plays. If able pauses for any legal play. Always pauses. Pass skips this window.')}</span></>
    return <div key={id} className="timingOption" data-mode={mode}>
      <Readout className="bare timingHelp" data-timing-help={id} label={name} localizedLabel
        aria-label={t('{0} details', { 0: name })} help={help} preferAbove>
        {name}
      </Readout>
      <Select aria-label={name} disabled={disabled || visibleLimit(v.manualWindows, 'selection')} value={mode} onChange={e => pressed('stop/' + id + '/' + e.target.value)}>
        {Object.entries(timingModes(id)).map(([policy, label]) =>
          <option key={policy} value={policy}>{t(label)}</option>)}
      </Select>
    </div>
  }
  return <>
    <div className="timingAll">
      <label>
        <input type="checkbox" checked={!!v.manualWindows} disabled={disabled} onChange={() => pressed(key)} />
        {t(label)}
      </label>
      <Readout className="bare timingHelp" data-timing-help="all" label={label}
        aria-label={t('{0} details', { 0: t(label) })}
        help={<>{t('Pause at every window, review payments and program installs, and choose the order of simultaneous abilities.')}
          {v.manualWindows && <span>{t('Turn this off to use your saved settings below.')}</span>}</>}>
        <Glyph name="info" />
      </Readout>
    </div>
    <fieldset className="timingGroup">
      <legend>{t('Payment')}</legend>
      {option('payment')}
    </fieldset>
    {v.side === 'runner' && <fieldset className="timingGroup">
      <legend>{t('Program installs')}</legend>
      {option('program-install')}
    </fieldset>}
    {Object.entries(windowGroups).map(([group, ids]) =>
      <fieldset key={group} className="timingGroup">
        <legend>{t(group === 'Turn' ? 'Turn windows' : 'Run windows')}</legend>
        {ids.map(option)}
      </fieldset>
    )}
  </>
}
