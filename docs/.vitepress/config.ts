import { defineConfig } from 'vitepress'
export default defineConfig({
 title: 'Lithium',
 description: 'A Rust compiler for Luau projects',
 base: '/lithium/',
 head: [['link', { rel: 'icon', type: 'image/png', href: '/lithium/lithium.png' }]],
 themeConfig: {
 logo: '/lithium.png',
 socialLinks: [{icon:'github',link:'https://github.com/be0olej/lithium'}],
 sidebar: [
 {text:'Start here',link:'/'},
 {text:'Bindings and functions',link:'/syntax'},
 {text:'Safe access',link:'/operators'},
 {text:'Constants and modules',link:'/modules'},
 {text:'Structs and bindings',link:'/constructs'},
 {text:'Async and futures',link:'/futures'},
 {text:'Project and sourcemap',link:'/project'},
 {text:'VS Code',link:'/editor'}
 ]}
})
