const {execFileSync}=require('node:child_process');

async function bounded(promise,message) {
  let timer;
  const deadline=new Promise((_,reject)=>{
    timer=setTimeout(()=>reject(Error(message)),30000);
  });
  try {
    return await Promise.race([promise,deadline]);
  } finally {
    clearTimeout(timer);
  }
}

function runtimeRows(runtime) {
  return execFileSync('python3',['-c',`import hashlib,json,pathlib,sqlite3,sys
result={}
for path in sorted(pathlib.Path(sys.argv[1]).resolve().glob('*.sqlite3')):
    with sqlite3.connect(path.as_uri()+'?mode=ro',uri=True) as db:
        for (table,) in db.execute("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name"):
            quoted='"'+table.replace('"','""')+'"'
            rows=db.execute('SELECT * FROM '+quoted).fetchall()
            data=json.dumps(sorted(map(repr,rows)),ensure_ascii=False).encode()
            result[path.name+':'+table]=hashlib.sha256(data).hexdigest()
print(json.dumps(result,sort_keys=True))`,runtime],{encoding:'utf8'});
}

module.exports={bounded,runtimeRows};
