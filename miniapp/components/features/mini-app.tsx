'use client'
import { t, locale, setLanguage, remember, preference, subscribe } from '@/lib/i18n'

import { Header } from '@/components/ui/header'
import { useEffect, useState, useSyncExternalStore, useCallback, useMemo } from 'react'
import { AnimatePresence, MotionConfig, LazyMotion, domMax } from 'motion/react'
import { createApi, requestMessage, type Api } from '@/lib/api'
import { ApiError } from '@/lib/api-error'
import { connect, telegramLanguage, bindActivity, bindBack, haptic } from '@/lib/telegram'
import { Context, type Sheet, type Tab } from '@/hooks/session'
import type { Period } from '@/lib/statistics'
import type { Overview } from '@/types/model'
import { Status, ProfileAvatar, Button, Icon } from '@/components/ui/controls'
import { Island } from './island'
import { Activity, ActivitySkeleton } from './activity'
import { Preferences, Profile, Bot } from './preferences'
import { Home } from './home'
import { Journal } from './journal'
import dynamic from 'next/dynamic'
const Tour = dynamic(() => import('./tour').then((mod) => mod.Tour))
const Modules = dynamic(() => import('./modules').then((mod) => mod.Modules), { loading: () => <Skeleton /> })
const AdminPage = dynamic(() => import('./admin').then((mod) => mod.AdminPage), {
  loading: () => <Skeleton />,
})
const Sheets = dynamic(() => import('./sheets').then((mod) => mod.Sheets))

function Skeleton({ start = false }: { start?: boolean }) {
  return (
    <div className={start ? 'wrap home loading' : 'stack loading'} role="status" aria-label={t('loading')}>
      {start ? (
        <>
          <div className="brand" aria-hidden />
          <ActivitySkeleton />
          <div className="home-grid">
            <div className="panel recent" />
            <div className="panel quick" />
          </div>
        </>
      ) : (
        <>
          <div className="section-head" />
          <div className="panel list" />
        </>
      )}
    </div>
  )
}
function InitialSkeleton() {
  const journal = useSyncExternalStore(
    subscribe,
    () => preference('tab.user') === 'journal',
    () => false,
  )
  if (!journal) return <Skeleton start />
  return (
    <div className="wrap stack journal-loading loading" role="status" aria-label={t('loading')}>
      <div className="section-head" />
      {Array.from({ length: 7 }, (_, index) => (
        <div key={index} className="placeholder" />
      ))}
    </div>
  )
}
export function MiniApp() {
  const [ready, setReady] = useState<{ data: Overview; api: Api } | null>(null)
  const [failed, setFailed] = useState('')
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    const controller = new AbortController()
    const { signal } = controller
    const platform = connect(signal)
    const saved = preference('language')
    const language = saved ? setLanguage(saved) : platform.then(() => setLanguage(telegramLanguage()))
    async function overview() {
      const api = createApi((message) => {
        if (signal.aborted) return
        setReady(null)
        setFailed(message)
        controller.abort()
      }, signal)
      return { api, data: await api.loadOverview(signal) }
    }
    Promise.allSettled([overview(), Promise.all([platform, language])]).then(([result, setup]) => {
      if (signal.aborted) return
      if (setup.status === 'rejected') setFailed(t('loadFailed'))
      else if (result.status === 'rejected') {
        const error = result.reason
        setFailed(error instanceof ApiError ? requestMessage(error.code) : t('loadFailed'))
      } else setReady(result.value)
    })
    return () => controller.abort()
  }, [attempt])
  if (failed)
    return (
      <main className="empty">
        <h1>{failed}</h1>
        <Button
          onClick={() => {
            setFailed('')
            setAttempt((n) => n + 1)
          }}
        >
          {t('tryAgain')}
        </Button>
      </main>
    )
  if (!ready)
    return (
      <main>
        <InitialSkeleton />
      </main>
    )
  return (
    <MotionConfig reducedMotion="user">
      <LazyMotion features={domMax} strict>
        <Workspace initial={ready.data} api={ready.api} />
      </LazyMotion>
    </MotionConfig>
  )
}

