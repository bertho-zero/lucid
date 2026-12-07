"""Replays the registry and the Clarity oracles with Python 3 and Clarinet 4.2.0."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
SCENARIOS = [
    ('(contract-call? .token count tx-sender)', 'u0'),
    ('(contract-call? .token mint tx-sender u0)', '(err u101)'),
    ('(contract-call? .token balance tx-sender)', 'u0'),
    ('(contract-call? .token mint tx-sender u12)', '(ok true)'),
    ('(contract-call? .token balance tx-sender)', 'u12'),
    ('(contract-call? .token count tx-sender)', 'u1'),
    ('(contract-call? .caller forward)', '(err u100)'),
    ('(contract-call? .token mint tx-sender u3)', '(ok true)'),
    ('(contract-call? .token count tx-sender)', 'u2'),
    ('(contract-call? .token balance tx-sender)', 'u15'),
    ('(contract-call? .fallback pick (some u2))', '(ok u2)'),
    ('(contract-call? .fallback seen)', 'u0'),
    ('(contract-call? .fallback pick none)', '(ok u9)'),
    ('(contract-call? .fallback seen)', 'u1'),
    ('(contract-call? .fallback remember (err u45))', '(err u45)'),
    ('(contract-call? .fallback seen)', 'u1'),
    ('(contract-call? .fallback remember (ok u7))', '(ok u7)'),
    ('(contract-call? .fallback seen)', 'u2'),
    ('(contract-call? .fallback cancel)', '(err u900)'),
    ('(contract-call? .fallback seen)', 'u2'),
]
REJECTIONS = {
    'readonly-write': ('(define-data-var x uint u0) (define-read-only (f) (var-set x u1))', 'read-only'),
    'unchecked': ('(define-public (f) (begin (err u2) (ok true)))', 'response'),
    'mixed-numbers': ('(define-read-only (f) (+ u1 1))', 'type'),
    'old-keyword': ('(define-read-only (f) block-height)', 'block-height'),
}
CALLER = '(define-public (forward) (contract-call? .token mint tx-sender u5))\n'


def required(ok, message):
    if not ok:
        raise RuntimeError(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--clarinet', default='clarinet')
    args = parser.parse_args()
    binary = shutil.which(args.clarinet)
    required(binary, 'Clarinet not found')
    binary = str(Path(binary).resolve())

    def run(*cmd, cwd=None, check=True):
        return subprocess.run([binary, *cmd], cwd=cwd, text=True, capture_output=True, check=check)

    version = run('--version').stdout.strip()
    required(version == 'clarinet 4.2.0', 'Expected reference version: clarinet 4.2.0. Got: '+version)
    entries = json.loads((ROOT / 'src' / 'primitives.json').read_text())['entries']
    required(len(entries) == len({row['clarity_name'] for row in entries}), 'Duplicate entry')
    for number in range(1, 8):
        listing = run('docs', '-c', str(number)).stdout.split('## Functions\n',1)[1]
        oracle = {line.split()[0] for line in listing.splitlines() if line and not line.startswith('#')}
        names = {r['clarity_name'] for r in entries if r['introduced_in'] <= number and
                 (r['removed_in'] is None or number < r['removed_in'])}
        required(oracle == names, f'Clarity {number}: {sorted(oracle ^ names)}')
        print(f'Clarity {number} · {len(names)} entries')

    with tempfile.TemporaryDirectory() as temp:
        run('new', 'simnet', cwd=temp)
        project = Path(temp, 'simnet')
        manifest = project / 'Clarinet.toml'
        initial = manifest.read_text()
        contracts = project / 'contracts'
        for name in ('token','fallback'):
            shutil.copyfile(ROOT / 'examples' / f'{name}.clar', contracts / f'{name}.clar')
        (contracts / 'caller.clar').write_text(CALLER)
        # The oracles run on the only target of Lucid: Clarity 7 at epoch 4.1.
        for epoch, number in [('4.1',7)]:
            def activate(names):
                manifest.write_text(initial + ''.join(
                    f'\n[contracts.{n}]\npath = "contracts/{n}.clar"\nepoch = "{epoch}"\n'
                    for n in names))
            activate(['token','fallback','caller'])
            result = run('check', cwd=project, check=False)
            required(result.returncode == 0, result.stdout+result.stderr)
            # Also checks the actual epoch of the session that will run the contracts.
            cmd = ['console', '-e', '::get_epoch']
            for expr, _ in SCENARIOS:
                cmd.extend(['-e',expr])
            got = run(*cmd,cwd=project).stdout.strip().splitlines()
            expected = [f'Current epoch: {epoch}'] + [s for _,s in SCENARIOS]
            required(got == expected, f'{epoch}\nexpected {expected}\ngot {got}')
            overflow = run('console', '-e','(contract-call? .token mint tx-sender u1000001)', cwd=project, check=False)
            required('SupplyOverflow' in overflow.stderr + overflow.stdout and overflow.returncode != 0, 'Supply cap overflow')
            for label,(source,hint) in REJECTIONS.items():
                activate(['invalid'])
                (contracts / 'invalid.clar').write_text(source)
                rejected = run('check',cwd=project,check=False)
                required(rejected.returncode != 0 and hint in (rejected.stderr+rejected.stdout).lower(),
                         f'Case {label}: '+rejected.stderr+rejected.stdout)
            print(f'Epoch {epoch} · Clarity {number} · {len(SCENARIOS)} results, 1 VM abort, {len(REJECTIONS)} rejections')


if __name__ == '__main__':
    main()
