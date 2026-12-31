import { useState, useSyncExternalStore } from 'react'
import { locale, remember, setLanguage, t } from '@/lib/i18n'
import { chooseTheme, themeSnapshot, watchTheme } from '@/lib/theme'
import { Choices, Icon, ProfileAvatar, Row, Status, Button } from '@/components/ui/controls'
import { RIGHTS } from '@/lib/modules'
import { ErrorLine } from '@/components/ui/sheet'
import { useSession, useRequest } from '@/hooks/session'
import { haptic, openLink } from '@/lib/telegram'
import { botUrl } from '@/lib/config'

function Flag({ code }: { code: 'en' | 'ru' | 'pl' }) {
  return (
    <svg viewBox="0 0 36 36" width="24" height="24" aria-hidden className="flag">
      <path fill="white" d="M0 0H36V36H0Z" />
      {code === 'en' ? (
        <>
          <path fill="#012169" d="M0 0H36V36H0Z" />
          <path stroke="white" strokeWidth="7" d="M-18 0L54 36M-18 36L54 0" />
          <path
            stroke="#c8102e"
            strokeWidth="2.4"
            d="M-18 1.2L18 19.2M18 16.8L54 34.8M-18 34.8L18 16.8M18 19.2L54 1.2"
          />
          <path stroke="white" strokeWidth="12" d="M0 18H36M18 0V36" />
          <path stroke="#c8102e" strokeWidth="7.2" d="M0 18H36M18 0V36" />
        </>
      ) : code === 'ru' ? (
        <>
          <path fill="#0039a6" d="M0 12H36V24H0Z" />
          <path fill="#d52b1e" d="M0 24H36V36H0Z" />
        </>
      ) : (
        <path fill="#dc143c" d="M0 18H36V36H0Z" />
      )}
    </svg>
  )
}

function JournalPrivacy() {
  const {
    api,
    data: { connection, saveJournal, journalUnreadable },
  } = useSession()
  const { save, pending, error } = useRequest()
  const [confirm, setConfirm] = useState<'disable' | 'erase' | null>(null)
  const apply = (mode: 'enable' | 'disable' | 'erase') =>
    save(
      () => api.journalStorage(mode),
      t('saved'),
      () => setConfirm(null),
    )
  return (
    <section className="panel stack">
      <h2>{t('journalPrivacy')}</h2>
      <p className="hint">{t('retention')}</p>
      <p>{t(saveJournal ? 'journalStored' : 'journalVolatile')}</p>
      {journalUnreadable && (
        <p role="alert" className="error">
          {t('journalUnreadable')}
        </p>
      )}
      {connection.connected &&
        (confirm ? (
          <>
            <p>{t(confirm === 'erase' ? 'confirmErase' : 'confirmDisable')}</p>
            <Button variant="danger" disabled={pending} onClick={() => apply(confirm)}>
              {t(confirm === 'erase' ? 'eraseJournal' : 'disableStorage')}
            </Button>
            <Button disabled={pending} onClick={() => setConfirm(null)}>
              {t('cancel')}
            </Button>
          </>
        ) : (
          <>
            <Button
              disabled={pending}
              onClick={() => (saveJournal ? setConfirm('disable') : apply('enable'))}
            >
              {t(saveJournal ? 'disableStorage' : 'enableStorage')}
            </Button>
            <Button variant="link" disabled={pending} onClick={() => setConfirm('erase')}>
              {t('eraseJournal')}
            </Button>
          </>
        ))}
      <ErrorLine error={error} />
    </section>
  )
}

export function Preferences() {
  const { language, toast, open } = useSession()
  const mode = useSyncExternalStore(watchTheme, themeSnapshot)

  return (
    <div className="stack preferences">
      <section className="stack panel">
        <h2>{t('theme')}</h2>
        <Choices
          label={t('theme')}
          value={mode}
          options={(['system', 'light', 'dark'] as const).map((key) => ({ key, label: t(key) }))}
          onChange={chooseTheme}
        />
      </section>
      <section className="stack panel">
        <h2>{t('language')}</h2>
        <div className="languages" role="group" aria-label={t('language')}>
          {(
            [
              ['ru', 'russian'],
              ['en', 'english'],
              ['pl', 'polish'],
            ] as const
          ).map(([code, key]) => (
            <button
              type="button"
              key={code}
              lang={code}
              aria-pressed={language === code}
              onClick={() => {
                haptic()
                void setLanguage(code).then(
                  () => {
                    if (locale() === code) remember('language', code)
                  },
                  () => toast(t('languageUnavailable'), true),
                )
              }}
            >
              <Flag code={code} />
              {t(key)}
              <Icon name="check" />
            </button>
          ))}
        </div>
      </section>
      <div className="panel list">
        <Row icon="help" title={t('guides')} onClick={() => open('help')} />
      </div>
      <JournalPrivacy />
    </div>
  )
}
export function Profile() {
  const {
    data: { viewer, account },
    open,
  } = useSession()
  return (
    <div className="stack preferences">
      <section className="panel flex gap-3 items-center">
        <ProfileAvatar viewer={viewer} />
        <div className="min-w-0">
          <h2>
            {viewer.firstName} {viewer.lastName}
          </h2>
          <p className="muted">{t('userId', { id: viewer.id })}</p>
          {viewer.username && <p className="muted">@{viewer.username}</p>}
          {viewer.premium && <p className="muted">{t('telegramPremium')}</p>}
        </div>
      </section>
      <div className="panel list">
        <Row
          icon="account"
          title={t('moduleAccount')}
          note={account.authorized ? account.label || account.phoneMasked || t('signedIn') : t('signIn')}
          onClick={() => open('account')}
        />
      </div>
    </div>
  )
}
export function Bot() {
  const {
    data: { connection },
    open,
    api,
    merge,
  } = useSession()
  const { pending, error, run } = useRequest()
  const { connected } = connection
  return (
    <div className="stack preferences">
      <div className="panel stack">
        <div className="flex items-center gap-3">
          <Status active={connected} />
          <strong>@{connection.botUsername}</strong>
        </div>
        <Button disabled={pending} onClick={() => run(() => api.loadOverview(), merge)}>
          {t('refresh')}
        </Button>
        <ErrorLine error={error} />
      </div>
      <div className="panel list">
        <Row
          title={t('openChat')}
          icon="bot"
          external
          onClick={() => openLink(botUrl(connection.botUsername))}
        />
        <Row title={t('howToConnect')} icon="help" onClick={() => open('guide')} />
      </div>
      {connected && (
        <>
          <h2>{t('botPermissions')}</h2>
          <div className="panel list">
            {RIGHTS.map((right) => {
              const granted = connection.rights.includes(right.key)
              return (
                <Row
                  key={right.key}
                  title={t(right.title)}
                  end={
                    <Status
                      active={granted}
                      icon={granted ? 'check' : 'close'}
                      label={t(granted ? 'allowed' : 'denied')}
                    />
                  }
                />
              )
            })}
          </div>
        </>
      )}
    </div>
  )
}
