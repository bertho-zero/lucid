"""Mutations: the type checker refuses nothing that Clarinet accepts.

Each trial takes a valid Lucid contract of the repository, makes a random change to it (`u`
suffix removed or added, literal made negative or too large for an int, annotation removed, ok
changed into err, type of a parameter, arguments swapped, `?` removed, function given to map,
filter or fold, sequence, initial value, bound of as_max_len, index between brackets, exit value
of `?? return` that is no longer inert; since v0.11, assigned map entry, compound assignment,
base and fields of a spread, supply cap of a token, function made readonly, guard inserted in a
statement block, return changed into an if whose two branches return, pattern of if let, else
removed, match branch changed; since v0.12, family, height and property of a block read, type to
decode, value encoded, bound of an encoding, private function made readonly, contract imported by
name called through a constant, and the same mutations through type aliases (step 12e); since
v0.14, base and fields of a spread written last, the hashes, conversions, integers and principals
written as value methods and `r.ok()` / `r.err()`, the bitwise operators, `**` and their
compound assignments, the members of the roots of the signatures, of Bitcoin and of principals…) and compares two verdicts: the one of the type checker alone,
and the one of Clarinet, with the type checker silent (LUCID_TYPER=off). A program that the type
checker refuses and Clarinet accepts is a false positive: the script shows it and exits with an
error. A mutation that the compiler refuses for its syntax, its imports or its form, by a stage
that reports before the type checker, is counted apart, "refused for their form": it says
nothing of the type checker. The stage is the `origin` of the diagnostic, in its JSON form
(`--message-format json`, since v0.13): `types` for the type checker, `syntax`, `imports`,
`names` (v0.14) or `lowering` for a refusal for the form.

The sources write their literals without suffix: each mutation moves what the inference must
decide (a literal that becomes a uint through its context, or stays an int). One trial in four
first removes all the remaining `u` suffixes, or puts them all back, before the mutation: the
type checker is also tested on the two extreme spellings of the same program.

    python3 tests/typing/mutations.py [TRIALS] [SEED] [-v] [--only=TEXT]

By default 300 trials, seed 1. -v lists the errors that only Clarinet saw. --only=TEXT keeps
only the sources whose path contains TEXT (--only=List for the lists). Outside of `npm test`
(about twenty seconds): npm run test:mutations --prefix tests.
"""
import atexit
import concurrent.futures
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
L = os.environ.get('LUCIDC', str(ROOT / 'target/release/lucidc'))
C = str(ROOT / 'corpus')
T = str(ROOT / 'tests')
SRC = [
    (T + '/typing/valid/Undetermined.luc', []),
    (T + '/typing/valid/Lengths.luc', []),
    (T + '/typing/valid/Operations.luc', []),
    (T + '/typing/valid/Traits.luc', []),
    (T + '/typing/valid/Calls.luc', ['--dep', 'ledger=' + T + '/typing/valid/ledger.clar']),
    (T + '/typing/valid/Literals.luc', ['--dep', 'ledger=' + T + '/typing/valid/ledger.clar']),
    (T + '/typing/valid/ListTypes.luc', []),
    (T + '/typing/valid/StorageTypes.luc', []),
    (T + '/typing/valid/Encoding.luc', ['--dep', 'ledger=' + T + '/typing/valid/ledger.clar']),
    (T + '/typing/valid/Effects.luc', ['--dep', 'ledger=' + T + '/typing/valid/ledger.clar']),
    (T + '/typing/valid/Imports.luc', ['--dep', 'ledger=' + T + '/typing/valid/ledger.clar']),
    (T + '/typing/valid/Aliases.luc', []),
    (T + '/blocks/Blocks.luc', []),
    (T + '/lists/Lists.luc', []),
    (T + '/natives/Natives.luc', []),
    (T + '/storage/Storage.luc', []),
    (T + '/control/Control.luc', []),
    (T + '/flow/Flow.luc', []),
    (T + '/assets/Assets.luc', ['--dep', 'taker=' + T + '/assets/taker.clar']),
    (C + '/stx-defi/StxDefi.luc', ['--contract-name', 'stx-defi']),
    (C + '/send-many/SendMany.luc', ['--contract-name', 'send-many']),
    (C + '/megapont-nft/MegapontApeClub.luc', ['--contract-name', 'megapont-ape-club-nft',
        '--dep', 'nft-trait=' + C + '/deps/nft-trait.clar', '--dep', 'commission-trait=' + C + '/deps/commission-trait.clar']),
    (C + '/executor-dao/ExecutorDao.luc', ['--contract-name', 'executor-dao',
        '--dep', 'proposal-trait=' + C + '/deps/proposal-trait.clar', '--dep', 'extension-trait=' + C + '/deps/extension-trait.clar']),
    (C + '/zest-dao-multisig/DaoMultisig.luc', ['--contract-name', 'dao-multisig',
        '--dep', 'dao-traits=' + C + '/deps/dao-traits.clar', '--dep', 'dao-executor=' + C + '/zest-dao-executor/original.clar']),
    (C + '/zest-dao-treasury/DaoTreasury.luc', ['--contract-name', 'dao-treasury',
        '--dep', 'ft-trait=' + C + '/deps/ft-trait.clar', '--dep', 'wstx=' + C + '/deps/wstx.clar']),
]
# Pattern to find in the source, text that replaces it.
# An integer literal without suffix, outside type bounds (`List<uint, 3>`) and outside names.
PLAIN = r'(?<![\w.<-])(\d+)\b(?!u|\w|>)'
MUT = [
 (r'\b(\d+)u\b', lambda m: m.group(1)),
 (PLAIN, lambda m: m.group(1)+'u'),
 # Literals without suffix: negative, out of the bound of an int, moved into an expression.
 (PLAIN, lambda m: '-'+m.group(1)), (PLAIN, lambda m: '-1'),
 (PLAIN, lambda m: '170141183460469231731687303715884105728'),
 (PLAIN, lambda m: f'({m.group(1)} + 1)'), (PLAIN, lambda m: f'({m.group(1)} - 1u)'),
 (PLAIN, lambda m: f'(if true {{ {m.group(1)} }} else {{ 0 }})'),
 # `??` on a value that is always none, with a default that has an effect (arithmetic): the
 # `match` remains, which Clarinet refuses too. An inert default gives `default-to` since v0.13,
 # which Clarity accepts: the type checker refuses it all the same, a rule of Lucid.
 (PLAIN, lambda m: f'(none ?? ({m.group(1)} + 0))'), (PLAIN, lambda m: f'some({m.group(1)})'),
 (PLAIN, lambda m: 'true'), (PLAIN, lambda m: 'none'), (PLAIN, lambda m: '"a"'),
 (r'\berr\((\d+)\)', lambda m: f'err(-{m.group(1)})'), (r'\berr\((\d+)\)', lambda m: m.group(1)),
 # What fixes or frees the type of a literal: annotations, declared types.
 (r'\b(let|const) (\w+): [^=;]+ = ', lambda m: f'{m.group(1)} {m.group(2)} = '),
 (r'\blet (\w+) = ', lambda m: f'let {m.group(1)}: int = '), (r'\blet (\w+) = ', lambda m: f'let {m.group(1)}: uint = '),
 (r'\bconst (\w+) = ', lambda m: f'const {m.group(1)}: int = '), (r'\bconst (\w+) = ', lambda m: f'const {m.group(1)}: uint = '),
 (r': int\b(?!\?)', lambda m: ': uint'), (r'<uint, ', lambda m: '<int, '), (r', uint>', lambda m: ', int>'),
 (r'\bok\(', lambda m: 'err('), (r'\berr\(', lambda m: 'ok('),
 (r'\bok\(', lambda m: 'some('), (r'\bsome\(', lambda m: 'ok('), (r'\bsome\(', lambda m: '('),
 (r'\)\?(?=[;\s)])', lambda m: ')'), (r'\)!', lambda m: ')'), (r'\]!', lambda m: ']'),
 (r'\btrue\b', lambda m: '1u'), (r'\bnone\b', lambda m: '0u'), (r'\bfalse\b', lambda m: 'none'),
 (r'\b0u\b', lambda m: 'none'), (r'\b1u\b', lambda m: 'true'), (r'\b1u\b', lambda m: '"a"'), (r'\b1u\b', lambda m: 'some(1u)'),
 (r': uint\b(?!\?)', lambda m: ': int'), (r': uint\b(?!\?)', lambda m: ': bool'), (r': uint\b(?!\?)', lambda m: ': uint?'),
 (r'uint\?', lambda m: 'uint'), (r'principal\?', lambda m: 'principal'),
 (r'(Ascii|Buff|Utf8)<(\d+)>', lambda m: f'{m.group(1)}<{max(0,int(m.group(2))-1)}>'),
 (r'(Ascii|Buff|Utf8)<(\d+)>', lambda m: f'{m.group(1)}<1>'),
 (r', (\d+)>', lambda m: f', {max(0,int(m.group(1))-1)}>'),
 (r'Result<bool, uint>', lambda m: 'Result<uint, uint>'), (r'Result<uint, uint>', lambda m: 'Result<uint, bool>'),
 (r'Result<(\w+), uint>', lambda m: m.group(1)), (r'Result<(\w+), uint>', lambda m: m.group(1)+'?'),
 (r'\((\w+(?:\.\w+)?), (\w+(?:\.\w+)?)\)', lambda m: f'({m.group(2)}, {m.group(1)})'),
 (r'\((\w+(?:\.\w+)?), (\w+(?:\.\w+)?), ', lambda m: f'({m.group(2)}, {m.group(1)}, '),
 (r' == ', lambda m: ' + '), (r' && ', lambda m: ' + '), (r' > ', lambda m: ' && '), (r' \+ ', lambda m: ' == '), (r' >= ', lambda m: ' ?? '),
 (r' \?\? (?!return)[^;,)}]+', lambda m: ''), (r' \?\? return [^;]+', lambda m: ''),
 # Exit value of `?? return` that is no longer inert: lowered with asserts! (v0.10.1).
 (r' \?\? return (\w+(?:\([\w ]*\))?)(?![\w(?!.\[])', lambda m: f' ?? return (if true {{ {m.group(1)} }} else {{ {m.group(1)} }})'),
 (r'\.len\(\)', lambda m: '.is_some()'), (r'\.is_some\(\)', lambda m: '.is_ok()'), (r'\.is_none\(\)', lambda m: '.len()'), (r'\.is_ok\(\)', lambda m: '.is_none()'),
 (r'\btx\.sender\b', lambda m: 'block.height'), (r'\bblock\.height\b', lambda m: 'tx.sender'), (r'contract\.caller', lambda m: 'tx.sponsor'),
 (r'\.amount\b', lambda m: '.amout'), (r'require\(', lambda m: 'require(!'),
 (r'return ([^;]+);', lambda m: f'return some({m.group(1)});'), (r'return ([^;]+);', lambda m: f'return ok({m.group(1)});'), (r'return ok\(([^;]+)\);', lambda m: f'return {m.group(1)};'),
 (r'\[\]', lambda m: '[1u]'), (r'\[\]', lambda m: 'none'), (r'= \[', lambda m: '= [true, '),
 (r'\.append\(', lambda m: '.concat('), (r'\.concat\(', lambda m: '.append('), (r'\.element_at\(', lambda m: '.index_of('),
 (r'\.set\(', lambda m: '.delete('), (r'\.mint\(', lambda m: '.burn('), (r'\.balance_of\(', lambda m: '.owner_of('),
 (r'if ([a-z]\w*) \{', lambda m: f'if {m.group(1)}.is_some() {{'), (r'match (\w+) \{', lambda m: f'match some({m.group(1)}) {{'),
 (r'-(\d)', lambda m: m.group(1)), (r'(\w+) \* ', lambda m: f'-{m.group(1)} * '),
 # Lists: applied function, method, sequence, initial value, bound, index.
 (r'\.(map|filter|fold)\((\w+)', lambda m: f'.{m.group(1)}(double'), (r'\.(map|filter|fold)\(clarity::[\w`+*/<>=-]+', lambda m: f'.{m.group(1)}(double'),
 (r'\.(map|filter|fold)\((\w+)', lambda m: f'.{m.group(1)}(clarity::`+`'), (r'\.(map|filter|fold)\((\w+)', lambda m: f'.{m.group(1)}(clarity::not'),
 (r'\.(map|filter|fold)\((\w+)', lambda m: f'.{m.group(1)}(clarity::to_int'), (r'\.(map|filter|fold)\((\w+)', lambda m: f'.{m.group(1)}(clarity::`>`'),
 (r'clarity::`\+`', lambda m: 'clarity::`-`'), (r'clarity::`[+*-]`', lambda m: 'clarity::and'), (r'clarity::and', lambda m: 'clarity::`+`'),
 (r'clarity::to_int', lambda m: 'clarity::to_uint'), (r'clarity::(and|or|not)', lambda m: 'clarity::sha256'),
 (r'\.map\(', lambda m: '.filter('), (r'\.filter\(', lambda m: '.map('), (r'\.fold\((\w+), ', lambda m: f'.map({m.group(1)}, '),
 (r'\.map\((\w+)\)', lambda m: f'.fold({m.group(1)}, 0)'), (r'\.map\((\w+)\)', lambda m: f'.map({m.group(1)}, xs)'), (r'\.map\((\w+), [^)]+\)', lambda m: f'.map({m.group(1)})'),
 (r'\.fold\(([\w:`+*-]+), [^)]+\)', lambda m: f'.fold({m.group(1)}, 0)'), (r'\.fold\(([\w:`+*-]+), [^)]+\)', lambda m: f'.fold({m.group(1)}, [])'),
 (r'\.fold\(([\w:`+*-]+), [^)]+\)', lambda m: f'.fold({m.group(1)}, none)'), (r'\.fold\(([\w:`+*-]+), [^)]+\)', lambda m: f'.fold({m.group(1)}, ok(true))'),
 (r'(\w+)\.(map|filter|fold)\(', lambda m: f'[].{m.group(2)}('), (r'(\w+)\.(map|filter|fold)\(', lambda m: f'[1, 2].{m.group(2)}('),
 (r'(\w+)\.(map|filter|fold)\(', lambda m: f'"ab".{m.group(2)}('), (r'(\w+)\.(map|filter|fold)\(', lambda m: f'0x0102.{m.group(2)}('),
 (r'\.as_max_len\((\d+)u?\)', lambda m: f'.as_max_len({int(m.group(1)) + 1})'), (r'\.as_max_len\((\d+)u?\)', lambda m: f'.as_max_len({max(0, int(m.group(1)) - 1)})'),
 (r'\.as_max_len\(\d+u?\)', lambda m: ''), (r'\.as_max_len\(\d+u?\)(!| \?\? [^;]+)', lambda m: ''), (r'\.as_max_len\(\d+u?\)!', lambda m: m.group(0)[:-1]),
 (r'\.append\(([^()]+)\)', lambda m: f'.append({m.group(1)}).as_max_len(3)!'), (r'\.append\(([^()]+)\)', lambda m: f'.append({m.group(1)}).as_max_len(3)'),
 (r'\b(\w+)\[(\w+)\]', lambda m: f'{m.group(1)}.element_at({m.group(2)})'), (r'\b(\w+)\[(\w+)\]', lambda m: f'{m.group(1)}[{m.group(2)}]!'),
 (r'\b(\w+)\[(\w+)\]', lambda m: f'{m.group(1)}[-1]'), (r'\b(\w+)\[(\w+)\]', lambda m: f'{m.group(1)}[true]'), (r'\b(\w+)\[(\w+)\]', lambda m: f'{m.group(1)}[{m.group(2)}][0]'),
 (r'\b(\w+)\[(\w+)\]', lambda m: f'[1, 2][{m.group(2)}]'), (r'\b(\w+)\[(\w+)\]', lambda m: f'{m.group(1)}.len()[{m.group(2)}]'),
 (r'\.element_at\((\w+)\)', lambda m: f'[{m.group(1)}]'), (r'\.slice\(', lambda m: '.replace_at('), (r'\.replace_at\(', lambda m: '.slice('),
 (r'\.len\(\)', lambda m: '[0]'), (r'List<(\w+), (\d+)>', lambda m: f'List<{m.group(1)}, {int(m.group(2)) + 1}>'), (r'List<(\w+), (\d+)>(?!\?)', lambda m: m.group(0) + '?'),
 # Value methods of v0.14 (group B): the method, its receiver, `r.ok()` and `r.err()`.
 (r'\.sha256\(\)', lambda m: '.hash160()'), (r'\.hash160\(\)', lambda m: '.sha512()'), (r'\.sha512_256\(\)', lambda m: '.keccak256()'),
 (r'\.to_int\(\)', lambda m: '.to_uint()'), (r'\.to_uint\(\)', lambda m: '.to_int()'), (r'\.to_uint_le\(\)', lambda m: '.to_int_le()'),
 (r'\.to_int_be\(\)', lambda m: '.to_uint_be()'), (r'\.to_ascii\(\)', lambda m: '.to_utf8()'), (r'\.to_utf8\(\)', lambda m: '.to_ascii()'),
 (r'\.parse_int\(\)', lambda m: '.parse_uint()'), (r'\.parse_uint\(\)', lambda m: '.to_uint()'), (r'\.sqrt\(\)', lambda m: '.log2()'),
 (r'\.is_standard\(\)', lambda m: '.destruct()'), (r'\.destruct\(\)', lambda m: '.is_standard()'),
 (r'(\w+)\.(sha256|hash160|to_ascii|to_int|sqrt|is_standard|parse_int)\(\)', lambda m: f'"ab".{m.group(2)}()'),
 (r'(\w+)\.(sha256|to_uint_le|to_ascii|to_uint|log2|destruct|parse_uint)\(\)', lambda m: f'tx.sender.{m.group(2)}()'),
 (r'(\w+)\.(sha256|to_uint_le|to_ascii|to_utf8|sqrt|to_int)\(\)', lambda m: f'0x0102.{m.group(2)}()'),
 (r'(\w+)\.(to_ascii|to_utf8|sqrt|to_uint|sha512)\(\)', lambda m: f'-1.{m.group(2)}()'),
 (r'\.ok\(\)', lambda m: '.err()'), (r'\.err\(\)', lambda m: '.ok()'), (r'\.err\(\)!', lambda m: '.err()'), (r'\.err\(\)!', lambda m: '!'),
 (r'\.err\(\) \?\? return', lambda m: ' ?? return'), (r'\.(ok|err)\(\) \?\? (\w+)', lambda m: f'.{m.group(1)}() ?? none'),
 (r'(\w+\(\w*\))\.(ok|err)\(\)', lambda m: f'ok({m.group(1)}).{m.group(2)}()'), (r'(\w+\(\w*\))\.(ok|err)\(\)', lambda m: f'some({m.group(1)}).{m.group(2)}()'),
 # Bitwise operators and `**` (v0.14): the operator, its operands, the amount of a shift, the
 # exponent, the compound assignments; and an operator where arithmetic stood.
 (r'(?<![&])&(?![&=])', lambda m: '|'), (r'(?<![|])\|(?![|=])', lambda m: '^'), (r'\^(?!=)', lambda m: '&'),
 (r'<<(?!=)', lambda m: '>>'), (r'>>(?!=)', lambda m: '<<'), (r'\*\*', lambda m: '*'), (r'~', lambda m: ''), (r'~(\w+)', lambda m: f'!{m.group(1)}'),
 (r'(<<|>>) (\w+)', lambda m: f'{m.group(1)} -1'), (r'(<<|>>) (\w+)', lambda m: f'{m.group(1)} 130'), (r'(<<|>>) (\w+)', lambda m: f'{m.group(1)} -{m.group(2)}'),
 (r'\*\* (\w+)', lambda m: '** -1'), (r'\*\* (\w+)', lambda m: '** 200'), (r'(\w+) \*\* ', lambda m: f'-{m.group(1)} ** '),
 (r'(\w+) (&|\||\^) ', lambda m: f'{m.group(1)} {m.group(2)} true {m.group(2)} '), (r'(\w+) (&|\||\^) ', lambda m: f'{m.group(1)} {m.group(2)} -1 {m.group(2)} '),
 (r' ([&|^]|<<|>>)= ', lambda m: ' += '), (r' \+= ', lambda m: ' |= '), (r' -= ', lambda m: ' <<= '), (r' [|&^]= (\w+)', lambda m: f' <<= -{m.group(1)}'),
 (r' \+ ', lambda m: ' | '), (r' - ', lambda m: ' ^ '), (r' \* ', lambda m: ' ** '), (r' && ', lambda m: ' & '), (r' \|\| ', lambda m: ' | '),
 # The roots of v0.14: a member for another, its arguments swapped or of another type.
 (r'secp256k1\.verify', lambda m: 'secp256r1.verify'), (r'secp256r1\.verify', lambda m: 'ed25519.verify'), (r'ed25519\.verify', lambda m: 'secp256k1.verify'),
 (r'secp256k1\.recover', lambda m: 'secp256k1.verify'), (r'secp256k1\.decompress', lambda m: 'principal.of'), (r'principal\.of', lambda m: 'secp256k1.decompress'),
 (r'contract\.hash\((\w+)\)', lambda m: 'contract.hash(1u)'), (r'bitcoin\.tx_output\((\w+), (\w+)\)', lambda m: f'bitcoin.tx_output({m.group(2)}, {m.group(1)})'),
 (r'principal\.construct\((\w+), (\w+)', lambda m: f'principal.construct({m.group(2)}, {m.group(1)}'), (r'verify_merkle_proof\((\w+), ', lambda m: 'verify_merkle_proof(0x00, '),
 (r'bitcoin\.verify_merkle_proof\(', lambda m: 'bitcoin.tx_output('), (r'(secp256k1|secp256r1|ed25519)\.verify\((\w+), ', lambda m: f'{m.group(1)}.verify(1u, '),
 (r'nft\((\w+), \[(\d+)u', lambda m: f'nft({m.group(1)}, [{m.group(2)}'),
 # Storage (v0.11): map entry, compound assignment, spread, supply cap of a token.
 (r'(\w+)\[([^\]]+)\] = ', lambda m: f'{m.group(1)}[{m.group(2)}] += '),
 (r'(\w+)\[([^\]]+)\] = ([^;]+);', lambda m: f'{m.group(1)}[{m.group(2)}] = some({m.group(3)});'),
 (r'(\w+)\[([^\]]+)\] = ([^;]+);', lambda m: f'{m.group(1)}[{m.group(2)}] = none;'),
 (r'(\w+)\[([^\]]+)\] = ([^;]+);', lambda m: f'{m.group(1)}[{m.group(3)}] = {m.group(2)};'),
 (r'(\w+)\[([^\]]+)\] = ([^;]+);', lambda m: f'{m.group(1)}.set({m.group(2)}, {m.group(3)});'),
 (r'(\w+)\.set\(([^,]+), ([^;]+)\);', lambda m: f'{m.group(1)}[{m.group(2)}] = {m.group(3)};'),
 (r'\.insert\(', lambda m: '.set('), (r'\.set\(', lambda m: '.insert('),
 (r' ([-+*/%])= ', lambda m: ' = '), (r' \+= ', lambda m: ' -= '), (r' -= ', lambda m: ' *= '), (r' [*/%]= ', lambda m: ' += '),
 (r'(\w+) ([-+*/%])= ', lambda m: f'{m.group(1)} {m.group(2)}= -'), (r'(\w+) ([-+*/%])= ', lambda m: f'{m.group(1)} = {m.group(1)} {m.group(2)} '),
 (r'\{ \.\.\.([\w.]+), ', lambda m: f'{{ ...some({m.group(1)}), '), (r'\{ \.\.\.([\w.]+), ', lambda m: '{ '),
 (r'\{ \.\.\.([\w.]+), (\w+):', lambda m: f'{{ ...{m.group(1)}, {m.group(2)}x:'),
 (r'\{ \.\.\.([\w.]+), (\w+): ([^,}]+)', lambda m: f'{{ ...{m.group(1)}, {m.group(2)}: -{m.group(3)}'),
 (r'\{ \.\.\.([\w.]+), (\w+): ([^,}]+)', lambda m: f'{{ ...{m.group(1)}, {m.group(2)}: true'),
 (r'\{ \.\.\.([\w.]+), ', lambda m: '{ ...[1, 2], '), (r'\{ \.\.\.([\w.]+), ', lambda m: f'{{ ...{{ seen: true }}, '),
 # The spread written last (v0.14): its base, and a field written before it, which the base
 # replaces or not.
 (r', \.\.\.([\w.]+) \}', lambda m: f', ...some({m.group(1)}) }}'), (r', \.\.\.([\w.]+) \}', lambda m: ' }'),
 (r', \.\.\.([\w.]+) \}', lambda m: ', ...[1, 2] }'), (r', \.\.\.([\w.]+) \}', lambda m: ', ...{ seen: true } }'),
 (r'(\w+): ([^,{}]+), \.\.\.', lambda m: f'{m.group(1)}: -{m.group(2)}, ...'),
 (r'(\w+): ([^,{}]+), \.\.\.', lambda m: f'{m.group(1)}: true, ...'),
 (r'(\w+): ([^,{}]+), \.\.\.', lambda m: f'{m.group(1)}x: {m.group(2)}, ...'),
 (r'max_supply: ([^)]+)\)', lambda m: 'max_supply: -1)'), (r'max_supply: ([^)]+)\)', lambda m: 'max_supply: true)'),
 (r'max_supply: ([^)]+)\)', lambda m: f'max_supply: {m.group(1)}u)'),
 (r'\bpublic fn (\w+)\(', lambda m: f'readonly fn {m.group(1)}('),
 # Effects (v0.12, 12c): a private function made readonly, which may write or call one that does.
 (r'\bprivate fn (\w+)\(', lambda m: f'readonly fn {m.group(1)}('),
 # Control flow (v0.11, 11c): guard inserted in a statement block (exit of one type or another),
 # return changed into a statement whose two branches return, pattern of if let, else removed,
 # match branch.
 (r'(\n\s*)(\w+) ([-+]?=) ', lambda m: f'{m.group(1)}if true {{ return ok(0); }}{m.group(1)}{m.group(2)} {m.group(3)} '),
 (r'(\n\s*)(\w+) ([-+]?=) ', lambda m: f'{m.group(1)}if false {{ print(1); return err(2); }}{m.group(1)}{m.group(2)} {m.group(3)} '),
 (r'(\n\s*)(\w+) ([-+]?=) ', lambda m: f'{m.group(1)}if true {{ return 0; }}{m.group(1)}{m.group(2)} {m.group(3)} '),
 (r'(\n\s*)(\w+) ([-+]?=) ', lambda m: f'{m.group(1)}if true {{ return none; }}{m.group(1)}{m.group(2)} {m.group(3)} '),
 (r'(\n\s*)return ([^;]+);', lambda m: f'{m.group(1)}if true {{ return {m.group(2)}; }} else {{ return {m.group(2)}; }}'),
 (r'(\n\s*)return ([^;]+);', lambda m: f'{m.group(1)}if let some(_) = none {{ return {m.group(2)}; }} else {{ return {m.group(2)}; }}'),
 (r'if let some\(', lambda m: 'if let ok('), (r'if let ok\(', lambda m: 'if let some('), (r'if let ok\(', lambda m: 'if let err('),
 (r'if let err\(', lambda m: 'if let ok('), (r'\} else \{ [^{}]* \}', lambda m: '}'),
 (r'=> require\(', lambda m: '=> print('), (r'=> require\(([^,]+), ', lambda m: f'=> require({m.group(1)} == 1, '),
 (r'=> (\w+\([^(),]*\)),', lambda m: f'=> return {m.group(1)},'), (r'=> (\w+) = ', lambda m: f'=> return {m.group(1)}; '),
 # Blocks and encoding (v0.12, 12b): family, height, property, decoded type, encoded value, bound.
 (r'block\.info\(', lambda m: 'block.tenure_info('), (r'block\.tenure_info\(', lambda m: 'block.burn_info('),
 (r'block\.burn_info\(', lambda m: 'block.info('),
 (r'block\.(info|tenure_info|burn_info)\(([^()]+)\)', lambda m: f'block.{m.group(1)}(-1)'),
 (r'block\.(info|tenure_info|burn_info)\(([^()]+)\)', lambda m: f'block.{m.group(1)}("a")'),
 (r'block\.(info|tenure_info|burn_info)\(([^()]+)\)', lambda m: f'block.{m.group(1)}({m.group(2)} - 1)'),
 (r'block\.(info|tenure_info|burn_info)\(([^()]+)\)', lambda m: f'block.{m.group(1)}(some({m.group(2)}))'),
 (r'\)\.time\b', lambda m: ').vrf_seed'), (r'\)\.vrf_seed\b', lambda m: ').time'), (r'\)\.header_hash\b', lambda m: ').pox_addrs'),
 (r'\)\.miner_address\b', lambda m: ').block_reward'), (r'\.pox_addrs\b', lambda m: '.pox_addrs.payout'),
 (r'from_consensus_buff<([^()]+)>\(', lambda m: 'from_consensus_buff<uint>('),
 (r'from_consensus_buff<([^()]+)>\(', lambda m: f'from_consensus_buff<{m.group(1)}?>('),
 (r'from_consensus_buff<([^()]+)>\(', lambda m: 'from_consensus_buff<Buff<10>>('),
 (r'from_consensus_buff<([^()]+)>\(([^()]+)\)', lambda m: f'from_consensus_buff<{m.group(1)}>(1u)'),
 (r'to_consensus_buff\(([^()]+)\)', lambda m: f'to_consensus_buff(some({m.group(1)}))'),
 (r'to_consensus_buff\(([^()]+)\)', lambda m: 'to_consensus_buff([])'),
 (r'to_consensus_buff\(([^()]+)\)', lambda m: f'to_consensus_buff([{m.group(1)}, {m.group(1)}])'),
 (r'Buff<(\d+)>\?', lambda m: f'Buff<{max(0, int(m.group(1)) - 1)}>?'),
 # Imports (v0.12, 12d): a contract imported by name called through a constant instead, and the
 # reverse; a read-only function of another contract replaced by a public one.
 (r'\bledger\.', lambda m: 'LEDGER.'), (r'\bLEDGER\.', lambda m: 'ledger.'), (r'\.balance\(', lambda m: '.price('),
]

