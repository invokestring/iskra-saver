import { Artwork } from '@/components/ui/artwork'
import { WeeklySummary } from './activity'
import botArt from '@/components/art/bot.webp'
import { t } from '@/lib/i18n'
import { useSession } from '@/hooks/session'
import { dayTotal } from '@/lib/journal'
import { openLink } from '@/lib/telegram'
import { Button, Empty, Icon } from '@/components/ui/controls'
import { Entries } from './journal'

function Shortcuts() {
  const {
    open,
    data: { links },
  } = useSession()
  const shortcuts = [
    ['commands', t('commands'), () => open('commands')],
    ['channel', t('channel'), () => openLink(links.channel)],
    ['support', t('support'), () => openLink(links.support)],
  ] as const
  return (
    <aside className="actions">
      <section className="panel quick">
        <h2>{t('quickActions')}</h2>
        <div className="shortcuts">
          {shortcuts.map(([name, title, run]) => (
            <button className="shortcut" key={name} type="button" onClick={run}>
              <Icon name={name} size={24} />
              <span>{title}</span>
              <Icon name={name === 'commands' ? 'right' : 'external'} size={18} className="muted" />
            </button>
          ))}
        </div>
      </section>
    </aside>
  )
}

export function Home({ showStats, browse }: { showStats: () => void; browse: () => void }) {
  const {
    data: { connection, week, history, journal },
    open,
    go,
  } = useSession()
  return (
    <section className="home">
      {!connection.connected && !journal.length && (
        <div className="activity welcome glass subtle">
          <div>
            <h2>{t('connectYourBot')}</h2>
            <p>{t('connectionHint')}</p>
            <Button variant="primary" onClick={() => go('bot')}>
              {t('bot')} <Icon name="arrow" size={20} />
            </Button>
          </div>
          <Artwork src={botArt} size={192} eager />
        </div>
      )}
      {(week.some(dayTotal) || history.some(dayTotal)) && <WeeklySummary showStats={showStats} />}
      <div className="home-grid">
        {(connection.connected || journal.length > 0) && (
          <section className="panel recent">
            <div className="section-head">
              <h2>{t('recent')}</h2>
              {journal.length > 0 && (
                <Button variant="link" aria-label={t('fullJournal')} onClick={browse}>
                  {t('fullJournal')}
                  <Icon name="arrow" size={18} />
                </Button>
              )}
            </div>
            {journal.length ? (
              <ul>
                <Entries entries={journal.slice(0, 4)} />
              </ul>
            ) : (
              <Empty title={t('noEventsYet')}>
                <Button onClick={() => open('help')}>{t('help')}</Button>
              </Empty>
            )}
          </section>
        )}
        <Shortcuts />
      </div>
    </section>
  )
}
