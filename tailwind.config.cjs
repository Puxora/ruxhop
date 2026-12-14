module.exports = {
  content: ['./index.html', './src/**/*.{vue,ts}'],
  darkMode: 'class',
  theme: {
    extend: {
      colors: {
        primary: 'var(--brand)',
        background: 'var(--bg)',
        foreground: 'var(--ink)',
        border: 'var(--line)',
      },
    },
  },
}
