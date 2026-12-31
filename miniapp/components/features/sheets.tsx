import { Artwork } from '@/components/ui/artwork'
import botArt from '@/components/art/bot.webp'
import dynamic from 'next/dynamic'
import { t, remember, preference } from '@/lib/i18n'
import { CopyButton } from '@/components/ui/copy-button'
import { useState } from 'react'
import { useSession, useCopy, type Sheet } from '@/hooks/session'
import { Choices, Row } from '@/components/ui/controls'
import { SheetFrame } from '@/components/ui/sheet'
import { botUrl } from '@/lib/config'
import { EntryDetails } from './entry-details'

const Help = dynamic(() => import('./guides').then((mod) => mod.Help))
const ModuleSheet = dynamic(() => import('./modules').then((mod) => mod.ModuleSheet))
const AdminSheet = dynamic(() => import('./admin').then((mod) => mod.AdminSheet))

function Guide() {
  const {
    data: { viewer, connection },
  } = useSession()
  const url = botUrl(connection.botUsername)
  const [account, setAccount] = useState(() => {
    const saved = preference('guide.' + viewer.premium)
    return saved === 'premium' || saved === 'regular' ? saved : viewer.premium ? 'premium' : 'regular'
  })
  const premium = account === 'premium'
  const steps = premium
    ? [t('openSettings'), t('chooseTelegramBusiness'), t('openChatbots')]
    : [t('openYourProfile'), t('tapEdit'), t('chooseAutomation')]
  return (
    <SheetFrame title={t('howToConnectTheBot')} art={<Artwork src={botArt} size={72} />}>
      <Choices
        label={t('accountType')}
        options={[
          { key: 'premium', label: t('withPremium') },
          { key: 'regular', label: t('withoutPremium') },
        ]}
        value={account}
        onChange={(choice) => {
          remember('guide.' + viewer.premium, choice)
          setAccount(choice)
        }}
      />
      {!premium && <p className="muted">{t('updateTelegramHint')}</p>}
      <ol className="list-decimal pl-6 space-y-3">
        {steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
        <li>
          {t('pasteTheBotLink')}
          <CopyButton text={url} label={url.slice(8)} />
        </li>
        <li>{t('grantPermissions')}</li>
      </ol>
      <p className="hint">{t('refreshConnectionHint')}</p>
    </SheetFrame>
  )
}
function Commands() {
  const {
    data: { commands },
  } = useSession()
  const copy = useCopy()
  return (
    <SheetFrame title={t('commands')}>
      <div>
        {[
          [commands.mute, t('muteDescription')],
          [commands.prank, t('countDescription')],
          [commands.stop, t('stopCountDescription')],
        ].map(([cmd, note]) => (
          <Row key={cmd} title={cmd} note={note} icon="copy" onClick={() => copy(cmd)} />
        ))}
      </div>
    </SheetFrame>
  )
}

export function Sheets({ sheet }: { sheet: Exclude<Sheet, 'tour'> }) {
  const { data } = useSession()
  if (typeof sheet !== 'string') return <EntryDetails entry={sheet} />
  switch (sheet) {
    case 'help':
      return <Help />
    case 'guide':
      return <Guide />
    case 'commands':
      return <Commands />
    case 'power':
    case 'bans':
    case 'user':
      return data.viewer.isAdmin && data.admin ? <AdminSheet name={sheet} admin={data.admin} /> : null
    default:
      return <ModuleSheet name={sheet} />
  }
}
