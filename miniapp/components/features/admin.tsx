import { t } from '@/lib/i18n'
import { botUrl } from '@/lib/config'
import { openLink } from '@/lib/telegram'
import { moduleTitle } from '@/lib/modules'
import { useIsPresent } from 'motion/react'
import { Field } from '@/components/ui/field'
import { useEffect, useState } from 'react'
import { useClock } from '@/hooks/use-clock'
import { useRequest, useSession, useDraft } from '@/hooks/session'
import { Status, Button, Row, Stats, Choices } from '@/components/ui/controls'
import { ErrorLine, SheetFrame } from '@/components/ui/sheet'
import type { Admin } from '@/types/model'
import type { Api } from '@/lib/api'

type Props = { admin: Admin }
export function AdminPage({ admin }: Props) {
  const { open, data } = useSession()
  const { error } = useRequest()
  return (
    <div className="stack narrow admin-page">
      <div className="panel glass subtle">
        <Stats
          items={[
            [t('users'), admin.stats.users],
            [t('connections'), admin.stats.connections],
          ]}
        />
      </div>
      <div className="panel list">
        <Row icon="user" title={t('findAUser')} onClick={() => open('user')} />
        <Row icon="bans" title={t('bans')} onClick={() => open('bans')} />
        <Row
          icon="broadcast"
          title={t('broadcast')}
          note={t('openChat')}
          onClick={() => openLink(botUrl(data.connection.botUsername) + '?start=broadcast')}
        />
      </div>
      <section className="stack settings">
        <h2>{t('botSettings')}</h2>
        <div className="panel list">
          <Row
            icon="power"
            title={admin.powered ? t('stopBot') : t('startBot')}
            note={admin.powered ? t('shutdownGracePeriod') : null}
            onClick={() => open('power')}
          />
          <ErrorLine error={error} />
        </div>
      </section>
    </div>
  )
}

function UserSearch() {
  const { api } = useSession()
  const [query, setQuery] = useState('')
  const [user, setUser] = useState<Awaited<ReturnType<Api['findUser']>>['user']>()
  const { run, error, setError, pending } = useRequest()
  const find = () =>
    run(
      () => api.findUser(query),
      (result) => setUser(result.user),
    )
  return (
    <SheetFrame title={t('findAUser')}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault()
          void find()
        }}
      >
        <Field
          label={t('usernameOrTelegramId')}
          disabled={pending}
          value={query}
          onChange={(v) => {
            setQuery(v)
            setError('')
            setUser(undefined)
          }}
        />
        <ErrorLine error={error} />
        <Button type="submit" variant="primary" disabled={pending}>
          {t('search')}
        </Button>
      </form>
      {user && (
        <div role="status" className="bubble">
          <h3>
            {user.name} {user.username}
          </h3>
          <p>{t('userId', { id: user.id })}</p>
          <p>
            <Status active={user.connected} />
            {user.premium !== null && (user.premium ? t('premium') : t('withoutPremium'))}
          </p>
          <p>{user.banned ? t('banned') : t('noBans')}</p>
          <p>{user.modules.map(moduleTitle).join(', ') || t('noActiveModules')}</p>
        </div>
      )}
    </SheetFrame>
  )
}
function Bans() {
  const { api } = useSession()
  const [target, setTarget] = useState('')
  const [reason, setReason] = useState('')
  const [term, setTerm] = useState('0')
  const { save, pending, error } = useRequest()
  useDraft(!!(target || reason))
  return (
    <SheetFrame title={t('bans')}>
      <Field label={t('userToBan')} value={target} onChange={setTarget} />
      <Field label={t('reason')} placeholder={t('optional')} value={reason} onChange={setReason} />
      <Choices
        label={t('banDuration')}
        value={term}
        onChange={setTerm}
        options={[
          { key: '0', label: t('forever') },
          { key: '1', label: t('1Day') },
          { key: '7', label: t('7Days') },
          { key: '30', label: t('30Days') },
        ]}
      />
      <ErrorLine error={error} />
      <Button
        variant="danger"
        disabled={pending}
        onClick={() =>
          save(
            () => api.banUser({ target, reason, termDays: Number(term) }),
            t('userBanned'),
            () => {
              setTarget('')
              setReason('')
              setTerm('0')
            },
          )
        }
      >
        {t('banUser')}
      </Button>
      <Button
        disabled={pending || !target.trim()}
        onClick={() =>
          save(
            () => api.unbanUser(target),
            t('banLifted'),
            () => setTarget(''),
          )
        }
      >
        {t('unban')}
      </Button>
    </SheetFrame>
  )
}
function Power({ admin }: Props) {
  const { api, merge, toast } = useSession()
  const { pending, save, error, setError } = useRequest()
  const [deadline, setDeadline] = useState<number | null>(null)
  const [shuttingDown, setShuttingDown] = useState(false)
  const present = useIsPresent()
  const now = useClock(250)
  useEffect(() => {
    if (!deadline || !present) return
    const id = setTimeout(
      () => {
        setDeadline(null)
        setShuttingDown(true)
        void api
          .setBotPowered(false)
          .then((patch) => {
            merge(patch)
            toast(t('done'))
          })
          .catch(() => setError(t('shutdownFailed')))
          .finally(() => setShuttingDown(false))
      },
      Math.max(0, deadline - Date.now()),
    )
    return () => clearTimeout(id)
  }, [deadline, present, api, merge, toast, setError])
  return (
    <SheetFrame title={admin.powered ? t('stopTheBot') : t('botControls')}>
      <ErrorLine error={error} />
      {shuttingDown ? (
        <p role="status">{t('stoppingTheBot')}</p>
      ) : !admin.powered ? (
        <Button
          variant="primary"
          disabled={pending}
          onClick={() => save(() => api.setBotPowered(true), t('done'))}
        >
          {t('startBot')}
        </Button>
      ) : deadline ? (
        <>
          <h3 className="warning" role="status">
            {t('stoppingIn')} {Math.max(0, Math.ceil((deadline - now) / 1000))} {t('s')}
          </h3>
          <p>{t('cancelShutdownHint')}</p>
          <Button
            variant="primary"
            onClick={() => {
              setDeadline(null)
              toast(t('shutdownCancelled'))
            }}
          >
            {t('cancelShutdown')}
          </Button>
        </>
      ) : (
        <>
          <p>{t('shutdownWarning')}</p>
          <Button variant="danger" onClick={() => setDeadline(Date.now() + 15000)}>
            {t('scheduleShutdown')}
          </Button>
        </>
      )}
    </SheetFrame>
  )
}
export function AdminSheet({ name, admin }: Props & { name: 'power' | 'bans' | 'user' }) {
  switch (name) {
    case 'power':
      return <Power admin={admin} />
    case 'bans':
      return <Bans />
    case 'user':
      return <UserSearch />
  }
}
