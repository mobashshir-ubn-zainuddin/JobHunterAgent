"""Synthetic, local comparisons only. No workspace data, network or secrets."""
import base64
import json
import platform
import sqlite3
import statistics
import time

def reduction(old,new):
    return round(100*(1-new/old),2)

def timed(statement):
    start=time.perf_counter_ns()
    for term in terms:
        assert connection.execute(statement,(term,)).fetchone() is not None
    return (time.perf_counter_ns()-start)/1e6

connection=sqlite3.connect(':memory:')
connection.execute('create table jobs (id integer primary key, identity text unique, listing text not null)')
connection.executemany('insert into jobs (identity,listing) values (?,?)',(
    (f'LinkedIn/{i}',json.dumps({'title':'Developer','company':'Example','description':'Rust developer. '*25,
                              'url':f'https://www.linkedin.com/jobs/view/{i}'})) for i in range(10000)))
terms=[f'LinkedIn/{(i*7919)%10000}' for i in range(100)]
queries=['select id from jobs not indexed where identity=?','select id from jobs where identity=?']
plans=[connection.execute('explain query plan '+q,(terms[0],)).fetchone()[3] for q in queries]
assert 'SCAN' in plans[0] and 'INDEX' in plans[1]
for q in queries:
    timed(q)
samples=[[],[]]
for run in range(11):
    for idx in ([0,1] if run%2==0 else [1,0]):
        samples[idx].append(timed(queries[idx]))
old,new=[statistics.median(batch) for batch in samples]
def wire(n):
    rows=connection.execute('select listing from jobs order by id desc limit ?', (n,))
    return len(json.dumps([json.loads(r[0]) for r in rows],separators=(',',':')).encode())
raw=bytes(5*1024*1024)
def compare(baseline,selected):
    return {'baseline':round(baseline,4),'selected':round(selected,4),'saved_pct':reduction(baseline,selected)}
print(json.dumps({'system':platform.system(), 'sqlite':sqlite3.sqlite_version, 'plans':plans,
                  'lookup_batch_ms':compare(old,new),'listing_json_bytes':compare(wire(10000),wire(40)),
                  'resume_body_bytes':compare(len(base64.b64encode(raw)),len(raw)),
                  'runs_ms':[[round(x,4) for x in seq] for seq in samples]},indent=2))
