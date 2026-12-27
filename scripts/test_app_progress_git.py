"""Offline round trip: synthetic SQLite databases + a disposable bare Git remote."""
from pathlib import Path
import json, sqlite3, tempfile, subprocess, os, sys, shutil
sys.path.insert(0,str(Path(__file__).resolve().parent))
import app_progress_git as worker

def check():
 with tempfile.TemporaryDirectory() as folder:
    root=Path(folder); remote=root/'origin.git'; repo=root/'app'; repo.mkdir(); (repo/'learning').mkdir(); db=root/'installed.db';git=shutil.which('git') or r'C:\Program Files\Git\cmd\git.exe'
    def g(*cmd,cwd=repo):return subprocess.check_output([git,'-C',str(cwd),*map(str,cmd)]).decode().strip()
    g('init','--bare','-b','main',remote,cwd=root);g('init','-b','main');g('config','user.name','Fixture');g('config','user.email','test@localhost');g('remote','add','origin',remote)
    ddl='''CREATE TABLE courses(id INTEGER PRIMARY KEY,title TEXT,course_key TEXT,folder_path TEXT,author TEXT);CREATE TABLE sections(id INTEGER PRIMARY KEY,course_id INTEGER);CREATE TABLE lessons(id INTEGER PRIMARY KEY,title TEXT,video_path TEXT,duration REAL,completed INTEGER,last_position REAL,is_last_watched INTEGER,section_id INTEGER,lesson_key TEXT,resource_key TEXT);CREATE TABLE favorites(lesson_id INTEGER,created_at TEXT);CREATE TABLE bookmarks(course_id INTEGER,created_at TEXT);CREATE TABLE notes(id INTEGER PRIMARY KEY,course_id INTEGER,lesson_id INTEGER,lesson_title TEXT,content TEXT,created_at TEXT,updated_at TEXT);CREATE TABLE activity_log(date TEXT UNIQUE);INSERT INTO courses VALUES(1,'A','course:A','/sample/A','');INSERT INTO sections VALUES(1,1);INSERT INTO lessons VALUES(1,'Lesson','/sample/A/v.mp4',3,0,10,1,1,'lesson:1','r:1');INSERT INTO lessons VALUES(2,'Lesson 2','/sample/A/w.mp4',3,0,40,0,1,'lesson:2','r:2');'''
    # Keep an application connection open throughout the pull and verify it sees committed rows.
    from contextlib import closing
    with closing(sqlite3.connect(db)) as app:
        app.executescript(ddl); snap=worker.read_snapshot(db); snap['lessons'][0]['positionSec']=30;snap['lessons'][0]['completed']=True;snap['lessons'][0]['favorite']=True;snap['lessons'][1]['positionSec']=15;snap['courseBookmarks']=['course:A'];snap['activity']=['2026-01-01'];snap['notes']=[{'lessonKey':'lesson:1','content':'test','lessonTitle':'Lesson','createdAt':'2026-01-01','updatedAt':'2026-01-01'}]; path=repo/worker.REL;path.write_text(json.dumps(snap),'utf8');(repo/'code.txt').write_text('original','utf8');g('add','.');g('commit','-m','seed');g('push','origin','main');(repo/'code.txt').write_text('uncommitted','utf8');urls={g('remote','get-url','origin')};action=lambda a:worker.synchronize(repo,db,a,urls)
        print(action('pull'));assert app.execute('select last_position from lessons order by id').fetchall()==[(30,),(40,)];assert app.execute('select count(*) from notes').fetchone()[0]==1; assert app.execute('select count(*) from bookmarks').fetchone()[0]==1;assert list((db.parent/'progress-backups').glob('*.db'))
        app.execute('update lessons set last_position=65 where id=1');app.commit();print(action('push'));assert g('diff','--name-only','HEAD^','HEAD')==worker.REL;assert json.loads(g('show','main:'+worker.REL,cwd=remote))['lessons'][0]['positionSec']==65;assert (repo/'code.txt').read_text()=='uncommitted';head=g('rev-parse','HEAD');print(action('push'));assert head==g('rev-parse','HEAD');g('add','code.txt');
        try:action('push');raise AssertionError('staged code not rejected')
        except ValueError as exc:assert '暂存' in str(exc)
        assert g('rev-parse','main',cwd=remote)==head
 print('PASS: offline push, live pull, backup, idempotence, no rollback, progress-only commit, staged code guard')
if __name__=='__main__':check()
