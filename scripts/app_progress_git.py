"""Installed Ckourse worker. Sync the progress file, never the database or source tree."""
import argparse
from contextlib import closing
from datetime import datetime
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import sys

# Run via python -I; only load the learning schema shipped beside this worker.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import learning_sync as schema

REL = 'learning/progress.json'
MESSAGE = 'sync: 从 Ckourse 应用同步学习进度'
FIELDS = ('lessons', 'notes', 'activity', 'courseBookmarks')
REMOTE_URLS = {'git@github.com:blackswan-mohu/ckourse.git', 'https://github.com/blackswan-mohu/ckourse.git', 'ssh://git@github.com/blackswan-mohu/ckourse.git'}

def fail(msg):
    raise ValueError(msg)

def index(rows):
    out = {x['lessonKey']: x for x in rows}
    if not all(out) or len(out) != len(rows): fail('课时标识为空或重复；未覆盖现有数据。')
    return out

def validate(remote, local):
    if remote.get('format') != schema.FORMAT or remote.get('version') != schema.VERSION: fail('GitHub 进度包格式不匹配。')
    a,b = index(remote['lessons']), index(local['lessons'])
    if not a or a.keys()!=b.keys() or any((x['courseKey'], x['resourceKey']) != (b[k]['courseKey'], b[k]['resourceKey']) for k,x in a.items()):
        fail('两端课程清单不一致，请先核对课程。未用一端覆盖另一端。')
    return a,b

def note_key(n): return (n.get('lessonKey') or n.get('key'), n.get('content'), n.get('createdAt'))

def merge_upload(remote, local):
    a,b=validate(remote,local)
    for k,x in b.items():
        x['positionSec']=max(x['positionSec'],a[k]['positionSec'])
        for flag in ('completed','favorite'): x[flag]=bool(x[flag] or a[k][flag])
    for field in ('activity','courseBookmarks'): local[field]=sorted(set(remote[field]) | set(local[field]))
    notes={note_key(n):n for n in remote['notes']};notes.update({note_key(n):n for n in local['notes']});local['notes']=list(notes.values())
    return local

def read_snapshot(db):
    with closing(sqlite3.connect(db.as_uri()+'?mode=ro',uri=True,timeout=5)) as con:
        con.row_factory=sqlite3.Row; con.execute('BEGIN'); result=schema.build_payload(con);result['device']='Windows' if os.name=='nt' else 'Mac'; return result

def import_live(db, remote):
    # SQLite backup includes WAL. Do not replace the file or close the user's app.
    backup_dir=db.parent/'progress-backups';backup_dir.mkdir(exist_ok=True)
    name='before-pull-'+datetime.now().strftime('%Y%m%d-%H%M%S-%f')+'.db'
    with closing(sqlite3.connect(db.as_uri()+'?mode=ro',uri=True,timeout=5)) as src, closing(sqlite3.connect(backup_dir/name)) as dst:
        src.backup(dst)
    with closing(sqlite3.connect(db.as_uri()+'?mode=rw',uri=True,timeout=5)) as c, c:
        c.row_factory=sqlite3.Row;c.execute('PRAGMA foreign_keys=ON');c.execute('BEGIN IMMEDIATE')
        a,b=validate(remote,schema.build_payload(c)); lessons={r['lesson_key']:r for r in c.execute('SELECT l.id,l.lesson_key,l.completed,l.last_position,s.course_id FROM lessons l JOIN sections s ON s.id=l.section_id')}; courses={k:i for k,i in c.execute('SELECT course_key,id FROM courses')};now=datetime.now().isoformat(timespec='seconds');updates=0
        for k,r in a.items():
            entry=lessons[k]; lid=entry['id']; pos=max(entry['last_position'] or 0,float(r['positionSec'])); done=int(bool(entry['completed'] or r['completed']))
            if done != entry['completed'] or pos > (entry['last_position'] or 0)+0.005:
                c.execute('UPDATE lessons SET completed=?,last_position=? WHERE id=?',(done,pos,lid));updates+=1
            if r['favorite'] and not b[k]['favorite']: c.execute('INSERT INTO favorites (lesson_id,created_at) VALUES (?,?)',(lid,now))
        for k in remote['courseBookmarks']:
            if k not in courses: fail('进度包有未匹配的课程收藏；已回滚。')
            if not c.execute('SELECT 1 FROM bookmarks WHERE course_id=?',(courses[k],)).fetchone(): c.execute('INSERT INTO bookmarks(course_id,created_at) VALUES (?,?)',(courses[k],now))
        for n in remote['notes']:
            k,content,created=note_key(n)
            if k not in lessons: fail('有笔记未匹配到课时；已回滚。')
            l=lessons[k]
            if not c.execute('SELECT 1 FROM notes WHERE lesson_id=? AND content=? AND created_at=?',(l['id'],content,created)).fetchone(): c.execute('INSERT INTO notes(course_id,lesson_id,lesson_title,content,created_at,updated_at) VALUES (?,?,?,?,?,?)',(l['course_id'],l['id'],n['lessonTitle'],content,created,n.get('updatedAt') or created))
        c.executemany('INSERT OR IGNORE INTO activity_log(date) VALUES (?)',[(x,) for x in remote['activity']]);return updates

