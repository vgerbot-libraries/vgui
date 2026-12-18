import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import starlightThemeDracula from 'starlight-theme-dracula';
import { componentCategories } from './src/data/components.ts';
export default defineConfig({
  site: 'https://vgerbot-libraries.github.io',
  base: '/vgui',
  output: 'static',
  integrations: [
    starlight({
      plugins: [starlightThemeDracula()],
      title: {
        en: 'vgui',
        'zh-CN': 'vgui',
      },
      description: 'A declarative, reactive GUI framework for Rust, built on GPUI.',
      defaultLocale: 'root',
      locales: {
        root: { label: 'English', lang: 'en' },
        'zh-cn': { label: '简体中文', lang: 'zh-CN' },
      },
      social: [
        {
          icon: 'github',
          label: 'GitHub',
          href: 'https://github.com/vgerbot-libraries/vgui',
        },
      ],
      sidebar: [
        {
          label: 'Start Here',
          translations: { 'zh-CN': '从这里开始' },
          items: [
            {
              label: 'Introduction',
              translations: { 'zh-CN': '简介' },
              link: '/docs/',
            },
            {
              label: 'Installation',
              translations: { 'zh-CN': '安装' },
              link: '/docs/installation/',
            },
            {
              label: 'Quick Start',
              translations: { 'zh-CN': '快速开始' },
              link: '/docs/quick-start/',
            },
            {
              label: 'Your First Reactive View',
              translations: { 'zh-CN': '第一个响应式视图' },
              link: '/docs/first-reactive-view/',
            },
            {
              label: 'Native & Web',
              translations: { 'zh-CN': '原生与 Web' },
              link: '/docs/native-and-web/',
            },
            {
              label: 'Compatibility & Troubleshooting',
              translations: { 'zh-CN': '兼容性与故障排查' },
              link: '/docs/compatibility-troubleshooting/',
            },
          ],
        },
        {
          label: 'Core Concepts',
          translations: { 'zh-CN': '核心概念' },
          items: [
            {
              label: 'Architecture',
              translations: { 'zh-CN': '架构' },
              link: '/docs/architecture/',
            },
            {
              label: 'The view! Macro',
              translations: { 'zh-CN': 'view! 宏' },
              link: '/docs/view-macro/',
            },
            {
              label: 'Reactivity',
              translations: { 'zh-CN': '响应式状态' },
              link: '/docs/reactivity/',
            },
            {
              label: 'Control Flow',
              translations: { 'zh-CN': '控制流' },
              link: '/docs/control-flow/',
            },
            {
              label: 'Custom Components',
              translations: { 'zh-CN': '自定义组件' },
              link: '/docs/custom-components/',
            },
          ],
        },
        {
          label: 'Styling',
          translations: { 'zh-CN': '样式' },
          items: [
            {
              label: 'Overview',
              translations: { 'zh-CN': '概述' },
              link: '/docs/overview/',
            },
            {
              label: 'Tailwind & Variants',
              translations: { 'zh-CN': 'Tailwind 与 Variants' },
              link: '/docs/tailwind-and-variants/',
            },
            {
              label: 'Theming & Animation',
              translations: { 'zh-CN': '主题与动画' },
              link: '/docs/theming-and-animation/',
            },
          ],
        },
        {
          label: 'Elements & State',
          translations: { 'zh-CN': '元素与状态' },
          items: [
            {
              label: 'Built-in Elements & Events',
              translations: { 'zh-CN': '内置元素与事件' },
              link: '/docs/built-in-elements-and-events/',
            },
            {
              label: 'Inputs & Forms',
              translations: { 'zh-CN': '输入与表单' },
              link: '/docs/inputs-and-forms/',
            },
            {
              label: 'Refs & Context',
              translations: { 'zh-CN': 'Refs 与 Context' },
              link: '/docs/refs-and-context/',
            },
          ],
        },
        {
          label: 'Examples',
          translations: { 'zh-CN': '示例' },
          items: [
            {
              label: 'Counter',
              translations: { 'zh-CN': '计数器' },
              link: '/docs/examples/counter/',
            },
            {
              label: 'Store & Lists',
              translations: { 'zh-CN': 'Store 与列表' },
              link: '/docs/examples/store-and-lists/',
            },
            {
              label: 'Events & Inputs',
              translations: { 'zh-CN': '事件与输入' },
              link: '/docs/examples/events-and-inputs/',
            },
          ],
        },
        {
          label: 'Components',
          translations: { 'zh-CN': '组件' },
          items: [
            {
              label: 'Overview',
              translations: { 'zh-CN': '组件概览' },
              link: '/components/',
            },
            ...componentCategories.map((category) => ({
              label: category.title.en,
              translations: { 'zh-CN': category.title['zh-cn'] },
              collapsed: true,
              items: [
                {
                  label: category.title.en,
                  translations: { 'zh-CN': category.title['zh-cn'] },
                  link: `/components/${category.slug}/`,
                },
                ...category.components.map((component) => ({
                  label: component.title.en,
                  translations: { 'zh-CN': component.title['zh-cn'] },
                  link: `/components/${category.slug}/${component.slug}/`,
                })),
              ],
            })),
          ],
        },
      ],
      expressiveCode: {
        themes: ['dracula'],
        styleOverrides: {
          borderColor: 'var(--sl-color-gray-5)',
          codeBackground: '#21222c',
        },
      },
      customCss: ['./src/styles/custom.css'],
      components: {
        Header: './src/components/Header.astro',
        Sidebar: './src/components/Sidebar.astro',
      },
      favicon: '/favicon.svg',
      pagination: false,
      lastUpdated: false,
    }),
  ],
});
