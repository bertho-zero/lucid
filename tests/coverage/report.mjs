const esc = value => String(value).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
const labels = {all:'All',lucid:'Lucid syntax',alias:'Alias',qualified:'Qualified form',raw:'Clarity block only',inactive:'Outside the target'};
function route(row) {
  if(!row.versions.length) return 'inactive';
  if(row.alias_of) return 'alias';
  if(row.samples.some(c=>c.lucid || c.body)) return 'lucid';
  return row.samples.some(c=>c.qualified)?'qualified':'raw';
}
const snippet = (label,values) => '<section><h3>'+label+'</h3>'+values.map(s=>'<pre><code>'+esc(s)+'</code></pre>').join('')+'</section>';
function rowMarkup(r) {
  const way=route(r), isDecl=r.kind==='definition';
  const status=v=>r.versions.includes(v)?(isDecl?'Deployed':'Executed'):'—';
  const samples=r.samples, details=[];
  if(way==='inactive') {
    details.push('<p>Available from Clarity '+r.introduced_in+' to Clarity '+(r.removed_in-1)+'.</p>');
  } else {
    if(way==='alias') details.push('<p>Another name of <code>'+esc(r.alias_of)+'</code> (same function in stacks-core): the Lucid form emits <code>'+esc(r.alias_of)+'</code>.</p>');
    const direct=samples.flatMap(c=>c.body?[c.body]:c.lucid?[c.lucid]:[]);
    if(direct.length) details.push(snippet('Lucid syntax',direct));
    const q=samples.flatMap(c=>c.qualified?[c.qualified]:[]);
    if(q.length) details.push(snippet(r.kind==='keyword'?'Qualified keyword':'Qualified form',q));
    details.push(snippet('Embedded Clarity · reference',samples.map(c=>c.raw)));
    if(isDecl) details.push('<p>Declaration compiled in the Lucid project and in the reference Clarity project, then loaded by the simnet.</p>');
    else {
      const expected=samples.map(c=>typeof c.expected==='string'?c.expected:'Format checked: '+c.expected.source);
      details.push(snippet('Expected result, in the order of the examples',expected));
    }
  }
  return '<details class="entry" data-route="'+way+'" data-name="'+esc(r.clarity_name)+'"><summary><span class="primitive"><span class="chevron" aria-hidden="true">›</span><code>'+esc(r.clarity_name)+'</code></span><span class="tag '+way+'">'+labels[way]+'</span><span class="status">'+status(7)+'</span></summary><div class="detail">'+details.join('')+'</div></details>';
}
export function renderMatrix(rows,registry) {
  const counts={all:rows.length,lucid:0,alias:0,qualified:0,raw:0,inactive:0};
  rows.forEach(r=>counts[route(r)]++);
  const filters=Object.entries(labels).map(([k,label])=>'<button type="button" class="filter" data-filter="'+k+'" aria-pressed="'+(k==='all')+'">'+label+' <b>'+counts[k]+'</b></button>').join('');
  const total=rows.filter(r=>r.versions.includes(7)).length;
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Lucid ${registry.lucid_version} coverage · Clarity 7</title>
<style>
:root{color-scheme:light;--ink:#172e31;--muted:#425d60;--line:#cbd9d5;--teal:#086756;--paper:#fbfcf8}*{box-sizing:border-box}body{margin:0;background:var(--paper);color:var(--ink);font:16px/1.5 system-ui,sans-serif}main{max-width:1070px;margin:auto;padding:42px 32px 64px}header{border-top:5px solid var(--teal);padding:24px 0 20px}.edition{color:var(--teal);font:600 .85rem ui-monospace,monospace;letter-spacing:.04em;margin:0}h1{font-size:clamp(2rem,6vw,4rem);line-height:1.04;letter-spacing:-.05em;margin:12px 0 14px}p{margin:.5rem 0}.lead{max-width:84ch;color:var(--muted)}code,pre{font-family:ui-monospace,"DejaVu Sans Mono",monospace}button,input{font:inherit}button{cursor:pointer}.filters{display:flex;flex-wrap:wrap;gap:8px;margin:18px 0}.filter{color:var(--ink);background:white;border:1px solid var(--line);border-radius:8px;padding:7px 11px}.filter b{font-variant-numeric:tabular-nums;margin-left:4px}.filter[aria-pressed=true]{background:var(--ink);color:white;border-color:var(--ink)}.filter:hover{border-color:var(--teal)}input{max-width:100%;width:320px;padding:9px 12px;border:1px solid #8a9e99;border-radius:6px;color:var(--ink);background:white}.search{display:flex;flex-wrap:wrap;gap:10px;align-items:center;margin:15px 0}output{color:var(--muted);font-size:.87rem}.columns,.entry summary{display:grid;grid-template-columns:minmax(0,2fr) minmax(0,1.35fr) minmax(0,.7fr);gap:10px;align-items:center}.columns{border-bottom:2px solid var(--ink);padding:12px 8px;font-size:.81rem;font-weight:650;color:var(--muted)}.entry{border-bottom:1px solid var(--line)}.entry summary{list-style:none;padding:11px 8px;cursor:pointer}.entry summary::-webkit-details-marker{display:none}.entry summary:hover,.entry[open] summary{background:#edf4ef}.primitive{display:flex;align-items:center;gap:9px;min-width:0}.primitive code{overflow-wrap:anywhere;font-weight:650}.chevron{display:inline-block;color:var(--teal);font:600 1.3rem/1 monospace}.entry[open] .chevron{transform:rotate(90deg)}.tag{width:fit-content;font-size:.78rem;padding:3px 7px;border-radius:4px;line-height:1.35}.tag.lucid{background:#dcefe2;color:#195439}.tag.qualified{background:#e2ebfb;color:#244b76}.tag.alias{background:#efe7f6;color:#553a71}.tag.raw{background:#f8e9d8;color:#71471d}.tag.inactive{background:#e7eae6;color:#505955}.status{font-size:.84rem;color:var(--muted)}.detail{background:white;border-left:3px solid #659586;padding:12px 18px 18px}.detail h3{margin:8px 0 3px;font-size:.83rem;color:var(--muted)}pre{margin:0 0 4px;white-space:pre-wrap;overflow-wrap:anywhere;background:#f4f6f2;border-radius:4px;padding:6px 9px;font-size:.86rem}footer{margin-top:24px;color:var(--muted);font-size:.9rem}.empty{padding:18px 8px}[hidden]{display:none!important}:focus-visible{outline:3px solid #007b79;outline-offset:3px}@media(max-width:600px){main{padding:18px 12px 38px}.columns,.entry summary{grid-template-columns:minmax(0,1.65fr) minmax(0,1fr) minmax(0,.61fr);gap:5px}.entry summary,.columns{padding:9px 2px}.primitive{gap:4px;font-size:.82rem}.tag,.status,.columns{font-size:.68rem}.tag{padding:3px}.search{gap:6px}.detail{padding:7px}.filter{font-size:.85rem}}
</style></head>
<body><main><header><p class="edition">Lucid ${registry.lucid_version} / Clarity 7</p><h1>Lucid coverage</h1>
<p class="lead">Of the ${rows.length} entries of the registry, ${total} are active in Clarity 7, the only target of the compiler. Each row shows the most direct tested form. Open it to see the variants and the expected result.</p></header>
<div id="controls" hidden><div class="filters" role="group" aria-label="Filter by form">${filters}</div>
<div class="search"><label for="query">Primitive</label><input id="query" type="search" placeholder="Name, for example filter" autocomplete="off"><output id="count" aria-live="polite"></output></div></div>
<div class="columns" aria-hidden="true"><span>Primitive</span><span>Tested form</span><span>Clarity 7</span></div>
${rows.map(rowMarkup).join('\n')}
<p class="empty" id="empty" hidden>No primitive matches this search.</p>
<footer><p>Functions and keywords were executed on examples in simnet. Declarations were compiled, then deployed. For dynamic results, the matrix shows the format that was checked. Edge cases and execution cost are beyond the scope of this matrix.</p>
<p>Reference: stacks-core ${esc(registry.upstream.tag)}, Clarinet 4.3.0. To replay the verification from the repository: <code>npm ci --prefix tests</code>, then <code>npm run test:coverage --prefix tests</code>.</p></footer></main>
<script>
const entries=[...document.querySelectorAll('.entry')],filters=[...document.querySelectorAll('.filter')],query=document.querySelector('#query');
let route='all';
function update(){const term=query.value.trim().toLowerCase();let n=0;for(const entry of entries){entry.hidden=!(route==='all'||entry.dataset.route===route)||!entry.dataset.name.toLowerCase().includes(term);if(!entry.hidden)n++;}document.querySelector('#count').textContent=n+(n===1?' entry':' entries');document.querySelector('#empty').hidden=n!==0;}
for(const button of filters)button.addEventListener('click',()=>{route=button.dataset.filter;for(const b of filters)b.setAttribute('aria-pressed',String(b===button));update();});
query.addEventListener('input',update);document.querySelector('#controls').hidden=false;update();
</script></body></html>\n`;
}
