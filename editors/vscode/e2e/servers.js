// @ts-check
// The servers `lucidc lsp` running in a folder, read from /proc: on Linux only, an empty list
// elsewhere. e2e/run.js and e2e/suite.js count them.
'use strict';

const {readdirSync, readFileSync, readlinkSync} = require('node:fs');

/**
 * @param {string} folder The working folder of the servers, a real path.
 * @returns {number[]} Their process ids.
 */
function servers(folder) {
  if (process.platform !== 'linux') return [];
  return readdirSync('/proc')
    .filter(pid => {
      try {
        const command = readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0');
        return command[1] === 'lsp' && readlinkSync(`/proc/${pid}/cwd`) === folder;
      } catch {
        return false;
      }
    })
    .map(Number);
}

module.exports = {servers};
