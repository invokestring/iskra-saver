import { choice } from '@/lib/i18n'

const MAX_NAME_LENGTH = 64
const TIMER_MARK = String.raw`(?:\[[0-9]{2}:[0-9]{2}(?: [AP]M)?\]|\([0-9]{2}:[0-9]{2}(?: [AP]M)?\)|[0-9]{2}:[0-9]{2}(?: [AP]M)?)`
const SPACES = String.raw`[ \t\n\v\f\r]*`
const TIMER_SUFFIX = new RegExp(`(?:${SPACES}${TIMER_MARK})+${SPACES}$`)
const TIMER_PREFIX = new RegExp(`^(?:${TIMER_MARK}${SPACES})+`)

function twelve(clock: string) {
  const [hour, minute] = clock.split(':')
  const h = Number(hour)
  return String(h % 12 || 12).padStart(2, '0') + ':' + minute + (h < 12 ? ' AM' : ' PM')
}
export const TIMER_FORMATS = [
  { key: 'square', label: '[12:00]', render: (clock: string) => `[${clock}]` },
  { key: 'round', label: '(12:00)', render: (clock: string) => `(${clock})` },
  { key: 'plain', label: '12:00', render: (clock: string) => clock },
  { key: 'square12', label: '[05:30 PM]', render: (clock: string) => '[' + twelve(clock) + ']' },
  { key: 'round12', label: '(05:30 PM)', render: (clock: string) => '(' + twelve(clock) + ')' },
  { key: 'plain12', label: '05:30 PM', render: twelve },
]

export const TIMER_POSITIONS = [choice('start', 'start'), choice('middle', 'middle'), choice('end', 'end')]

export function renderTimerText(formatKey: string, clock: string) {
  const format = TIMER_FORMATS.find((candidate) => candidate.key === formatKey) ?? TIMER_FORMATS[0]
  return format.render(clock)
}

export function stripTimerMarks(value: string) {
  let cleaned = value.trim()
  for (;;) {
    const updated = cleaned.replace(TIMER_SUFFIX, '').trim().replace(TIMER_PREFIX, '').trim()
    if (updated === cleaned) {
      return updated
    }
    cleaned = updated
  }
}

function fits(value: string) {
  return Array.from(value).length <= MAX_NAME_LENGTH
}

function join(parts: string[]) {
  return parts
    .filter((part) => part.length > 0)
    .join(' ')
    .trim()
}

function nameParts(firstName: string, lastName: string) {
  return { firstName, lastName: lastName.length > 0 ? lastName : null }
}

function twoPartName(firstName: string, lastName: string) {
  const trimmedLast = lastName.trim()
  return fits(firstName) && fits(trimmedLast) ? nameParts(firstName, trimmedLast) : null
}

function separateParts(position: string, firstName: string, lastName: string, timerText: string) {
  if (position === 'start') {
    return twoPartName(join([timerText, firstName]), lastName)
  }
  if (position === 'middle') {
    return twoPartName(join([firstName, timerText]), lastName)
  }
  return twoPartName(firstName, join([lastName, timerText]))
}

function splitLongName(fullName: string, timerText: string) {
  const symbols = Array.from(fullName)
  const head = symbols.slice(0, MAX_NAME_LENGTH)
  const splitAt = head.lastIndexOf(' ')
  if (splitAt < 0) {
    return nameParts(head.join(''), symbols.slice(MAX_NAME_LENGTH, 2 * MAX_NAME_LENGTH).join(''))
  }
  const firstName = symbols.slice(0, splitAt).join('').trim()
  const lastName = symbols
    .slice(splitAt + 1, 2 * MAX_NAME_LENGTH)
    .join('')
    .trim()
  return nameParts(firstName.length > 0 ? firstName : timerText, lastName)
}

export function buildName(
  baseFirstName: string,
  baseLastName: string | null,
  timerText: string,
  position: string,
) {
  const firstName = stripTimerMarks(baseFirstName)
  const lastName = stripTimerMarks(baseLastName ?? '')
  if (lastName.length > 0) {
    const separate = separateParts(position, firstName, lastName, timerText)
    if (separate) {
      return separate
    }
  }
  const name = join([firstName, lastName])
  const fullName = position === 'start' ? join([timerText, name]) : join([name, timerText])
  return fits(fullName) ? nameParts(fullName, '') : splitLongName(fullName, timerText)
}

export function displayName({ firstName, lastName }: { firstName: string; lastName: string | null }) {
  return join([firstName, lastName ?? ''])
}