function Workspace({ initial, api }: { initial: Overview; api: Api }) {
  const language = useSyncExternalStore(subscribe, locale, locale)
  const [data, setData] = useState(initial)

  const tabKey = initial.viewer.isAdmin && initial.admin ? 'tab.admin' : 'tab.user'
  const [tab, setTab] = useState<Tab | 'statistics'>(() => {
    const saved = preference(tabKey)
    if (saved === 'admin' && initial.viewer.isAdmin && initial.admin) return saved
    return saved === 'settings' || saved === 'modules' || saved === 'journal' ? saved : 'home'
  })
  useEffect(() => remember(tabKey, tab === 'statistics' ? 'home' : tab), [tabKey, tab])
  const [detail, setDetail] = useState<'bot' | 'profile' | null>(null)
  const page = detail ?? tab
  const back = useCallback(() => {
    setDetail(null)
  }, [])
  const [selection, setSheet] = useState<Extract<Sheet, string> | number | null>(null)
  const sheet =
    typeof selection === 'number' ? (data.journal.find((entry) => entry.id === selection) ?? null) : selection
  const [notice, setNotice] = useState<{ message: string; warning: boolean } | null>(null)
  const [period, setPeriod] = useState<Period>('week')
  const [day, setDay] = useState<number | null>(null)
  const [filter, setFilter] = useState({ query: '', kind: 'all' })
  const { viewer, connection } = data
  const close = useCallback(() => setSheet(null), [])
  useEffect(
    () =>
      bindBack(
        sheet
          ? close
          : detail
            ? back
            : tab === 'home'
              ? undefined
              : () => {
                  setTab('home')
                },
      ),
    [sheet, tab, close, detail, back],
  )
  useEffect(() => {
    if (!notice) return
    const id = setTimeout(() => setNotice(null), 2400)
    return () => clearTimeout(id)
  }, [notice])
  const toast = useCallback((message: string, warning = false) => {
    haptic(warning ? 'warning' : 'success')
    setNotice({ message, warning })
  }, [])
  useEffect(() => {
    const controller = new AbortController()
    const { signal } = controller
    let active = true
    let pending = false
    async function refresh() {
      if (!active || document.hidden || pending) return
      pending = true
      try {
        const updated = await api.loadOverview(signal)
        if (!signal.aborted) setData((current) => (current === data ? updated : current))
      } catch (error) {
        if (!signal.aborted)
          setNotice({
            message: error instanceof ApiError ? error.message : t('loadFailed'),
            warning: true,
          })
      } finally {
        pending = false
      }
    }
    const unbind = bindActivity((next) => {
      const resumed = !active && next
      active = next
      if (resumed) void refresh()
    })
    document.addEventListener('visibilitychange', refresh, { signal })
    const timer = window.setInterval(refresh, 30000)
    return () => {
      controller.abort()
      unbind?.()
      window.clearInterval(timer)
    }
  }, [api, data])
  const go = useCallback(
    (next: Tab | 'statistics' | 'profile' | 'bot') => {
      setNotice(null)
      if (next === 'profile' || next === 'bot') {
        haptic()
        setSheet(null)
        setDetail(next)
        return
      }
      setDetail(null)
      if (next === 'admin' && (!viewer.isAdmin || !data.admin)) return
      if (next !== tab) haptic()
      else document.getElementById('top')?.scrollTo(0, 0)
      setTab(next)
      setSheet(null)
    },
    [viewer.isAdmin, data.admin, tab],
  )
  const open = useCallback((value: Sheet) => {
    haptic()
    setNotice(null)
    setSheet(typeof value === 'string' ? value : value.id)
  }, [])
  const session = useMemo(
    () => ({
      language,
      data,
      api,
      open,
      close,
      go,
      toast,
      notice,
      merge: (patch: Partial<Overview>) => setData((prev) => ({ ...prev, ...patch })),
    }),
    [language, data, api, open, close, go, toast, notice],
  )
  return (
    <Context.Provider value={session}>
      <ScreenLayout
        page={page}
        header={
          <Header
            brand={page === 'home'}
            title={
              {
                profile: t('profileTitle'),
                bot: t('bot'),
                settings: t('settings'),
                statistics: t('archiveStats'),
                home: t('iskraSaver'),
                journal: t('journal'),
                modules: t('modules'),
                admin: t('admin'),
              }[page]
            }
          >
            {detail || page === 'statistics' ? (
              <button
                type="button"
                className={detail ? 'icon-btn' : 'icon-btn stats-back'}
                aria-label={detail ? t('back') : t('close')}
                onClick={detail ? back : () => go('home')}
              >
                <Icon name={detail ? 'right' : 'close'} className={detail ? 'rotate-180' : undefined} />
              </button>
            ) : (
              <>
                <button
                  type="button"
                  className="connection"
                  data-connected={connection.connected}
                  onClick={() => go('bot')}
                >
                  <Status active={connection.connected} />
                </button>
                <button
                  type="button"
                  className="profile glass regular"
                  onClick={() => go('profile')}
                  aria-label={[t('profile'), viewer.firstName, viewer.username && '@' + viewer.username]
                    .filter(Boolean)
                    .join(' ')}
                >
                  <ProfileAvatar viewer={viewer} compact />
                  <span className="identity">
                    <strong>{viewer.firstName}</strong>
                    {viewer.username && <span>@{viewer.username}</span>}
                  </span>
                </button>
              </>
            )}
          </Header>
        }
      >
        {detail === 'profile' && <Profile />}
        {detail === 'bot' && <Bot />}
        {page === 'settings' && <Preferences />}
        {page === 'home' && (
          <Home
            showStats={() => go('statistics')}
            browse={() => {
              setFilter({ query: '', kind: 'all' })
              go('journal')
            }}
          />
        )}
        {page === 'statistics' && (
          <Activity
            dismiss={() => go('home')}
            period={period}
            setPeriod={setPeriod}
            day={day}
            select={setDay}
            browse={(kind) => {
              setFilter({ query: '', kind })
              go('journal')
            }}
          />
        )}
        {page === 'journal' && <Journal key={language} filter={filter} setFilter={setFilter} />}
        {page === 'modules' && <Modules />}
        {page === 'admin' && viewer.isAdmin && data.admin && <AdminPage admin={data.admin} />}
      </ScreenLayout>
      <Island tab={tab === 'statistics' ? 'home' : tab} />
      <AnimatePresence mode="wait">
        {sheet === 'tour' ? (
          <Tour key="tour" />
        ) : (
          sheet && <Sheets sheet={sheet} key={typeof sheet === 'string' ? sheet : sheet.id} />
        )}
      </AnimatePresence>
      {notice && !sheet && (
        <div key={notice.message} role="status" data-warning={notice.warning} className="toast glass strong">
          <Icon name={notice.warning ? 'error' : 'check'} />
          {notice.message}
        </div>
      )}
    </Context.Provider>
  )
}

function ScreenLayout({
  page,
  header,
  children,
}: {
  page: string
  header: React.ReactNode
  children: React.ReactNode
}) {
  return (
    <>
      {header}
      <main key={page} data-tab={page} className="page-stack" id="top" tabIndex={-1}>
        <section className="screen">
          <div className="wrap">{children}</div>
        </section>
      </main>
    </>
  )
}
