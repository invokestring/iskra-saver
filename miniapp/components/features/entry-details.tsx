import { t } from '@/lib/i18n'
import { useState } from 'react'
import { CopyButton } from '@/components/ui/copy-button'
import { Button, Icon, Choices } from '@/components/ui/controls'
import { SheetFrame } from '@/components/ui/sheet'
import { useClock } from '@/hooks/use-clock'
import { openLink } from '@/lib/telegram'
import { useSession } from '@/hooks/session'
import { botUrl } from '@/lib/config'
import { clockTime, dayTitle } from '@/lib/format'
import { ENTRY_KINDS, entrySummary } from '@/lib/journal'
import type { Entry } from '@/types/model'
import { Author } from './journal'
import { diffWords } from '@/lib/diff'

function Difference({ before, after }: { before: string; after: string }) {
  return diffWords(before, after).map(({ kind, text }, i) =>
    kind === 'removed' ? <del key={i}>{text}</del> : kind === 'added' ? <ins key={i}>{text}</ins> : text,
  )
}
export function EntryDetails({ entry }: { entry: Entry }) {
  const { data } = useSession()
  const [view, setView] = useState('diff')

  const now = useClock(60000)
  const text =
    entry.kind === 'edited'
      ? view === 'after'
        ? entry.after
        : entry.before
      : entry.kind === 'deleted'
        ? entry.text
        : null
  return (
    <SheetFrame title={t(ENTRY_KINDS[entry.kind])}>
      <div className="flex gap-3 items-center">
        <Author entry={entry} avatar />
        <div className="min-w-0">
          <h3>
            <Author entry={entry} />
          </h3>
          <p className="muted">
            {dayTitle(entry.at, now)} {t('at')} {clockTime(entry.at)}
          </p>
        </div>
      </div>
      {entry.kind === 'edited' && (
        <Choices
          label={t('messageVersion')}
          value={view}
          onChange={setView}
          options={[
            { key: 'diff', label: t('changes') },
            { key: 'before', label: t('before') },
            { key: 'after', label: t('after') },
          ]}
        />
      )}
      <div className="bubble" key={view}>
        {entry.kind === 'edited' && view === 'diff' ? (
          <Difference {...entry} />
        ) : (
          (text ?? entrySummary(entry))
        )}
      </div>
      {entry.kind === 'media' && (
        <Button onClick={() => openLink(botUrl(data.connection.botUsername))}>
          <Icon name={entry.media.type} />
          {t('openChat')}
        </Button>
      )}
      {text && (
        <CopyButton
          primary
          key={'copy-' + view}
          text={text}
          label={entry.kind === 'edited' && view === 'diff' ? t('copyOriginal') : t('copy')}
        />
      )}
      {entry.chat.username && (
        <Button onClick={() => openLink('https://t.me/' + entry.chat.username)}>
          <Icon name="chat" />
          {t('openChat')}
        </Button>
      )}
    </SheetFrame>
  )
}
