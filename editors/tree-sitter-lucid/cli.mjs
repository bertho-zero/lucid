// Runs the tree-sitter CLI pinned in package.json, with its caches and its configuration in
// build/ (git-ignored) instead of the home folder: the parser it compiles, its lock, and a
// configuration that names the parent folder, where it finds this grammar for `highlight`.
// Usage: node cli.mjs ARGUMENTS…   (npm run tree-sitter -- ARGUMENTS…)
import {spawnSync} from 'node:child_process';
import {mkdirSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';

const here = import.meta.dirname;
const build = join(here, 'build');
const config = join(build, 'config', 'tree-sitter');
mkdirSync(config, {recursive: true});
writeFileSync(join(config, 'config.json'), JSON.stringify({'parser-directories': [resolve(here, '..')]}) + '\n');

// The environment of a run of the CLI, for the scripts that spawn it themselves.
export const environment = {
  ...process.env,
  TREE_SITTER_LIBDIR: join(build, 'lib'),
  XDG_CACHE_HOME: join(build, 'cache'),
  XDG_CONFIG_HOME: dirname(config),
};
export const binary = join(here, 'node_modules', 'tree-sitter-cli', 'tree-sitter');

if (process.argv[1] && resolve(process.argv[1]) === join(here, 'cli.mjs')) {
  const run = spawnSync(binary, process.argv.slice(2), {cwd: here, env: environment, stdio: 'inherit'});
  if (run.error) throw run.error;
  process.exit(run.status ?? 1);
}
