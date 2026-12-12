// @ts-check
// The servers `lucidc lsp` running in a folder, read from /proc: on Linux only, an empty list
// elsewhere. e2e/run.js and e2e/suite.js count them, and suite.js reads the program they run.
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

/**
 * The program that a process runs, as it was started: the first word of its command line.
 * @param {number} pid
 */
function program(pid) {
  return readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0')[0];
}

module.exports = {program, servers};
