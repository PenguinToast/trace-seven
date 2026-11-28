import { lessonTerms } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'

export function LessonText({ children }: { children: string }) {
  return lessonTerms(children).map(({ text, term }, i) => term
    ? <Readout key={i + term.label} className="lessonTerm" aria-label={text} {...term}>{text}</Readout>
    : text)
}
