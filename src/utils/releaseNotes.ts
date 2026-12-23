export type InlineToken =
  | { type: 'text'; value: string }
  | { type: 'strong'; value: string }
  | { type: 'code'; value: string }

export type ReleaseNoteBlock =
  | { type: 'heading'; text: string }
  | { type: 'list'; items: InlineToken[][] }
  | { type: 'paragraph'; tokens: InlineToken[] }

const CJK_RE = /[\u3400-\u9fff]/
const FULL_CHANGELOG_RE = /^\s*(?:\*{0,2})full changelog(?:\*{0,2})\s*:\s*https?:\/\/\S+\s*$/i
const REF_DEF_RE = /^\s*\[[^\]]+\]:\s*https?:\/\/\S+\s*$/
const ANCHOR_NAV_RE = /^\s*\[[^\]]+\]\(#[^)]+\)(?:\s*[·|]\s*\[[^\]]+\]\(#[^)]+\))*\s*$/
const ENGLISH_HEADING_RE = /^#{1,3}\s+english\s*$/i
const STOP_SECTION_RE = /^#{1,3}\s+(下载与安装|公开预览使用条款|downloads|public preview terms)/i

function stripMarkdownLinks(text: string): string {
  return text
    .replace(/\[([^\]]+)\]\((?:https?:\/\/|#)[^)]+\)/g, '$1')
    .replace(/\[([^\]]+)\]\[[^\]]+\]/g, '$1')
}

export function parseInlineTokens(raw: string): InlineToken[] {
  const cleaned = stripMarkdownLinks(raw).replace(/\s+/g, ' ').trim()
  if (!cleaned) return []

  const tokens: InlineToken[] = []
  const pattern = /(\*\*[^*]+\*\*|`[^`]+`)/g
  let lastIndex = 0
  let match: RegExpExecArray | null

  while ((match = pattern.exec(cleaned)) !== null) {
    if (match.index > lastIndex) {
      tokens.push({ type: 'text', value: cleaned.slice(lastIndex, match.index) })
    }
    const seg = match[0]
    if (seg.startsWith('**') && seg.endsWith('**')) {
      tokens.push({ type: 'strong', value: seg.slice(2, -2) })
    } else if (seg.startsWith('`') && seg.endsWith('`')) {
      tokens.push({ type: 'code', value: seg.slice(1, -1) })
    }
    lastIndex = pattern.lastIndex
  }

  if (lastIndex < cleaned.length) {
    tokens.push({ type: 'text', value: cleaned.slice(lastIndex) })
  }

  return tokens
}

function selectLanguageSection(lines: string[], preferZh: boolean): string[] {
  const englishIdx = lines.findIndex((line) => ENGLISH_HEADING_RE.test(line.trim()))
  if (englishIdx >= 0) {
    if (preferZh) {
      return lines.slice(0, englishIdx)
    }
    const afterEnglish = lines.slice(englishIdx + 1)
    const stopIdx = afterEnglish.findIndex((line) => STOP_SECTION_RE.test(line.trim()))
    return stopIdx >= 0 ? afterEnglish.slice(0, stopIdx) : afterEnglish
  }
  return lines
}

function parseBlocks(lines: string[]): ReleaseNoteBlock[] {
  const blocks: ReleaseNoteBlock[] = []
  let listBuffer: InlineToken[][] = []
  let paraBuffer: string[] = []
  let inCodeFence = false

  const flushList = () => {
    if (listBuffer.length) {
      blocks.push({ type: 'list', items: listBuffer })
      listBuffer = []
    }
  }

  const flushParagraph = () => {
    if (paraBuffer.length) {
      const tokens = parseInlineTokens(paraBuffer.join(' '))
      if (tokens.length) blocks.push({ type: 'paragraph', tokens })
      paraBuffer = []
    }
  }

  for (const rawLine of lines) {
    const trimmed = rawLine.trim()

    if (trimmed.startsWith('```')) {
      inCodeFence = !inCodeFence
      continue
    }
    if (inCodeFence) continue

    if (!trimmed) {
      flushList()
      flushParagraph()
      continue
    }

    if (
      FULL_CHANGELOG_RE.test(trimmed) ||
      REF_DEF_RE.test(trimmed) ||
      ANCHOR_NAV_RE.test(trimmed) ||
      trimmed.startsWith('|')
    ) {
      continue
    }

    const headingMatch = trimmed.match(/^#{1,4}\s+(.+)$/)
    if (headingMatch) {
      flushList()
      flushParagraph()
      const headingText = stripMarkdownLinks(headingMatch[1]).replace(/\*\*/g, '').trim()
      if (headingText) blocks.push({ type: 'heading', text: headingText })
      continue
    }

    const bulletMatch = trimmed.match(/^(?:[-*+•]|\d+\.)\s+(.+)$/)
    if (bulletMatch) {
      flushParagraph()
      const tokens = parseInlineTokens(bulletMatch[1])
      if (tokens.length) listBuffer.push(tokens)
      continue
    }

    flushList()
    paraBuffer.push(trimmed)
  }

  flushList()
  flushParagraph()
  return blocks
}

function blockText(block: ReleaseNoteBlock): string {
  if (block.type === 'heading') return block.text
  if (block.type === 'paragraph') return block.tokens.map((t) => t.value).join('')
  return block.items.map((row) => row.map((t) => t.value).join('')).join(' ')
}

function filterBilingualBlocks(blocks: ReleaseNoteBlock[], preferZh: boolean): ReleaseNoteBlock[] {
  const hasZh = blocks.some((b) => CJK_RE.test(blockText(b)))
  const hasEn = blocks.some((b) => {
    const txt = blockText(b)
    return !CJK_RE.test(txt) && /[a-zA-Z]{4,}/.test(txt)
  })

  if (!hasZh || !hasEn) return blocks

  const filtered = blocks.filter((b) => {
    const hasCjk = CJK_RE.test(blockText(b))
    return preferZh ? hasCjk : !hasCjk
  })

  return filtered.length ? filtered : blocks
}

export function parseReleaseNotes(rawNotes: string | undefined, locale: string): ReleaseNoteBlock[] {
  if (!rawNotes?.trim()) return []
  const preferZh = locale.toLowerCase().startsWith('zh')
  const rawLines = rawNotes.replace(/\r\n?/g, '\n').split('\n')
  const scopedLines = selectLanguageSection(rawLines, preferZh)
  const blocks = parseBlocks(scopedLines)
  return filterBilingualBlocks(blocks, preferZh)
}

export function formatReleaseDate(iso: string | undefined, locale: string): string {
  if (!iso?.trim()) return ''
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return ''
  try {
    return new Intl.DateTimeFormat(locale, {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    }).format(date)
  } catch {
    return iso.slice(0, 10)
  }
}
