// Interpolate only after lookup. Names and other user input can contain
// dollar signs or even another placeholder, and must stay literal.
export type MessageValues = Record<string, string | number>
export function formatMessage(text: string, values?: MessageValues) {
  if (!values) return text
  return text.replace(/\{(\w+)\}/g, (slot, name) =>
    Object.hasOwn(values, name) ? String(values[name]) : slot)
}
export type Translate = typeof formatMessage

// Explicitly literal wire data (e.g. a player-supplied puzzle title or
// formatted amount). The brand is checked at authoring time only. A string
// is never searched for card names or reinterpreted as another template.
declare const opaqueValue: unique symbol
export type OpaqueString = string & { readonly [opaqueValue]: true }
export function opaque(value: string): OpaqueString { return value as OpaqueString }

// Only public, already projected values belong here. Literal argument strings
// (including player names) are never interpreted as templates or translated.
export interface Message { key: string; args?: Record<string, Message | string | number> }
type Slot = Message | string | number

export function named(key: string, args: Record<string, Slot>): Message { return { key, args } }
export function msg(key: string, ...args: Slot[]): Message {
  return args.length ? named(key, Object.fromEntries(args.entries())) : { key }
}

// The canonical English spelling stays stable across locale changes and
// replay formats. Extra card metadata must never enter a rendered caption.
export function english({ key, args }: Message): string {
  if (!args) return key
  if (key === '@card' || key === '@legacy') return String(args[0])
  if (key === '@join') {
    const parts: string[] = []
    for (let i = 0; Object.hasOwn(args, i); i++) parts.push(english(args[i] as Message))
    return parts.join(String(args.separator))
  }
  const values: MessageValues = Object.create(null)
  for (const [name, value] of Object.entries(args))
    values[name] = typeof value === 'object' ? english(value) : value
  return formatMessage(key, values)
}

// Data-driven labels such as a chapter heading, glossary term or server
// error use exact catalog lookup. Never pass a card name, player input
// or an assembled sentence here. Interpolate those through typed slots.
declare const catalogValue: unique symbol
export type CatalogKey = string & { readonly [catalogValue]: true }

export function catalogKey(key: string): CatalogKey {
  return key as CatalogKey
}
