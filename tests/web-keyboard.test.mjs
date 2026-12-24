import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { compileStyle, parse } from 'vue/compiler-sfc'
import postcss from 'postcss'

test('opening a mobile keyboard hides only decorations, never the app or the code field', () => {
  const filename = 'WebConnectView.vue'
  const source = readFileSync(new URL('../src/components/web/' + filename, import.meta.url), 'utf8')
  const { descriptor } = parse(source, { filename })
  const selectors = []
  for (const style of descriptor.styles) {
    const { code, errors } = compileStyle({
      source: style.content, id: 'data-v-keyboard', scoped: style.scoped, filename,
    })
    assert.deepEqual(errors, [])
    postcss.parse(code).walkRules(rule => {
      if (rule.selector.includes('web-keyboard-open')) {
        assert.match(rule.selector, /^\.web-keyboard-open\s+\./)
        rule.walkDecls('display', decl => {
          if (decl.value === 'none') selectors.push(rule.selector)
        })
      }
    })
  }
  assert.deepEqual(selectors, ['.web-keyboard-open .web-guest-hero'])
})
