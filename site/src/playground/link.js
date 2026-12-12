// The link of the playground, without the page: the files that it carries, compressed (deflate-raw,
// then base64url), and the paths that it takes. Shared by the playground (main.js), which writes
// and reads its links, and by the tool that every page of the site gives an agent,
// `lucid_playground_link` (src/webmcp/site.js, step 22i), which writes one for files given.

// The longest link that the page writes: beyond, it offers the download.
export const LINK_LIMIT = 8000;

export const b64 = bytes => btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
export const unb64 = s => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
export async function deflate(text) {
  const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  return b64(new Uint8Array(await new Response(stream).arrayBuffer()));
}
export async function inflate(code) {
  const stream = new Blob([unb64(code)]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  return new Response(stream).text();
}

// `path` written plainly: no `.` nor empty step, a `..` folded into the step before it.
export function plain(path) {
  const out = [];
  for (const step of String(path).split('/')) {
    if (step === '' || step === '.') continue;
    if (step === '..' && out.length && out.at(-1) !== '..') out.pop();
    else out.push(step);
  }
  return out.join('/');
}
// Whether the page takes `path` for a file of a project: plain, inside the folder, a source, a
// Clarity file, JSON or notes in Markdown.
export const allowed = path => typeof path === 'string' && path === plain(path) && !path.split('/').includes('..')
  && /^[\w.-]+(?:\/[\w.-]+)*\.(luc|clar|json|md)$/.test(path);

// The hash of a link that carries a project made of `changes` to the example `key`, each file
// edited or added by its text and each deleted null, `file` in the editor: `#example=empty&edits=…`.
export const editsHash = async (key, changes, file = null) => `#${key}&edits=${await deflate(JSON.stringify(changes))}${file ? `&file=${file}` : ''}`;
