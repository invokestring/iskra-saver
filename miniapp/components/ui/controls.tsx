import { useSession } from '@/hooks/session'
import { displayName } from '@/lib/timer-name'
import type { Viewer } from '@/types/model'
import * as m from 'motion/react-m'
import { Artwork } from '@/components/ui/artwork'
import findArt from '@/components/art/find.webp'
import { t } from '@/lib/i18n'
import Image from 'next/image'
import { useEffect, useEffectEvent, useId, useState, type ComponentProps, type ReactNode } from 'react'
import { useReducedMotion } from 'motion/react'
import { controlSpring } from './motion'
import { clsx } from 'clsx'
import { icons } from './icons'
import { hueOf, initials, formatCount } from '@/lib/format'
import { bindMain, nativeButton, haptic } from '@/lib/telegram'

export type SymbolName = keyof typeof icons
export function Icon({
  name,
  size = 22,
  className,
}: {
  name: SymbolName
  size?: number
  className?: string
}) {
  const Glyph = icons[name]
  return (
    <Glyph
      aria-hidden="true"
      size={size}
      strokeWidth={size < 20 ? 2 : 1.8}
      className={clsx('shrink-0', className)}
    />
  )
}
export function Avatar({
  name,
  src,
  size = 44,
  profile = false,
  onFailure,
}: {
  onFailure?: () => void
  profile?: boolean
  name: string
  src?: string | null
  size?: number
}) {
  const [failed, setFailed] = useState<string>()
  return (
    <span
      className={clsx('avatar', profile && 'portrait')}
      style={{
        width: size,
        height: size,
        ...(profile || (src && src !== failed)
          ? {}
          : { backgroundColor: `hsl(${hueOf(name)} 20% 36%)`, color: 'white' }),
      }}
    >
      {src && src !== failed ? (
        <Image
          unoptimized
          src={src}
          alt=""
          width={size}
          height={size}
          loading="lazy"
          className="size-full object-cover"
          onError={() => {
            setFailed(src)
            onFailure?.()
          }}
        />
      ) : (
        initials(name)
      )}
    </span>
  )
}
export function Button({
  variant,
  className,
  ...props
}: ComponentProps<'button'> & { variant?: 'primary' | 'secondary' | 'danger' | 'link' }) {
  return <button type="button" className={clsx('btn', variant ?? 'secondary', className)} {...props} />
}
export function Action({
  label,
  onClick,
  disabled = false,
}: {
  label: string
  onClick: () => void
  disabled?: boolean
}) {
  const submit = useEffectEvent(onClick)
  useEffect(() => bindMain(label, () => submit(), disabled), [label, disabled])
  if (nativeButton()) return null
  return (
    <div className="sheet-action">
      <Button variant="primary" disabled={disabled} onClick={onClick}>
        {label}
      </Button>
    </div>
  )
}
export function Switch({
  label,
  checked,
  onChange,
}: {
  label: string
  checked: boolean
  onChange: (value: boolean) => Promise<unknown>
}) {
  const reduced = useReducedMotion()
  const [pending, setPending] = useState<boolean | null>(null)
  return (
    <button
      type="button"
      role="switch"
      className="switch"
      aria-label={label}
      aria-checked={pending ?? checked}
      aria-busy={pending !== null}
      disabled={pending !== null}
      onClick={async () => {
        const value = !checked
        setPending(value)
        haptic()
        try {
          await onChange(value)
        } finally {
          setPending(null)
        }
      }}
    >
      <m.span
        initial={false}
        animate={{ x: (pending ?? checked) ? 23 : 3 }}
        transition={reduced ? { duration: 0 } : controlSpring}
        className="thumb"
      />
    </button>
  )
}
export function Choices({
  label,
  options,
  value,
  onChange,
}: {
  label: string
  options: { key: string; label: string }[]
  value: string
  onChange: (value: string) => void
}) {
  const group = useId()
  const reduce = useReducedMotion()
  return (
    <div className="choices" role="group" aria-label={label}>
      {options.map((item) => (
        <button
          key={item.key}
          aria-pressed={item.key === value}
          onClick={() => {
            if (item.key === value) return
            haptic()
            onChange(item.key)
          }}
          type="button"
        >
          {item.key === value && (
            <m.span
              aria-hidden="true"
              layoutId={group}
              transition={reduce ? { duration: 0 } : controlSpring}
              className="selection"
            />
          )}
          <span>{item.label}</span>
        </button>
      ))}
    </div>
  )
}
export function Tile({ name }: { name: SymbolName }) {
  return (
    <span className={'tile tone-' + name}>
      <Icon name={name} size={24} />
    </span>
  )
}
export function Row({
  icon,
  title,
  note,
  onClick,
  end,
  external,
}: {
  icon?: SymbolName
  title: ReactNode
  note?: ReactNode
  onClick?: () => void
  end?: ReactNode
  external?: boolean
}) {
  const content = (
    <>
      {icon && <Tile name={icon} />}
      <span className="min-w-0 flex-1">
        <span className="block font-medium">{title}</span>
        {note && <span className="muted block">{note}</span>}
      </span>
      {onClick && <Icon name={external ? 'external' : 'right'} className="muted" size={18} />}
    </>
  )
  return (
    <div className="row">
      {onClick ? (
        <button type="button" className="row-body" onClick={onClick}>
          {content}
        </button>
      ) : (
        <div className="row-body">{content}</div>
      )}
      {end}
    </div>
  )
}
export function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <Artwork src={findArt} size={112} />
      <h3>{title}</h3>
      {children}
    </div>
  )
}
export function Stats({ items }: { items: [string, string | number][] }) {
  return (
    <dl className="stats">
      {items.map(([title, value]) => (
        <div key={title}>
          <dt>{title}</dt>
          <dd>{typeof value === 'number' ? formatCount(value) : value}</dd>
        </div>
      ))}
    </dl>
  )
}
export function Status({
  active,
  icon = 'bot',
  label,
}: {
  active: boolean
  icon?: SymbolName
  label?: string
}) {
  return (
    <span
      role="img"
      aria-label={label ?? (active ? t('botConnected') : t('botDisconnected'))}
      className="signal"
      data-active={active}
    >
      <Icon name={icon} size={24} />
    </span>
  )
}

export function ProfileAvatar({ viewer, compact = false }: { viewer: Viewer; compact?: boolean }) {
  const { api } = useSession()
  const [unavailable, setUnavailable] = useState(false)
  const [photo, setPhoto] = useState<string | null>(null)
  const primary = unavailable ? null : viewer.photoUrl
  useEffect(() => {
    if (primary) return
    let active = true
    void api.profilePhoto().then((url) => {
      if (active) setPhoto(url)
    })
    return () => {
      active = false
    }
  }, [api, primary])
  return (
    <span className="shrink-0">
      <Avatar
        profile
        name={displayName(viewer)}
        src={primary || photo}
        size={compact ? 36 : 64}
        onFailure={() => setUnavailable(true)}
      />
    </span>
  )
}
