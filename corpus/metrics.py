#!/usr/bin/env python3
"""Corpus metrics: lines, backticks, clarity blocks, clarity::, functions.
Reads the .luc sources (no compiler is called; compile-all.sh and equivalence.mjs use
target/release/lucidc).
Usage: python3 -I metrics.py [--detail] [--before metrics-v0.7.txt]
  --before FILE  adds the before → after table, FILE being an earlier output of this script."""
import re, sys, collections, os
here = os.path.dirname(os.path.abspath(__file__))
CORPUS = [
    ('stx-defi', 'StxDefi.luc'), ('megapont-nft', 'MegapontApeClub.luc'), ('send-many', 'SendMany.luc'),
    ('bns-zonefile-resolver', 'ZonefileResolver.luc'), ('executor-dao', 'ExecutorDao.luc'),
    ('zest-dao-multisig', 'DaoMultisig.luc'), ('zest-dao-executor', 'DaoExecutor.luc'),
    ('zest-dao-treasury', 'DaoTreasury.luc'),
]
def code_lines(text, comment):
    return sum(1 for l in text.splitlines() if l.strip() and not l.strip().startswith(comment))
rows, detail = [], {}
for name, luc in CORPUS:
    clar = open(os.path.join(here, name, 'original.clar')).read()
    src = open(os.path.join(here, name, luc)).read()
    code = '\n'.join(l.split('//')[0] if '"' not in l else l for l in src.splitlines() if not l.strip().startswith('//'))
    # clarity::`exact-name` or clarity::plain_name (Lucid name, counted under its Clarity name)
    kebab = lambda n: re.sub(r'(?<=[a-z0-9])([A-Z])', r'-\1', n).replace('_', '-').lower()
    qualified = [exact or kebab(plain) for exact, plain in re.findall(r'clarity::(?:`([^`]+)`|([A-Za-z_][A-Za-z0-9_]*))', code)]
    blocks = [m.end() for m in re.finditer(r'clarity<', code)]
    heads = []
    for m in re.finditer(r'clarity<[^{]*\{\s*\(([^\s()]+)', code): heads.append(m.group(1))
    # Clarity forms used in the blocks (all of them, not only the head)
    inner = []
    for m in re.finditer(r'clarity<[^{]*\{', code):
        depth, i = 1, m.end()
        while depth:
            depth += {'{': 1, '}': -1}.get(code[i], 0); i += 1
        inner += re.findall(r'\(([a-z][a-z0-9\-!?]*)', code[m.end():i])
    stripped = re.sub(r'clarity::`[^`]+`', '', code)
    ticks = re.findall(r'`([^`]+)`', stripped)
    fns_clar = len(re.findall(r'\(define-(?:public|private|read-only)\s', clar))
    fn_spans = [(m.start(), m.group(1)) for m in re.finditer(r'(?:public|private|readonly) fn\s+`?([A-Za-z0-9_\-]+)', code)]
    with_block = 0
    for i, (start, _) in enumerate(fn_spans):
        end = fn_spans[i + 1][0] if i + 1 < len(fn_spans) else len(code)
        with_block += 'clarity<' in code[start:end]
    rows.append((name, len(clar.splitlines()), code_lines(clar, ';;'), len(src.splitlines()), code_lines(src, '//'),
                 len(ticks), len(set(ticks)), len(blocks), len(qualified), fns_clar, len(fn_spans), with_block))
    detail[name] = (collections.Counter(qualified), collections.Counter(inner), collections.Counter(ticks))
head = ('contract', 'clar', 'clar code', 'luc', 'luc code', 'backticks', 'distinct names', 'blocks', 'clarity::', 'fn orig', 'fn luc', 'fn with block')
print('| ' + ' | '.join(head) + ' |'); print('|' + '---|' * len(head))
tot = [0] * (len(head) - 1)
for r in rows:
    print('| ' + ' | '.join(str(x) for x in r) + ' |'); tot = [a + b for a, b in zip(tot, r[1:])]
print('| **total** | ' + ' | '.join(str(x) for x in tot) + ' |')
if '--detail' in sys.argv:
    allq, alli = collections.Counter(), collections.Counter()
    for name, (q, i, t) in detail.items():
        print(f'\n## {name}\n clarity:: {dict(q.most_common())}\n forms in blocks {dict(i.most_common())}\n backticks {dict(t.most_common())}')
        allq += q; alli += i
    print('\nTOTAL clarity::', dict(allq.most_common())); print('TOTAL forms in blocks', dict(alli.most_common()))
if '--before' in sys.argv:
    before = {}
    for line in open(sys.argv[sys.argv.index('--before') + 1]):
        cells = [c.strip() for c in line.strip().strip('|').split('|')]
        if len(cells) == len(head) and cells[1].isdigit(): before[cells[0]] = [int(c) for c in cells[1:]]
    cols = [(5, 'backticks'), (6, 'distinct names'), (7, 'blocks'), (8, 'clarity::'), (3, 'luc'), (4, 'luc code'), (11, 'fn with block')]
    print('\n| contract | ' + ' | '.join(n for _, n in cols) + ' |'); print('|' + '---|' * (len(cols) + 1))
    for r in rows + [('**total**', *tot)]:
        b = before[r[0]]
        print(f'| {r[0]} | ' + ' | '.join(f'{b[i - 1]} → {r[i]}' for i, _ in cols) + ' |')