numbers = [a for a in sys.argv[1:] if a.isdigit()]
N = int(numbers[0]) if numbers else 300
random.seed(int(numbers[1]) if len(numbers) > 1 else 1)
verbose = '-v' in sys.argv
only = [a.split('=', 1)[1] for a in sys.argv[1:] if a.startswith('--only=')]
if only:
    SRC = [(path, args) for path, args in SRC if any(text in path for text in only)]
    assert SRC, 'no source matches --only'
work = tempfile.mkdtemp(prefix=f'lucid-mutations-{os.getpid()}-')
# Removed however the script ends, a failed assertion included; on a signal, by the next run of a
# suite (tests/temporary.mjs).
atexit.register(shutil.rmtree, work, ignore_errors=True)
jobs = []
for i in range(N):
    path, args = random.choice(SRC)
    text = open(path).read()
    # The same program with every literal unsuffixed, or every inferable one suffixed.
    rewrite = random.random()
    if rewrite < 0.125:
        text = re.sub(r'\b(\d+)u\b', r'\1', text)
    elif rewrite < 0.25:
        text = re.sub(PLAIN, r'\1u', text)
    for _ in range(30):
        pattern, replacement = random.choice(MUT)
        sites = [m for m in re.finditer(pattern, text)
                 if not text[:m.start()].split('\n')[-1].lstrip().startswith('//')]
        if sites:
            m = random.choice(sites)
            mutated = text[:m.start()] + replacement(m) + text[m.end():]
            if mutated != text:
                break
    else:
        continue
    folder = os.path.join(work, str(i))
    os.makedirs(folder)
    file = os.path.join(folder, os.path.basename(path))
    open(file, 'w').write(mutated)
    line = text[:m.start()].count('\n') + 1
    jobs.append((file, args, f'{os.path.basename(path)}:{line} {text[m.start():m.end()]!r} -> {replacement(m)!r}'))


