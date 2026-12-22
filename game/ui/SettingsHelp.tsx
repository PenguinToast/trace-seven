import { display } from './i18n/slots.ts'
import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { Readout } from './table/Readout.tsx'
import { pending } from './disabled.ts'

// Keep the explanation available to the control's screen reader users
// even when the adjacent help button's popover is closed.
export function SettingsHelp({ id, label, help }: { id: string; label: string; help: string }) {
  const { t } = useLanguage()
  return <Readout className="bare settingsHelp" data-settings-help={id} label={label} localizedLabel
    aria-label={t('{0} details', { 0: display(label) })} help={<span id={id + '-note'}>{help}</span>} preferAbove>
    <Glyph name="info" />
  </Readout>
}

export function PaceSetting<T extends string>({ id, label, help, choices, caption, value, select, busy }: {
  id: 'speed' | 'opponent-pace'
  label: string
  help: string
  choices: readonly T[]
  caption: (choice: T) => string
  value: T
  select: (choice: T) => void
  busy?: boolean
}) {
  return <fieldset className="playSpeed" data-opponent-pace={id === 'opponent-pace' || undefined}
    aria-label={label} aria-describedby={id + '-note'} disabled={pending(busy)}>
    <legend><span className="settingName">
      {label}
      <SettingsHelp id={id} label={label} help={help} />
    </span></legend>
    <div>{choices.map(choice => (
      <label key={choice}>
        <input type="radio" name={id} value={choice} checked={value === choice} onChange={() => select(choice)} />
        {caption(choice)}
      </label>
    ))}</div>
  </fieldset>
}
