import { catalogKey } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { useState, type ReactNode } from 'react'
import { Modal } from './shared.tsx'
import './heistBook.css'

type Page = { name: string; count?: string; content: ReactNode }

// A page keeps its selections and its own scroll position. Don't load a
// shelf of full-size artwork until the player actually opens that page.
export function HeistBook({ title, pages, initial = pages[0].name, close }: {
  title: string; pages: Page[]; initial?: string; close: () => void
}) {
  const { t } = useLanguage()
  const [visited, setVisited] = useState([initial])
  const current = visited[0]
  return <Modal wide label={title} close={close}>
    <div className="heistBook">
      <header>
        <h2>{title}</h2>
        <div role="group" aria-label={title} className="bookTabs">
          {pages.map(({ name, count }) =>
            <button key={name} aria-pressed={current === name}
              onClick={() => setVisited([name, ...visited.filter(n => n !== name)])}>
              {t(catalogKey(name))}{count && <span>{count}</span>}
            </button>)}
        </div>
      </header>
      {pages.map(({ name, content }) => visited.includes(name) &&
        <section className="bookPage" key={name} aria-label={t(catalogKey(name))} hidden={name !== current}>{content}</section>)}
    </div>
  </Modal>
}
