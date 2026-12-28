"""Shared Windows and Unix publisher. Each phase is an explicit operator action."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

REPO = 'salione898909/syssim'
EXE = Path('target/release') / ('syssim.exe' if os.name == 'nt' else 'syssim')


def output(*cmd):
    return subprocess.check_output(cmd, encoding='utf8').strip()


def run(*cmd):
    subprocess.run(cmd, check=True)


def index_ready():
    path = Path(output('git', 'rev-parse', '--git-path', 'index.lock'))
    if path.exists():
        sys.exit(f'Git index.lock exists at {path}. Check running Git operations before retrying.')


def publish(folder, title):
    index_ready()
    run('git', 'add', '--', folder)
    run('git', 'commit', '-m', title, '--', folder)
    run('git', 'push', 'origin', 'HEAD:main')
    return pushed_head()


def pushed_head():
    sha = output('git', 'rev-parse', 'HEAD')
    if output('git', 'ls-remote', 'origin', 'refs/heads/main').split()[0] != sha:
        sys.exit('Expected this checkout at the published tip of main.')
    return sha


def main():
    p = argparse.ArgumentParser()
    p.add_argument('target', choices=['kutt','go'])
    p.add_argument('--low-rps',default='40,80,120')
    p.add_argument('phase', choices=['lock','score'])
    p.add_argument('url', nargs='?')
    args = p.parse_args()
    index_ready()
    if output('gh','repo','view','--json','nameWithOwner','-q','.nameWithOwner') != REPO:
        sys.exit('Wrong repository')
    if not re.fullmatch(r'(https://github.com/|git@github.com:)'+REPO+r'(\.git)?',
                        output('git','remote','get-url','--push','origin')):
        sys.exit('Unexpected origin push URL')
    run('gh','auth','status')
    run('docker','compose','version')
    subprocess.run(['docker','info'], check=True, stdout=subprocess.DEVNULL)
    if output('git','status','--porcelain'):
        sys.exit('Commit all changes before starting a phase. Preserve existing attempts.')
    head = pushed_head()
    if args.target == 'kutt':
        if not all(os.environ.get(k) for k in ('BENCH_DB_PASSWORD','BENCH_JWT')):
            sys.exit('Use the same terminal and Kutt credentials for lock and score.')
        folder = Path('third-party-bench/evidence-v170')
        cmd = [sys.executable,'third-party-bench/run.py',args.phase]
    else:
        folder = Path('docker-v170-go')
        cmd = [EXE,'docker-audit','--out',folder,'--pool-max','3','--acquire-timeout-ms','23',
               '--redis-timeout-ms','14','--pool-discipline','random','--high-rps','480','--phase',args.phase]
    cmd.extend(['--low-rps',args.low_rps])
    witness = folder/'WITNESS_POST.md'
    if args.phase == 'lock':
        if args.url or folder.exists():
            sys.exit('Lock requires a new directory and no witness URL.')
        runs = json.loads(output('gh','run','list','-R',REPO,'--workflow','ci.yml','--commit',head,
                                 '--branch','main','--event','push','--json','conclusion,databaseId'))
        if not runs or runs[0]['conclusion'] != 'success':
            sys.exit('Wait for a green main CI run before locking.')
        jobs = json.loads(output('gh','run','view',str(runs[0]['databaseId']),'-R',REPO,'--json','jobs'))['jobs']
        for os_name in ('ubuntu-latest','macos-latest','windows-latest'):
            if not any(os_name in j['name'] and j['conclusion']=='success' for j in jobs):
                sys.exit('Missing successful CI job for '+os_name)
        run('cargo','build','--locked','--release','-p','syssim-cli')
        index_ready()
        run(*cmd)
        sha = publish(folder, 'Pre-lock '+args.target+' prediction')
        index_ready()
        run('gh','issue','create','-R',REPO,'--title',f'SysSim 1.7.0 {args.target} prediction lock {sha}',
            '--body-file',witness)
        return 0
    if not re.fullmatch('https://github.com/'+REPO+r'/issues/[1-9][0-9]*',args.url or ''):
        p.error('Specify the public issue URL printed by lock.')
    issue = json.loads(output('gh','issue','view',args.url,'--json','url,body,title,createdAt'))
    commit = output('git','log','-1','--format=%H','--',witness)
    if (issue['url'] != args.url or not commit or commit not in issue['title']
            or issue['body'].replace('\r\n','\n').strip() != witness.read_text(encoding='utf8').strip()):
        sys.exit('Issue and committed witness differ. No traffic started.')
    if output('git','diff','--name-only',commit,head,'--','.',':(exclude)'+folder.as_posix()):
        sys.exit('Code or model inputs changed since lock.')
    print('Public timestamp',issue['createdAt'],flush=True)
    index_ready()
    rc = subprocess.call([*cmd,'--commit-ref',commit,'--witness-url',args.url])
    sha = publish(folder, f'Record {args.target} attempt, exit {rc}')
    last = (folder/'attempt_log.jsonl').read_text(encoding='utf8').splitlines()[-1]
    run('gh','issue','comment',args.url,'--body',f'Result https://github.com/{REPO}/commit/{sha}\n\n{last}')
    return rc


if __name__ == '__main__':
    sys.exit(main())
