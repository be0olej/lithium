import { defineConfig } from 'vitepress'

export default defineConfig({
  title: 'Lithium',
  description: 'Learn how Lithium turns typed .lithlu source into Luau.',
  base: '/lithium/',
  head: [['link', { rel: 'icon', type: 'image/png', href: '/lithium/lithium.png' }]],
  themeConfig: {
    logo: '/lithium.png',
    search: { provider: 'local' },
    outline: { level: [2, 3] },
    socialLinks: [{ icon: 'github', link: 'https://github.com/be0olej/lithium' }],
    sidebar: [
      {
        text: 'Start here',
        items: [
          { text: 'Install and compile', link: '/' },
          { text: 'One stack of wood', link: '/walkthrough' }
        ]
      },
      {
        text: 'Language',
        items: [
          { text: 'Bindings, functions and types', link: '/syntax' },
          { text: 'Structs, interfaces and traits', link: '/constructs' },
          { text: 'Safe access and defaults', link: '/operators' },
          { text: 'Modules and imports', link: '/modules' },
          { text: 'Luau packages', link: '/packages' },
          { text: 'Async and futures', link: '/futures' }
        ]
      },
      {
        text: 'Tools',
        items: [
          { text: 'Projects and sourcemaps', link: '/project' },
          { text: 'VS Code', link: '/editor' }
        ]
      }
    ]
  }
})