# The stages that report a refusal for the form: they run before the type checker, or report
# before it (the names and the lowering, so that a type error on a misread program does not
# mislead).
FORM = {'syntax', 'imports', 'names', 'lowering'}


def verdict(job):
    file, args, what = job
    absent = os.path.join(work, 'clarinet-absent')
    # Without Clarinet, a program that every stage of the compiler accepts fails on the missing
    # binary only: it reached the validation, and its error comes from the stage `clarinet`.
    env = {k: v for k, v in os.environ.items() if k != 'LUCID_TYPER'}
    run = subprocess.run([L, file, *args, '--clarinet', absent, '-o', file + '.clar',
                          '--message-format', 'json'], capture_output=True, text=True, env=env)
    errors = [d for d in map(json.loads, run.stderr.splitlines()) if d['severity'] == 'error']
    stages = {d['origin'] for d in errors}
    # Fail closed: a refusal, by one stage, that the script knows.
    assert run.returncode != 0 and len(stages) == 1, (what, run.returncode, run.stderr[:300])
    [stage] = stages
    first = errors[0]['rendered'].split('\n')[0]
    if stage == 'clarinet':
        assert absent in errors[0]['message'], (what, first)
        refused = False
    elif stage == 'types':
        refused = True
    else:
        assert stage in FORM, (what, stage, first)
        return what, 'form', first, ''
    oracle = subprocess.run([L, file, *args, '-o', file + '.clar'], capture_output=True, text=True,
                            env={**os.environ, 'LUCID_TYPER': 'off'})
    said = oracle.stderr.split('\n')[0]
    if refused:
        return what, ('type checker' if oracle.returncode != 0 else 'FALSE POSITIVE'), first, said
    return what, ('clarinet only' if oracle.returncode != 0 else 'valid'), first, said


count = Counter()
missed = Counter()
with concurrent.futures.ThreadPoolExecutor(8) as pool:
    for what, kind, first, said in pool.map(verdict, jobs):
        count[kind] += 1
        if kind == 'FALSE POSITIVE':
            print('FALSE POSITIVE', what, '\n    ', first[:300])
        if kind == 'clarinet only':
            message = re.sub(r"^.*?: (generated contract|Lucid annotation): ", '', said)
            missed[re.sub(r"'[^']*'", "'…'", message)[:90]] += 1
            if verbose:
                print('  seen by Clarinet only:', what, '\n     ', said[:260])
shutil.rmtree(work)
print(f"mutations: {len(jobs)} trials · {count['type checker']} refused by the type checker and by Clarinet · "
      f"{count['clarinet only']} refused by Clarinet only · {count['valid']} still valid · "
      f"{count['form']} refused for their form · {count['FALSE POSITIVE']} false positive(s)")
for message, times in missed.most_common(10):
    print(f'   Clarinet only, {times} times: {message}')
sys.exit(1 if count['FALSE POSITIVE'] else 0)
