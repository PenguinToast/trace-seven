import { display } from './i18n/slots.ts'
import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { Readout } from './table/Readout.tsx'

// Keep the explanation available to the control's screen reader users
// even when the adjacent help button's popover is closed.
export function SettingsHelp({ id, label, help }: { id: string; label: string; help: string }) {
  const { t } = useLanguage()
  return <Readout className="bare settingsHelp" data-settings-help={id} label={label} localizedLabel
    aria-label={t('{0} details', { 0: display(label) })} help={<span id={id + '-note'}>{help}</span>} preferAbove>
    <Glyph name="info" />
  </Readout>
}
