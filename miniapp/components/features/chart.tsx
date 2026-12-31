import { type CSSProperties, useRef, useState } from 'react'
import { formatCount, longDate, weekdayShort } from '@/lib/format'
import { locale, t } from '@/lib/i18n'
import { haptic } from '@/lib/telegram'
import type { statistics } from '@/lib/statistics'

export default function Chart({
  bars,
  day,
  pick,
}: {
  bars: ReturnType<typeof statistics>['bars']
  day: number | null
  pick?: (index: number | null) => void
}) {
  const [hover, setHover] = useState<{ day: number | null; index: number } | null>(null)
  const preview = hover?.day === day ? hover.index : null
  function setPreview(index: number | null) {
    setHover(index === null ? null : { day, index })
  }
  const start = useRef<number | null>(null)
  const dragged = useRef(false)
  const peak = Math.max(...bars.map((bar) => bar.count))
  const active = preview ?? day ?? bars.findIndex((bar) => bar.count === peak)
  const short = new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'numeric' })
  function show(index: number) {
    if (index !== preview) haptic()
    setPreview(index)
  }
  return (
    <>
      {!pick && active >= 0 && (
        <div className="comparison">
          {longDate(bars[active].start)} – {longDate(bars[active].end)}
        </div>
      )}
      <div
        className="chart"
        role="group"
        aria-label={t('activityLabel')}
        onPointerDown={(e) => {
          start.current = e.clientX
          dragged.current = false
        }}
        onPointerMove={(e) => {
          if (start.current === null || (Math.abs(start.current - e.clientX) < 5 && !dragged.current)) return
          dragged.current = true
          const el = e.currentTarget
          const x = e.clientX - el.getBoundingClientRect().left + el.scrollLeft
          show(Math.max(0, Math.min(bars.length - 1, Math.floor((x / el.scrollWidth) * bars.length))))
        }}
        onPointerUp={() => {
          start.current = null
        }}
        onPointerCancel={() => {
          start.current = null
          setPreview(null)
        }}
        onPointerLeave={() => {
          start.current = null
          if (pick && !dragged.current) setPreview(null)
        }}
      >
        {bars.map(({ start: at, end, count }, i) => {
          const label = pick ? weekdayShort(at) : short.format(at)
          const range = at === end ? longDate(at) : longDate(at) + ' – ' + longDate(end)
          return (
            <button
              key={at}
              className="chart-day"
              style={
                {
                  '--height': Math.max(2, (count / (peak || 1)) * 62) + '%',
                } as CSSProperties
              }
              type="button"
              aria-pressed={pick ? day === i : active === i}
              data-on={i === active}
              onPointerEnter={(e) => {
                if (e.pointerType === 'mouse' && !e.buttons) setPreview(i)
              }}
              onFocus={() => setPreview(i)}
              onBlur={() => {
                if (pick) setPreview(null)
              }}
              onClick={(e) => {
                if (dragged.current && e.detail) return
                if (pick) {
                  haptic()
                  setPreview(null)
                  pick(day === i ? null : i)
                } else {
                  haptic()
                  setPreview(i)
                }
              }}
            >
              {active === i && <span className="tip">{formatCount(count)} </span>}
              <span className="bar" style={{ height: 'var(--height)' }} />
              <span className="weekday">{label}</span>
              <span className="sr-only">
                , {range}
                {active !== i ? ', ' + formatCount(count) : ''}
              </span>
            </button>
          )
        })}
      </div>
    </>
  )
}
