"""Run standalone acceptance gates; requires the test Python with RDFLib installed."""
from pathlib import Path
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def run(command, env=None):
    print('+ ' + ' '.join(map(str, command)), flush=True)
    subprocess.run(command, cwd=ROOT, env=env, check=True)


def main():
    for command in [
        ['cargo', 'build', '--locked'],
        ['cargo', 'test', '--locked'],
        ['cargo', 'fmt', '--check'],
        ['cargo', 'clippy', '--locked', '--all-targets', '--', '-D', 'warnings'],
        ['cargo', 'build', '--release', '--locked'],
    ]:
        run(command)
    suites = ['cli_graphs.py', 'lexical_cli.py', 'directory_cli.py', 'acceptance_cli.py', 'decoder_matrix.py', 'broad_graphs.py']
    for profile in ['debug', 'release']:
        env = os.environ.copy()
        env['TRLS_BIN'] = str(ROOT / 'target' / profile / 'trls')
        print(f'ACTUAL CLI PROFILE: {profile}; TRLS_BIN={env["TRLS_BIN"]}', flush=True)
        for suite in suites:
            run([sys.executable, 'tests/' + suite], env)
    run([sys.executable, 'tests/verify_provenance.py'])
    run(['git', 'diff', '--check'])
    print('PASS: all standalone acceptance verification commands', flush=True)


if __name__ == '__main__':
    main()
