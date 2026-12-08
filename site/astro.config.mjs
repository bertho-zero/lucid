// The site of Lucid: Astro with Starlight. Starlight builds the documentation that lib/sync.mjs
// prepares from docs/ and the compiler; the free pages (home, why, examples, editors, playground)
// are in src/pages, with their own layout and the same header. Hosted on GitHub Pages as a project
// page, under /lucid/.
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { DOCS_INDEX, NAVIGATION } from './lib/curation.mjs';
import { clarityGrammar, lucidDark, lucidGrammar, lucidLight } from './lib/palette.mjs';
import { GITHUB } from './lib/paths.mjs';

export default defineConfig({
  site: 'https://bertho-zero.github.io',
  base: '/lucid/',
  integrations: [
    starlight({
      title: 'Lucid',
      description: 'A language for Stacks smart contracts that compiles to readable Clarity.',
      logo: { light: './src/assets/logo.svg', dark: './src/assets/logo-dark.svg', alt: 'Lucid' },
      favicon: '/favicon.svg',
      social: [{ icon: 'github', label: 'Lucid on GitHub', href: GITHUB }],
      // Self-hosted fonts (OFL-1.1, licences in public/fonts/), then the theme.
      customCss: [
        '@fontsource-variable/atkinson-hyperlegible-next',
        '@fontsource-variable/atkinson-hyperlegible-mono',
        './src/styles/tokens.css',
        './src/styles/starlight.css',
      ],
      components: { SocialIcons: './src/components/HeaderLinks.astro' },
      expressiveCode: {
        themes: [lucidDark, lucidLight],
        shiki: { langs: [lucidGrammar(), clarityGrammar()] },
        styleOverrides: {
          borderRadius: '6px',
          borderColor: 'var(--lx-rule)',
          codeFontFamily: 'var(--lx-mono)',
          codeFontSize: '0.84rem',
          codeLineHeight: '1.7',
          uiFontFamily: 'var(--lx-font)',
          frames: { shadowColor: 'transparent', frameBoxShadowCssValue: 'none' },
        },
      },
      sidebar: [
        { label: DOCS_INDEX.title, link: DOCS_INDEX.route },
        ...NAVIGATION.map(g => ({ label: g.label, items: g.items.map(i => ({ label: i.title, link: i.route })) })),
      ],
    }),
  ],
});
