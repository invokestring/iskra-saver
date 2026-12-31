import { useRef } from 'react'
import * as m from 'motion/react-m'
import { useReducedMotion, useDragControls } from 'motion/react'
import Chart from './chart'
import { useSession } from '@/hooks/session'
import { Counter, rubberBand } from '@/components/ui/motion'

import { Choices, Icon, Empty, Button } from '@/components/ui/controls'
import { dayTotal } from '@/lib/journal'
import { statistics, type Period } from '@/lib/statistics'
import { locale, t } from '@/lib/i18n'
import { longDate } from '@/lib/format'

type Selection = {
  dismiss: () => void
  period: Period
  setPeriod: (period: Period) => void
  day: number | null
  select: (day: number | null) => void
  browse: (kind: string) => void
}
export function ActivitySkeleton() {
  return <div className="panel weekly placeholder" aria-hidden />
}

export function WeeklySummary({ showStats }: { showStats: () => void }) {
  const {
    data: { history, week },
  } = useSession()
  const { total, trend, bars } = statistics(history, week, 'week', null)
  const peak = Math.max(1, ...bars.map((bar) => bar.count))
  return (
    <button type="button" className="panel weekly" onClick={showStats}>
      <span className="section-head">
        <span className="metric-label">{t('weeklyMessages')}</span>
        <Icon name="right" className="muted" size={18} />
      </span>
      <span className="weekly-data">
        <span className="stat-value">
          <Counter value={total} />
        </span>
        {trend !== null && (
          <span className="weekly-trend">
            {trend.toLocaleString(locale(), {
              style: 'percent',
              maximumFractionDigits: 1,
              signDisplay: 'exceptZero',
            })}
            <span className="sr-only"> {t('previousWeek')}</span>
          </span>
        )}
        <span className="spark" aria-hidden>
          {bars.map((bar) => (
            <i key={bar.start} style={{ height: (bar.count / peak) * 100 + '%' }} />
          ))}
        </span>
      </span>
    </button>
  )
}
export function Activity({ dismiss, day, select, browse, period, setPeriod }: Selection) {
  const {
    data: { week, history },
    open,
  } = useSession()
  const { total, totals, trend, bars, mean } = statistics(history, week, period, day)
  const reduce = useReducedMotion()
  const controls = useDragControls()
  const start = useRef(0)
  const today = week.at(-1)
  if (!today || ![...history, ...week].some((d) => dayTotal(d) > 0))
    return (
      <div className="activity glass subtle">
        <Empty title={t('noEventsYet')}>
          <Button onClick={() => open('help')}>{t('help')}</Button>
        </Empty>
      </div>
    )
  const current = day === null ? period : 'day'
  const range = longDate(bars[0].start) + ' – ' + longDate(today.at)
  return (
    <m.section
      drag={reduce ? false : 'y'}
      dragListener={false}
      dragControls={controls}
      dragConstraints={{ top: 0, bottom: 0 }}
      dragElastic={{ top: 0.07, bottom: 0.48 }}
      dragMomentum={false}
      dragTransition={rubberBand}
      onDragEnd={(_, info) => {
        if (info.offset.y > 110 || (info.offset.y > 18 && info.velocity.y > 510)) dismiss()
      }}
      className="activity expanded-activity"
      aria-label={t('archiveStats')}
    >
      <div
        className="summary"
        onPointerDown={(event) => {
          if (reduce) {
            start.current = event.clientY
            event.currentTarget.setPointerCapture(event.pointerId)
          } else controls.start(event)
        }}
        onPointerUp={(event) => {
          if (reduce && event.clientY - start.current > 110) dismiss()
        }}
      >
        <div className="summary-head">
          <div>
            <h2 className="metric-label">{t('savedMessages')}</h2>
            <div className="stat-value" aria-live="polite" aria-atomic>
              <Counter value={total} from={week.reduce((sum, d) => sum + dayTotal(d), 0)} />
            </div>
            <div className="range">{day !== null ? longDate(week[day].at) : range}</div>
          </div>
        </div>
        <div className="metrics">
          <div>
            <span>{t(day === null ? 'today' : 'week')}</span>
            <strong>
              <Counter
                from={0}
                value={day === null ? dayTotal(today) : week.reduce((sum, d) => sum + dayTotal(d), 0)}
              />
            </strong>
          </div>
          <div>
            <span>{t(day === null ? 'dailyMean' : 'peakDay')}</span>
            <strong>
              <Counter from={0} value={day === null ? mean : Math.max(...week.map(dayTotal))} />
            </strong>
          </div>
        </div>
      </div>
      <div className="plot">
        <div>
          <Choices
            label={t('period')}
            value={current}
            options={(['day', 'week', 'month', 'allTime'] as const).map((key) => ({ key, label: t(key) }))}
            onChange={(value) => {
              setPeriod(value === 'allTime' || value === 'month' ? value : 'week')
              select(value === 'day' ? week.length - 1 : null)
            }}
          />
          {period === 'week' && (
            <div className="comparison">
              {trend !== null ? (
                <>
                  <strong data-direction={Math.sign(trend)}>
                    {trend < 0 ? '↓ ' : trend > 0 ? '↑ ' : ''}
                    {Math.abs(trend).toLocaleString(locale(), { style: 'percent', maximumFractionDigits: 1 })}
                  </strong>{' '}
                  {t(day === null ? 'previousWeek' : 'lastDay')}
                </>
              ) : (
                t('activityLabel')
              )}
            </div>
          )}
        </div>
        <div>
          <Chart key={period} bars={bars} day={day} pick={period === 'week' ? select : undefined} />
        </div>
      </div>
      <div className="breakdown" role="group" aria-label={t('categories')}>
        {(['edited', 'deleted', 'media'] as const).map((type) => (
          <button key={type} type="button" title={t('viewInJournal')} onClick={() => browse(type)}>
            <Icon name={type} size={19} />
            <span>{t(type)}</span>
            <i>
              <span style={{ transform: 'scaleX(' + totals[type] / (total || 1) + ')' }} />
            </i>
            <strong>
              <Counter from={0} value={totals[type]} />
            </strong>
            <Icon name="right" size={16} className="muted" />
          </button>
        ))}
      </div>
    </m.section>
  )
}
