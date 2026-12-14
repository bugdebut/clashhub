// The site of the program: what it does, page by page, with pictures of it.
//
// GitHub Pages serves a project site from `/<repository>/`, so every address of
// the site carries that prefix. The prefix is taken from the environment, so a
// local run is served from the root and the published one from the prefix, with
// nothing to remember while writing a page.
const baseURL = process.env.NUXT_APP_BASE_URL || '/'

export default defineNuxtConfig({
  modules: ['@nuxt/ui', '@nuxt/content'],

  css: ['~/assets/css/main.css'],

  app: {
    baseURL,
    head: {
      htmlAttrs: { lang: 'zh-CN' },
      link: [{ rel: 'icon', type: 'image/png', href: `${baseURL}logo.png` }]
    }
  },

  content: {
    build: {
      markdown: {
        toc: { searchDepth: 1 }
      }
    }
  },

  ui: {
    // The colours of the program: the brand colour of the pages of the
    // program itself, so the site does not look like another program.
    theme: {
      colors: ['primary', 'secondary', 'success', 'info', 'warning', 'error', 'neutral']
    }
  },

  compatibilityDate: '2026-06-30',

  // The site is a folder of files and nothing else: no server is needed to read
  // it, which is what GitHub Pages hands out.
  nitro: {
    preset: 'github_pages'
  },

  prerender: {
    routes: ['/'],
    crawlLinks: true
  }
})
