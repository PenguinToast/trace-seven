import { Fragment, type ReactElement, type ReactNode } from 'react'
import type { Locale } from './i18n/messages.ts'
import { richText } from './richText.tsx'

type Inline = ReactElement | ((before: string, after: string) => ReactElement)
export type ProsePart = string | Inline

// Even display:inline buttons form atomic boxes. Both browsers can break
// between a box and a comma, or between an opening quote and the box.
// Put the marks in the button's text flow so they follow a multiline name.
const opening = /(?:[\p{Ps}\p{Pi}¿¡"'][\u00a0\u202f]*|(?<!\p{Script=Latin})\p{Script=Latin}+[’'])+$/u
const closingMarks = (quotes: string) =>
  new RegExp(String.raw`^(?:[\u00a0\u202f]*(?:[’']s\b|[\p{Pe}\p{Pf},.;:!?…、。，．；：！？"'${quotes}]))+`, 'u')
// German closes „…“ with the mark that opens an English quotation.
const closing = closingMarks('')
const germanClosing = closingMarks('“‘')

export function proseSpaces(text: string, locale?: Locale) {
  return locale === 'fr' ? text.replace(/(?<=«) | (?=[»;:!?…])/g, '\u00a0') : text
}

export function linkLabel(label: ReactNode, before?: string, after?: string) {
  return before || after ? <>{mark(before)}<span className="linkLabel">{label}</span>{mark(after)}</> : label
}

// A browser translator may reparent even a single space. Keep each run of
// text in its own element so React inserts and removes links relative to
// stable siblings. Keep the links themselves in place for focus and help.
function mark(text?: string) {
  return text && <span>{text}</span>
}

function prose(text: string) {
  const content = richText(text)
  return typeof content === 'string' ? mark(content) : content
}

export function linkedText(input: ProsePart[], locale?: Locale) {
  // Structured messages can split even the space and quote into two
  // slots. Read all the text between controls before deciding where to wrap.
  const links: Inline[] = [], gaps = ['']
  for (const part of input) {
    if (typeof part === 'string') gaps[links.length] += part
    else {
      links.push(part)
      gaps.push('')
    }
  }
  const end = locale === 'de' ? germanClosing : closing
  let rest = proseSpaces(gaps[0], locale)
  const result = links.map((link, i) => {
    const next = proseSpaces(gaps[i + 1], locale)
    const before = opening.exec(rest)?.[0] ?? ''
    const after = end.exec(next)?.[0] ?? ''
    const plain = rest.slice(0, rest.length - before.length)
    rest = next.slice(after.length)
    const marked = typeof link === 'function' ? link(before, after)
      : before || after ? <span className="punctuatedSymbol">{mark(before)}{link}{mark(after)}</span> : link
    return <Fragment key={i}>{prose(plain)}{marked}</Fragment>
  })
  if (rest) result.push(<Fragment key="end">{prose(rest)}</Fragment>)
  return result
}
