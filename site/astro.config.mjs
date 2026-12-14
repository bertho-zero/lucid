// The site of Lucid: Astro with Starlight. Starlight builds the documentation that lib/sync.mjs
// prepares from docs/ and the compiler; the free pages (home, why, examples, editors, playground)
// are in src/pages, with their own layout and the same header. Hosted on GitHub Pages as a project
// page, under /lucid/.
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { DOCS_INDEX, NAVIGATION } from './lib/curation.mjs';
import { clarityGrammar, lucidDark, lucidGrammar, lucidLight } from './lib/palette.mjs';
import { copyFileSync, cpSync, existsSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CLARINET_LICENCES, SDK_LICENCES } from './lib/licences.mjs';
import { BASE, GITHUB, REPO, SITE_ORIGIN } from './lib/paths.mjs';
import { AGENTS } from './lib/agents.mjs';

// The licence of each package that the playground ships, copied from the package into the build
// (dist/licences/), never into the repository; and those of the crates of Clarinet's check, from
// beside the module.
const licences = {
  name: 'lucid-licences',
  hooks: {
    'astro:build:done': ({ dir }) => {
      const out = join(fileURLToPath(dir), 'licences');
      mkdirSync(out, { recursive: true });
      for (const p of SDK_LICENCES) if (p.text) copyFileSync(p.text, join(fileURLToPath(dir), p.file));
      for (const { from, file } of CLARINET_LICENCES.crates.flatMap(c => c.files)) {
        mkdirSync(dirname(join(fileURLToPath(dir), file)), { recursive: true });
        copyFileSync(from, join(fileURLToPath(dir), file));
      }
    },
  },
};

// The documentation for agents that lib/sync.mjs writes from the compiler (lib/agents.mjs): the
// Markdown of each page beside it, llms.txt and llms-full.txt at the root.
const agents = {
  name: 'lucid-agents',
  hooks: {
    'astro:build:done': ({ dir }) => {
      if (!existsSync(AGENTS)) throw new Error('site: no src/generated/agents/: run lib/sync.mjs first');
      cpSync(AGENTS, fileURLToPath(dir), { recursive: true });
    },
  },
};

// The JSON Schemas of the repository (schemas/), at the address that each `$id` gives:
// https://bertho-zero.github.io/lucid/schemas/lucid.schema.json and the others.
const schemas = {
  name: 'lucid-schemas',
  hooks: {
    'astro:build:done': ({ dir }) => {
      cpSync(join(REPO, 'schemas'), join(fileURLToPath(dir), 'schemas'), { recursive: true });
    },
  },
};

export default defineConfig({
  site: SITE_ORIGIN,
  base: BASE,
  // The playground imports wasm/lucidc.mjs, outside the site's folder.
  vite: { server: { fs: { allow: [REPO] } } },
  integrations: [
    licences,
    agents,
    schemas,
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