def synchronize(repo, db, action, allowed_urls=REMOTE_URLS):
    if action not in ('push','pull') or not db.is_file(): fail('找不到安装版学习库，或操作无效。')
    repo=repo.resolve(strict=True);db=db.resolve(strict=True)
    if not (repo/'.git').exists():fail('请选择现有的 Ckourse Git 仓库目录。')
    git=shutil.which('git') or (r'C:\Program Files\Git\cmd\git.exe' if os.name=='nt' else '/usr/bin/git')
    def g(*args):
        p=subprocess.run([git,'-c','core.filemode=false','-C',str(repo),*args],env={**os.environ,'GIT_TERMINAL_PROMPT':'0','GCM_INTERACTIVE':'Never'},stdin=subprocess.DEVNULL,capture_output=True,timeout=65,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        if p.returncode: raise RuntimeError('Git 操作未完成：'+p.stderr.decode('utf8','replace')[-1000:].strip())
        return p.stdout.decode('utf8').strip()
    if g('branch','--show-current')!='main' or any(g('remote','get-url',*flags,'--all','origin') not in allowed_urls for flags in [(),('--push',)]):fail('同步仅限已配置的 Ckourse 仓库 origin/main；请检查仓库位置。')
    if g('status','--porcelain','--',REL) or g('diff','--cached','--name-only'):fail('本地已有进度文件修改或暂存内容；请先处理，未覆盖或推送。')
    g('fetch','--no-tags','origin','main'); remote=g('rev-parse','FETCH_HEAD'); head=g('rev-parse','HEAD')
    if head!=remote:
        if g('merge-base',head,remote)==head:
            if set(g('diff','--name-only',head,remote).splitlines())-{REL,'subtitles/index.json'}:fail('远端包含项目代码更新。请先更新项目，再同步学习进度。')
            g('merge','--ff-only',remote)
        elif action=='push' and g('rev-parse','HEAD^')==remote and g('log','-1','--format=%s')==MESSAGE and g('diff','--name-only',remote,head)==REL:
            # Retry only a previous progress-only commit; never push unrelated local commits.
            g('push','origin','HEAD:refs/heads/main');g('fetch','--no-tags','origin','main');remote=g('rev-parse','FETCH_HEAD');
            if remote!=head:fail('远端有新提交，请重新核对后同步。')
        else: fail('本地有未推送提交或分支已分叉；不会强推或上传代码。')
    before=json.loads(g('show',remote+':'+REL)); local=read_snapshot(db);validate(before,local); count=len(local['lessons'])
    if action=='pull':
        changes=import_live(db,before)
        return f'已从 GitHub 拉取并合并到本机：匹配 {count} 个课时，更新 {changes} 个播放位置或完成标记。版本 {remote[:8]}。'
    new=merge_upload(before,local)
    if all(new[k]==before[k] for k in FIELDS):return f'已核对 GitHub：{count} 个课时的进度包与远端一致，无需上传。版本 {remote[:8]}。'
    target=repo/REL
    with tempfile.NamedTemporaryFile('w',dir=target.parent,encoding='utf8',newline='\n',delete=False) as f:json.dump(new,f,ensure_ascii=False,indent=2);f.write('\n');tmp=Path(f.name)
    tmp.replace(target);g('commit','--only','-m',MESSAGE,'--',REL);commit=g('rev-parse','HEAD')
    if g('rev-parse','HEAD^')!=remote or g('diff','--name-only',remote,commit)!=REL:fail('提交范围异常，未上传。')
    g('push','origin','HEAD:refs/heads/main');g('fetch','--no-tags','origin','main');verified=g('rev-parse','FETCH_HEAD')
    if json.loads(g('show',verified+':'+REL))!=new:fail('远端有其他更新，不能确认快照一致。')
    return f'已上传到 GitHub 并回读核对：{count} 个课时，仅同步 {REL}。版本 {verified[:8]}。'

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('action',choices=['push','pull']);p.add_argument('--db',type=Path,required=True);p.add_argument('--repo',type=Path,required=True);a=p.parse_args()
    try:print(synchronize(a.repo,a.db,a.action))
    except Exception as exc:print(str(exc),file=sys.stderr);sys.exit(1)
