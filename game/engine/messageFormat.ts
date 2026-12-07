// Interpolate only after lookup. Names and other user input can contain
// dollar signs or even another placeholder, and must stay literal.
export type MessageValues = Record<string, string | number>
export function formatMessage(text: string, values?: MessageValues) {
  if (!values) return text
  return text.replace(/\{(\w+)\}/g, (slot, name) =>
    Object.hasOwn(values, name) ? String(values[name]) : slot)
}
export type Translate = typeof formatMessage
