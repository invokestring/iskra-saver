type Segment = { kind: 'added' | 'removed' | 'same'; text: string }
const TOKEN_LIMIT = 600

function tokenize(text: string) {
  return text.split(/(\s+|[.,!?;:…]+)/).filter((token) => token.length > 0)
}

function commonLengths(before: string[], after: string[]) {
  const table = Array.from({ length: before.length + 1 }, () => new Uint16Array(after.length + 1))
  for (let row = before.length - 1; row >= 0; row -= 1) {
    for (let column = after.length - 1; column >= 0; column -= 1) {
      table[row][column] =
        before[row] === after[column]
          ? table[row + 1][column + 1] + 1
          : Math.max(table[row + 1][column], table[row][column + 1])
    }
  }
  return table
}

function appendSegment(segments: Segment[], kind: Segment['kind'], text: string) {
  const previous = segments.at(-1)
  if (previous?.kind === kind) {
    previous.text += text
  } else {
    segments.push({ kind, text })
  }
}

function walk(before: string[], after: string[], table: Uint16Array[]) {
  const segments: Segment[] = []
  let row = 0
  let column = 0
  while (row < before.length && column < after.length) {
    if (before[row] === after[column]) {
      appendSegment(segments, 'same', before[row])
      row += 1
      column += 1
    } else if (table[row + 1][column] >= table[row][column + 1]) {
      appendSegment(segments, 'removed', before[row])
      row += 1
    } else {
      appendSegment(segments, 'added', after[column])
      column += 1
    }
  }
  before.slice(row).forEach((token) => appendSegment(segments, 'removed', token))
  after.slice(column).forEach((token) => appendSegment(segments, 'added', token))
  return segments
}

function isReplacement(segments: Segment[], index: number) {
  return segments[index]?.kind === 'removed' && segments[index + 1]?.kind === 'added'
}

function isBridge(segment: Segment) {
  return segment.kind === 'same' && /^\s+$/.test(segment.text)
}

function joinReplacements(segments: Segment[]) {
  const joined: Segment[] = []
  let index = 0
  while (index < segments.length) {
    const segment = segments[index]
    if (isReplacement(joined, joined.length - 2) && isBridge(segment) && isReplacement(segments, index + 1)) {
      joined[joined.length - 2].text += segment.text + segments[index + 1].text
      joined[joined.length - 1].text += segment.text + segments[index + 2].text
      index += 3
    } else {
      joined.push({ ...segment })
      index += 1
    }
  }
  return joined
}

function wholeReplacement(before: string, after: string) {
  return (
    [
      { kind: 'removed', text: before },
      { kind: 'added', text: after },
    ] as Segment[]
  ).filter((segment) => segment.text.length > 0)
}

export function diffWords(before: string, after: string) {
  const beforeTokens = tokenize(before)
  const afterTokens = tokenize(after)
  if (beforeTokens.length > TOKEN_LIMIT || afterTokens.length > TOKEN_LIMIT) {
    return wholeReplacement(before, after)
  }
  return joinReplacements(walk(beforeTokens, afterTokens, commonLengths(beforeTokens, afterTokens)))
}
