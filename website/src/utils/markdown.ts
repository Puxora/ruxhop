import MarkdownIt from 'markdown-it'
import hljs from 'highlight.js/lib/core'
import bash from 'highlight.js/lib/languages/bash'
import json from 'highlight.js/lib/languages/json'
import yaml from 'highlight.js/lib/languages/yaml'
import typescript from 'highlight.js/lib/languages/typescript'

hljs.registerLanguage('bash', bash)
hljs.registerLanguage('sh', bash)
hljs.registerLanguage('shell', bash)
hljs.registerLanguage('json', json)
hljs.registerLanguage('yaml', yaml)
hljs.registerLanguage('yml', yaml)
hljs.registerLanguage('ts', typescript)
hljs.registerLanguage('typescript', typescript)

export interface DocHeading {
  id: string
  text: string
  level: number
}

function slugifyHeading(input: string, used: Map<string, number>): string {
  const base = input
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .replace(/\s+/g, '-') || 'section'
  const count = used.get(base) ?? 0
  used.set(base, count + 1)
  return count === 0 ? base : `${base}-${count}`
}

function escapeAttr(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/"/g, '&quot;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
}

export function renderMarkdownDoc(
  source: string,
  copyLabel: string
): { html: string; headings: DocHeading[] } {
  const headings: DocHeading[] = []
  const usedIds = new Map<string, number>()

  const md = new MarkdownIt({
    html: false,
    linkify: true,
    typographer: false,
  })

  md.renderer.rules.heading_open = (tokens, idx, options, env, self) => {
    const token = tokens[idx]
    const level = Number(token.tag.slice(1))
    const inline = tokens[idx + 1]
    const text = inline ? inline.content.trim() : ''
    const id = slugifyHeading(text, usedIds)
    token.attrSet('id', id)
    if (level === 2 || level === 3) {
      headings.push({ id, text, level })
    }
    return self.renderToken(tokens, idx, options)
  }

  md.renderer.rules.fence = (tokens, idx) => {
    const token = tokens[idx]
    const info = token.info.trim().split(/\s+/)[0] || ''
    const code = token.content
    const langLabel = info || 'text'
    let highlighted: string
    if (info && hljs.getLanguage(info)) {
      highlighted = hljs.highlight(code, { language: info }).value
    } else {
      highlighted = md.utils.escapeHtml(code)
    }

    return [
      '<div class="doc-code-wrap">',
      '<div class="doc-code-head">',
      `<span class="doc-code-lang">${md.utils.escapeHtml(langLabel)}</span>`,
      `<button type="button" class="doc-code-copy" data-copy-code="${escapeAttr(code)}">${md.utils.escapeHtml(copyLabel)}</button>`,
      '</div>',
      `<pre><code>${highlighted}</code></pre>`,
      '</div>',
    ].join('')
  }

  const html = md.render(source)
  return { html, headings }
}
