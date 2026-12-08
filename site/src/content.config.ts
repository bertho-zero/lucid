// The documentation collection of Starlight. Its pages are written into src/content/docs/ by
// lib/sync.mjs at each build, from docs/ of the repository and the compiler; git ignores them.
import { defineCollection } from 'astro:content';
import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';

export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
};
