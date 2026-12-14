export default defineAppConfig({
  ui: {
    colors: {
      // The program's pages are dark and quiet; the site follows the same green
      // as the mark of the program.
      primary: 'green',
      neutral: 'slate'
    },
    footer: {
      slots: {
        root: 'border-t border-default',
        left: 'text-sm text-muted'
      }
    }
  },
  seo: {
    siteName: 'ClashHub'
  },
  header: {
    title: 'ClashHub',
    to: '/',
    search: true,
    colorMode: true,
    links: [
      {
        icon: 'i-simple-icons-github',
        to: 'https://github.com/bugdebut/clashhub',
        target: '_blank',
        'aria-label': 'GitHub'
      }
    ]
  },
  footer: {
    credits: `ClashHub · AGPL-3.0-only · 页面用 Nuxt UI 搭成`,
    colorMode: false,
    links: [
      {
        icon: 'i-simple-icons-github',
        to: 'https://github.com/bugdebut/clashhub',
        target: '_blank',
        'aria-label': 'GitHub'
      }
    ]
  },
  toc: {
    title: '本页目录',
    bottom: {
      title: '相关',
      edit: 'https://github.com/bugdebut/clashhub/edit/dev/website/content',
      links: [
        {
          icon: 'i-lucide-download',
          label: '下载最新的版本',
          to: 'https://github.com/bugdebut/clashhub/releases/latest',
          target: '_blank'
        },
        {
          icon: 'i-lucide-circle-help',
          label: '遇到问题怎么办',
          to: 'https://github.com/bugdebut/clashhub/issues',
          target: '_blank'
        }
      ]
    }
  }
})
