import {
  Children,
  createContext,
  useContext,
  useId,
  isValidElement,
  type ComponentProps,
  type ReactNode,
  type KeyboardEvent,
} from 'react'
import * as m from 'motion/react-m'
import { AnimatePresence, useReducedMotion } from 'motion/react'
import { timing } from '@/components/ui/motion'
import { botUrl } from '@/lib/config'
import { haptic, openLink } from '@/lib/telegram'
import { t, preference, remember } from '@/lib/i18n'
import { Field } from '@/components/ui/field'
import { useState } from 'react'
import { useClock } from '@/hooks/use-clock'
import { useSession, useRequest, useDraft } from '@/hooks/session'
import { Tile, Action, Button, Icon, Row, Choices, Switch, Empty } from '@/components/ui/controls'
import { SheetFrame, ErrorLine } from '@/components/ui/sheet'
import { MODULES, moduleTitle, isModuleActive, enableBlocker } from '@/lib/modules'
import { clockTime, countdown, describeInterval } from '@/lib/format'
import { findZone, searchZones, moscowOffsetLabel } from '@/lib/zones'
import { buildName, displayName, renderTimerText, TIMER_FORMATS, TIMER_POSITIONS } from '@/lib/timer-name'
import { CARD_TARGET_LIMIT, validateLinkButton, messageLimit } from '@/lib/validation'
import { ApiError } from '@/lib/api-error'
import type { Timer, Modules as Settings, LinkButton, Target } from '@/types/model'
import { LinkEditor, Preview } from './message'

function Toggle({ name }: { name: Exclude<ModuleKey, 'cards'> }) {
  const { data, api, merge, toast, open, go } = useSession()
  return (
    <Switch
      label={moduleTitle(name)}
      checked={isModuleActive(name, data.modules)}
      onChange={async (value) => {
        try {
          const blocker = value && enableBlocker(name, data)
          if (blocker) throw new ApiError(blocker.code, blocker.message)
          merge(await api.setModuleEnabled(name, value))
        } catch (reason) {
          if (reason instanceof ApiError) {
            switch (reason.code) {
              case 'needs_setup':
                if (name === 'timer' || name === 'responder') return open(name)
                break
              case 'needs_account':
                return open('account')
              case 'needs_right':
              case 'needs_connection':
                go('bot')
            }
            toast(reason.message, true)
          } else toast(t('settingsFailed'), true)
        }
      }}
    />
  )
}
function TimerName({ timer }: { timer: Timer }) {
  const {
    data: { viewer },
  } = useSession()
  const now = useClock(60000)
  if (!timer.zoneId) return t('chooseATimeZone')
  return displayName(
    buildName(
      viewer.firstName,
      viewer.lastName,
      renderTimerText(timer.format, clockTime(now, timer.zoneId)),
      timer.position,
    ),
  )
}
function Live({ until }: { until: number }) {
  const now = useClock(1000)
  return t('nextAttempt') + ' ' + (until > now ? t('in') + ' ' : '') + countdown(until, now)
}
type ModuleKey = keyof Settings
const Inline = createContext(false)

function Fields({ children }: { children: ReactNode }) {
  if (!useContext(Inline)) return <>{children}</>
  return (
    <div role="group" className="branches">
      {Children.toArray(children).map((child, index) => {
        if (isValidElement(child) && child.type === ErrorLine) return <div key={index}>{child}</div>
        return (
          <div key={index} role="treeitem" aria-selected={false} className="branch" tabIndex={-1}>
            {child}
          </div>
        )
      })}
    </div>
  )
}

function Commit(props: ComponentProps<typeof Action>) {
  if (!useContext(Inline)) return <Action {...props} />
  return (
    <Button variant="primary" disabled={props.disabled} onClick={props.onClick}>
      {props.label}
    </Button>
  )
}

function Editor({ name }: { name: ModuleKey }) {
  const {
    data: { account },
    open,
  } = useSession()
  switch (name) {
    case 'timer':
      return <TimerEditor />
    case 'responder':
      return <ResponderEditor />
    case 'stickers':
      return <Stickers />
    case 'cards':
      return <Cards />
    case 'onliner':
      return (
        <Fields>
          <Row
            title={account.authorized ? (account.label ?? t('moduleAccount')) : t('signIn')}
            note={account.phoneMasked}
            onClick={() => open('account')}
          />
        </Fields>
      )
  }
}

