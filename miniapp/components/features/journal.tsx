import { t } from '@/lib/i18n'
import * as m from 'motion/react-m'
import { controlSpring } from '@/components/ui/motion'
import { useReducedMotion } from 'motion/react'
import { useId, useRef, useMemo, useState, useEffect } from 'react'
import { useRequest, useSession } from '@/hooks/session'
import { useClock } from '@/hooks/use-clock'
import { botUrl } from '@/lib/config'
import { haptic, openLink } from '@/lib/telegram'
import { clockTime } from '@/lib/format'
import { ENTRY_KINDS, filterEntries, groupByDay, entrySummary, entryTitle } from '@/lib/journal'
import type { Entry } from '@/types/model'
import { Icon, Button, Empty, Avatar } from '@/components/ui/controls'

const filters = [
  ['all', 'all'],
  ['deleted', 'filterDeleted'],
  ['edited', 'filterEdited'],
  ['media', 'media'],
] as const

export function Author({ entry, avatar = false }: { entry: Entry; avatar?: boolean }) {
  const name = entryTitle(entry)
  const { username } = entry.chat
  const url = username && /^[a-zA-Z0-9_]+$/.test(username) ? botUrl(username) + '?profile' : null
  const content = avatar ? <Avatar name={name} src={null} size={44} /> : <span>{name}</span>
  const className = avatar ? 'author-photo' : 'name'
  if (!url) return <span className={className}>{content}</span>
  return (
    <button
      type="button"
      className={className}
      aria-label={t('authorProfile', { name })}
      onClick={() => openLink(url)}
    >
      {content}
    </button>
  )
}
export function Entries({ entries }: { entries: Entry[] }) {
  const { open } = useSession()
  return (
    <>
      {entries.map((entry) => (
        <li key={entry.id} className="item">
          <Author entry={entry} avatar />
          <Author entry={entry} />
          <button type="button" className="item-open" onClick={() => open(entry)}>
            <span className="sr-only">
              {t(ENTRY_KINDS[entry.kind])} {entryTitle(entry)}{' '}
            </span>
            <span className="excerpt">{entrySummary(entry)}</span>
          </button>
          <span className={'kind ' + entry.kind}>
            <Icon name={entry.kind} size={16} />
          </span>
          <time dateTime={new Date(entry.at).toISOString()}>{clockTime(entry.at)}</time>
        </li>
      ))}
    </>
  )
}

function Batch({ entries }: { entries: Entry[] }) {
  const ref = useRef<HTMLUListElement>(null)
  const [visible, setVisible] = useState(false)
  const [focused, setFocused] = useState(false)
  useEffect(() => {
    const list = ref.current
    if (!list) return
    const observer = new IntersectionObserver(([entry]) => setVisible(entry.isIntersecting), {
      rootMargin: '1000px',
    })
    observer.observe(list)
    return () => observer.disconnect()
  }, [])
  return (
    <ul
      ref={ref}
      style={{ height: 68 * entries.length }}
      onFocus={() => setFocused(true)}
      onBlur={() => setFocused(false)}
    >
      {visible || focused ? <Entries entries={entries} /> : null}
    </ul>
  )
}
function Day({ entries, virtual }: { entries: Entry[]; virtual: boolean }) {
  if (!virtual)
    return (
      <ul>
        <Entries entries={entries} />
      </ul>
    )
  return (
    <div className="batches">
      {Array.from({ length: Math.ceil(entries.length / 24) }, (_, i) => (
        <Batch key={i} entries={entries.slice(i * 24, i * 24 + 24)} />
      ))}
    </div>
  )
}
type Filter = { kind: string; query: string }
export function Journal({ filter, setFilter }: { filter: Filter; setFilter: (value: Filter) => void }) {
  const {
    api,
    merge,
    data: { connection, journal, saveJournal, journalUnreadable },
    go,
    open,
  } = useSession()
  const now = useClock(60000)
  const { pending, run, error } = useRequest()
  const group = useId()
  const reduce = useReducedMotion()
  const search = useRef<HTMLInputElement>(null)
  const ordered = useMemo(() => [...journal].sort((a, b) => b.at - a.at), [journal])
  const matches = useMemo(() => filterEntries(ordered, filter), [ordered, filter])
  const groups = useMemo(() => groupByDay(matches, now), [matches, now])
  return (
    <div className="stack narrow">
      <div className="stack filter-panel">
        <div className="search">
          <Icon name="search" />
          <input
            ref={search}
            type="search"
            aria-label={t('searchJournal')}
            placeholder={t('chatOrMessageText')}
            value={filter.query}
            onChange={(e) => setFilter({ ...filter, query: e.target.value })}
          />
          {filter.query && (
            <button
              aria-label={t('clearSearch')}
              className="icon-btn"
              type="button"
              onClick={() => {
                setFilter({ ...filter, query: '' })
                search.current?.focus()
              }}
            >
              <Icon name="close" size={20} />
            </button>
          )}
        </div>
        <div className="filters" role="group" aria-label={t('eventType')}>
          {filters.map(([key, title]) => {
            const label = t(title)
            return (
              <button
                type="button"
                key={key}
                aria-pressed={key === filter.kind}
                aria-label={label}
                title={label}
                onClick={() => {
                  if (filter.kind === key) return
                  haptic()
                  setFilter({ ...filter, kind: key })
                }}
              >
                {key === filter.kind && (
                  <m.span
                    aria-hidden
                    layoutId={group}
                    className="selection"
                    transition={reduce ? { duration: 0 } : controlSpring}
                  />
                )}
                <Icon name={key} size={20} />
                <span>{label}</span>
              </button>
            )
          })}
        </div>
      </div>

      {matches.length ? (
        groups.map((group) => (
          <section className="day-group" key={group.key}>
            <h2>{group.title}</h2>
            <Day entries={group.entries} virtual={matches.length > 100} />
          </section>
        ))
      ) : (
        <div className="panel">
          {journal.length ? (
            <Empty title={t('noResults')}>
              <Button onClick={() => setFilter({ query: '', kind: 'all' })}>{t('clearFilters')}</Button>
            </Empty>
          ) : (
            <Empty title={t('journalIsEmpty')}>
              {connection.connected ? (
                <Button onClick={() => open('help')}>{t('help')}</Button>
              ) : (
                <Button variant="primary" onClick={() => open('guide')}>
                  {t('howToConnect')}
                </Button>
              )}
            </Empty>
          )}
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <Button disabled={pending} onClick={() => run(() => api.loadOverview(), merge)}>
        {t('refresh')}
      </Button>
      {journalUnreadable && (
        <p role="alert" className="error">
          {t('journalUnreadable')}
        </p>
      )}
      <p className="hint">{t(saveJournal ? 'journalStored' : 'journalVolatile')}</p>
      <Button variant="link" onClick={() => go('settings')}>
        {t('journalPrivacy')}
      </Button>
    </div>
  )
}