function ModuleRow({
  name,
  title,
  expanded,
  select,
}: {
  name: ModuleKey
  title: string
  expanded: boolean
  select: () => void
}) {
  const reduce = useReducedMotion()
  const id = useId()
  return (
    <div className="module" role="none">
      <div
        className="module-head"
        role="treeitem"
        aria-selected={expanded}
        aria-expanded={expanded}
        aria-owns={expanded ? id : undefined}
        aria-label={title}
      >
        <button
          type="button"
          aria-controls={expanded ? id : undefined}
          aria-expanded={expanded}
          onClick={select}
        >
          <Tile name={name} />
          <span>{title}</span>
          <Icon className="chevron" name="right" size={18} />
        </button>
        {name !== 'cards' && <Toggle name={name} />}
      </div>
      <AnimatePresence initial={false}>
        {expanded && (
          <m.div
            className="module-body"
            initial={reduce ? false : { height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={reduce ? { duration: 0 } : { duration: timing.control, ease: [0.25, 0.1, 0.25, 1] }}
          >
            <fieldset id={id} role="group">
              <Inline.Provider value>
                <Editor name={name} />
              </Inline.Provider>
            </fieldset>
          </m.div>
        )}
      </AnimatePresence>
    </div>
  )
}
function treeKeys(event: KeyboardEvent<HTMLDivElement>) {
  const target = event.target
  if (!(target instanceof HTMLElement) || target.matches('input,textarea,select')) return
  const main = target.matches('.module-head button[aria-expanded]')
  const nodes = Array.from(
    event.currentTarget.querySelectorAll<HTMLElement>(
      'button:enabled,input:enabled,textarea:enabled,select:enabled',
    ),
  )
  const index = nodes.indexOf(target)
  if (index < 0) return
  const key = event.key
  if (
    (key === 'ArrowRight' && main && target.getAttribute('aria-expanded') === 'false') ||
    (key === 'ArrowLeft' && main && target.getAttribute('aria-expanded') === 'true')
  ) {
    event.preventDefault()
    target.click()
    return
  }
  if (main && ['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(key)) {
    const rows = nodes.filter((node) => node.matches('.module-head button[aria-expanded]'))
    const i = rows.indexOf(target)
    event.preventDefault()
    const next = key === 'Home' ? 0 : key === 'End' ? rows.length - 1 : key === 'ArrowDown' ? i + 1 : i - 1
    rows[next]?.focus()
    return
  }
  const destination =
    key === 'Home'
      ? nodes[0]
      : key === 'End'
        ? nodes.at(-1)
        : key === 'ArrowDown'
          ? nodes[index + 1]
          : key === 'ArrowUp'
            ? nodes[index - 1]
            : key === 'ArrowLeft'
              ? target.closest('.module')?.querySelector<HTMLElement>('[aria-expanded]')
              : key === 'ArrowRight' && main
                ? target
                    .closest('.module')
                    ?.querySelector<HTMLElement>('fieldset button:enabled,fieldset textarea:enabled')
                : null
  if (destination) {
    event.preventDefault()
    destination.focus()
  }
}
export function Modules() {
  const {
    data: { viewer },
  } = useSession()
  const key = 'expanded.' + viewer.isAdmin
  const [expanded, setExpanded] = useState(() => preference(key))
  return (
    <div className="stack narrow modules-page">
      <div className="panel module-tree" role="tree" aria-label={t('modules')} onKeyDown={treeKeys}>
        {MODULES.map((item) => (
          <ModuleRow
            key={item.key}
            name={item.key}
            title={t(item.title)}
            expanded={expanded === item.key}
            select={() => {
              haptic()
              const value = expanded === item.key ? '' : item.key
              setExpanded(value)
              remember(key, value)
            }}
          />
        ))}
      </div>
    </div>
  )
}
function TimerEditor() {
  const { api, data, close } = useSession()
  const { save, pending, error } = useRequest()
  const [changes, set] = useState<Partial<Timer>>({})
  const draft = { ...data.modules.timer, ...changes }
  const [search, setSearch] = useState<string | null>(null)
  const now = useClock(60000)
  const dirty =
    draft.zoneId !== data.modules.timer.zoneId ||
    draft.format !== data.modules.timer.format ||
    draft.position !== data.modules.timer.position
  useDraft(dirty)
  if (search !== null) {
    const zones = searchZones(search)
    return (
      <Fields>
        <Field
          label={t('searchCities')}
          type="search"
          value={search}
          onChange={setSearch}
          placeholder={t('cityOrTimeZone')}
        />
        <Button onClick={() => setSearch(null)}>{t('backToSettings')}</Button>
        <div className="nested">
          <Fields>
            {zones.length ? (
              zones.map((zone) => (
                <Row
                  title={zone.city}
                  key={zone.id}
                  note={clockTime(now, zone.id) + ' · ' + moscowOffsetLabel(zone.id, now)}
                  onClick={() => {
                    set({ ...changes, zoneId: zone.id })
                    setSearch(null)
                  }}
                />
              ))
            ) : (
              <Empty title={t('cityNotFound')}>
                <Button onClick={() => setSearch('')}>{t('clearSearch')}</Button>
              </Empty>
            )}
          </Fields>
        </div>
      </Fields>
    )
  }
  return (
    <Fields>
      <div className="bubble">
        <TimerName timer={draft} />
      </div>
      <Row
        title={t('timeZone')}
        note={draft.zoneId ? (findZone(draft.zoneId)?.city ?? draft.zoneId) : t('chooseCity')}
        onClick={() => setSearch('')}
      />
      <Choices
        label={t('timeFormat')}
        value={draft.format}
        options={TIMER_FORMATS}
        onChange={(format) => set({ ...changes, format })}
      />
      <Choices
        label={t('timePosition')}
        value={draft.position}
        options={TIMER_POSITIONS}
        onChange={(position) => set({ ...changes, position })}
      />
      <ErrorLine error={error} />
      <Commit
        label={t('save')}
        disabled={!draft.zoneId || pending}
        onClick={() =>
          save(
            () => api.saveTimer(draft),
            t('nameClockSaved'),
            () => {
              set({})
              close()
            },
          )
        }
      />
    </Fields>
  )
}
function ResponderEditor() {
  const { data, api, close } = useSession()
  const { save, error, pending, setError } = useRequest()
  const original = data.modules.responder
  const [textDraft, setText] = useState<string>()
  const text = textDraft ?? original.text
  const media = original.media
  const [buttonDraft, setButtons] = useState<LinkButton[]>()
  const buttons = buttonDraft ?? original.buttons
  const [button, setButton] = useState<LinkButton | null>(null)
  const length = Array.from(text.trim()).length
  const limit = messageLimit(media)
  const tooLong = length > limit
  useDraft(!!button || text !== original.text || JSON.stringify(buttons) !== JSON.stringify(original.buttons))
  if (button)
    return (
      <Fields>
        <LinkEditor value={button} change={setButton} />
        <ErrorLine error={error} />
        <Button
          variant="primary"
          onClick={() => {
            const checked = validateLinkButton(button)
            if (!checked.ok) return setError(checked.error)
            setButtons([...buttons, checked.value])
            setButton(null)
            setError('')
          }}
        >
          {t('addButton')}
        </Button>
        <Button
          onClick={() => {
            setButton(null)
            setError('')
          }}
        >
          {t('cancel')}
        </Button>
      </Fields>
    )
  return (
    <Fields>
      <label className="field">
        {t('messageField')}
        <textarea
          aria-label={t('messageField')}
          aria-invalid={tooLong}
          aria-describedby={tooLong ? 'reply-length' : undefined}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        {tooLong && (
          <span id="reply-length" className="error">
            {t('shortenBy')} {length - limit} {t('characters')}
          </span>
        )}
      </label>
      <Row
        icon="media"
        title={t('attachment')}
        note={t('mediaInBot')}
        onClick={() => openLink(botUrl(data.connection.botUsername) + '?start=responder')}
      />
      {buttons.length > 0 && (
        <div className="nested">
          <Fields>
            {buttons.map((b, i) => (
              <Row
                key={i}
                title={b.text}
                note={b.url}
                end={
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label={t('deleteButton') + ' ' + b.text}
                    onClick={() => setButtons(buttons.filter((_, j) => j !== i))}
                  >
                    <Icon name="deleted" />
                  </button>
                }
              />
            ))}
          </Fields>
        </div>
      )}
      <Button
        onClick={() => {
          setError('')
          setButton({ text: '', url: '', style: 'plain' })
        }}
      >
        <Icon name="add" />
        {t('addButton')}
      </Button>
      {(text || media) && <Preview text={text} media={media} buttons={buttons} />}
      <ErrorLine error={error} />
      <Commit
        label={t('save')}
        disabled={pending || tooLong}
        onClick={() =>
          save(
            () => api.saveResponder({ text, media, buttons }),
            t('autoReplySaved'),
            () => {
              setText(undefined)
              setButtons(undefined)
              close()
            },
          )
        }
      />
    </Fields>
  )
}
function Account() {
  const {
    data: { account, connection },
  } = useSession()
  return (
    <SheetFrame title={t('moduleAccount')}>
      <p>
        {account.authorized
          ? [account.label, account.phoneMasked].filter(Boolean).join(' · ') || t('signedIn')
          : t('signInFirst')}
      </p>
      <p>{t('accountInBot')}</p>
      <Button variant="primary" onClick={() => openLink(botUrl(connection.botUsername) + '?start=account')}>
        {t('openChat')}
      </Button>
    </SheetFrame>
  )
}
function TargetToggle({ target }: { target: Target }) {
  const { api, merge, toast, open } = useSession()
  return (
    <Switch
      label={target.chatRef}
      checked={target.enabled}
      onChange={async (value) => {
        try {
          merge(await api.setCardTargetEnabled(target.id, value))
          toast(t('settingsSaved'))
        } catch (e) {
          if (e instanceof ApiError && e.code === '409') open('account')
          toast(e instanceof ApiError ? e.message : t('updateFailed'), true)
        }
      }}
    />
  )
}
function Cards() {
  const {
    data: { modules, account },
    api,
    open,
  } = useSession()
  const { save, error, pending, setError } = useRequest()
  const [view, setView] = useState<number | 'add' | 'list'>('list')
  const [chatRef, setChat] = useState('')
  const [command, setCommand] = useState('')
  const [interval, setIntervalText] = useState('')
  const { targets } = modules.cards
  const target = targets.find((t) => t.id === view)
  useDraft(view === 'add' && !!(chatRef || command || interval))
  function back() {
    setView('list')
    setError('')
  }
  if (view === 'add')
    return (
      <Fields>
        <Field label={t('usernameOrTelegramId')} value={chatRef} onChange={setChat} />
        <Field label={t('command')} value={command} onChange={setCommand} />
        <Field label={t('interval')} value={interval} onChange={setIntervalText} />
        <ErrorLine error={error} />
        <Commit
          label={t('add')}
          disabled={pending}
          onClick={() =>
            save(
              () => api.addCardTarget({ chatRef, command, interval }, targets),
              t('botAdded'),
              () => {
                back()
                setChat('')
                setCommand('')
                setIntervalText('')
              },
            )
          }
        />
        <Button onClick={back}>{t('cancel')}</Button>
      </Fields>
    )
  if (target)
    return (
      <Fields>
        <Row
          title={target.title || target.chatRef}
          note={target.title ? target.chatRef : undefined}
          end={<TargetToggle target={target} />}
        />
        <div className="bubble">
          {target.command} · {describeInterval(target.intervalSeconds)}
          {target.nextAttemptAt != null && (
            <>
              <br />
              <Live until={target.nextAttemptAt} />
            </>
          )}
        </div>
        {target.lastResult && <p>{target.lastResult}</p>}
        <ErrorLine error={error} />
        <Button onClick={back}>{t('backToBots')}</Button>
        <Button
          variant="danger"
          disabled={pending}
          onClick={() => save(() => api.deleteCardTarget(target.id), t('botRemoved'), back)}
        >
          {t('removeBot')}
        </Button>
      </Fields>
    )
  return (
    <Fields>
      {targets.length ? (
        targets.map((t) => (
          <Row
            key={t.id}
            title={t.title || t.chatRef}
            note={t.nextAttemptAt != null && <Live until={t.nextAttemptAt} />}
            onClick={() => setView(t.id)}
            end={<TargetToggle target={t} />}
          />
        ))
      ) : (
        <Empty title={t('noBotsYet')} />
      )}
      {account.authorized ? (
        <Button
          variant="primary"
          disabled={targets.length >= CARD_TARGET_LIMIT}
          onClick={() => setView('add')}
        >
          {t('addBot')}
        </Button>
      ) : (
        <Button variant="primary" onClick={() => open('account')}>
          {t('signIn')}
        </Button>
      )}
    </Fields>
  )
}
function Stickers() {
  const {
    api,
    data: {
      modules: { stickers },
    },
  } = useSession()
  const { save, error } = useRequest()
  return (
    <Fields>
      <Row
        title={t('keepMyStickers')}
        end={
          <Switch
            label={t('keepMyStickers')}
            checked={stickers.skipOwn}
            onChange={(value) => save(() => api.setStickersSkipOwn(value), t('settingsSaved'))}
          />
        }
      />
      <ErrorLine error={error} />
    </Fields>
  )
}
export function ModuleSheet({ name }: { name: 'timer' | 'responder' | 'account' | 'cards' }) {
  if (name === 'account') return <Account />
  return (
    <SheetFrame title={moduleTitle(name)}>
      <Editor name={name} />
    </SheetFrame>
  )
}
