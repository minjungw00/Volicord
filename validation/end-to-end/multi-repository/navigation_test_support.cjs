const {execFileSync,spawn}=require('node:child_process');
const fs=require('node:fs'),path=require('node:path');
const {createHash}=require('node:crypto');
const {tmpdir}=require('node:os');
const {reconstructionSourceEvidence}=require('../../shared/source_worktree.cjs');

const activeViewers=new Map();
let handlesSignals=false,stopping=false;
function installSignalCleanup(){
  if(handlesSignals)return;
  handlesSignals=true;
  for(const [signal,code] of [['SIGINT',130],['SIGTERM',143]]){
    process.on(signal,async()=>{
      if(stopping)return;
      stopping=true;
      const viewers=[...activeViewers];
      for(const [child] of viewers)child.kill('SIGTERM');
      await bounded(Promise.all(viewers.map(([,closed])=>closed)),'interrupted Viewer shutdown',1500)
        .catch(async()=>{
          for(const [child] of activeViewers)child.kill('SIGKILL');
          await bounded(Promise.all(activeViewers.values()),'forced Viewer shutdown',1500).catch(()=>{});
        });
      process.exit(code);
    });
  }
}

// The same private copies supply the digests and every launch in a driver.
function pinBrowserExecutables({viewer,cli}) {
  installSignalCleanup();
  const directory=fs.mkdtempSync(path.join(tmpdir(),'volicord-browser-'));
  process.once('exit',()=>fs.rmSync(directory,{recursive:true,force:true}));
  function copy(source,name) {
    const executable=path.join(directory,name);
    fs.copyFileSync(source,executable,fs.constants.COPYFILE_FICLONE);
    fs.chmodSync(executable,0o500);
    return executable;
  }
  const executables={viewer:copy(viewer,'volicord-viewer')};
  // Keep the CLI next to its Viewer for commands that dispatch to that sibling.
  if(cli)executables.cli=copy(cli,'volicord');
  return executables;
}

function browserRunIdentity({driver,config,viewer,cli}) {
  const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
  const digest=file=>hash(fs.readFileSync(file));
  return {
    candidate:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),
    ...reconstructionSourceEvidence(),
    viewer_sha256:digest(viewer),
    ...(cli?{cli_sha256:digest(cli)}:{}),
    driver_sha256:digest(driver),
    config_sha256:digest(config),
    navigation_support_sha256:digest(__filename),
  };
}

async function bounded(promise,message,timeout=30000) {
  let timer;
  const deadline=new Promise((_,reject)=>{
    timer=setTimeout(()=>reject(Error(message)),timeout);
  });
  try {
    return await Promise.race([promise,deadline]);
  } finally {
    clearTimeout(timer);
  }
}

async function startViewer(viewer,{runtime,project},{args=[],startupTimeout=15000}={}) {
  const child=spawn(viewer,['--runtime',runtime,'--project',project,'--bind','127.0.0.1:0',...args]);
  let stdout='',stderr='';
  child.stdout.on('data',bytes=>stdout+=bytes);
  const closed=new Promise(resolve=>child.once('close',(code,signal)=>resolve({code,signal,stdout,stderr})));
  activeViewers.set(child,closed);
  closed.then(()=>activeViewers.delete(child));
  async function stop(){
    if(child.exitCode===null&&child.signalCode===null)child.kill('SIGTERM');
    return bounded(closed,'Viewer did not terminate after SIGTERM',15000);
  }
  const listening=new Promise((resolve,reject)=>{
    child.once('error',reject);
    child.once('exit',code=>reject(Error('Viewer exited before listening: '+code+'\n'+stderr)));
    child.stderr.on('data',bytes=>{
      stderr+=bytes;
      const address=stderr.match(/http:\/\/127\.0\.0\.1:\d+\//);
      if(address)resolve(address[0]);
    });
  });
  try{
    const address=await bounded(listening,'Viewer startup timeout',startupTimeout);
    return {address,stop,streams:()=>({stdout,stderr})};
  }catch(error){
    error.viewerExit=await stop().catch(()=>({stdout,stderr}));
    throw error;
  }
}

async function finishViewer(output,viewer,failure) {
  let verdict,teardown;
  try{verdict=viewer?await viewer.stop():failure?.viewerExit;}
  catch(error){teardown=error;verdict=viewer.streams();}
  const {stdout='',stderr='',...exit}=verdict||{};
  fs.writeFileSync(path.join(output,'viewer.stdout'),stdout);
  fs.writeFileSync(path.join(output,'viewer.stderr'),stderr);
  if(teardown)throw teardown;
  if('code' in exit)return exit;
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

// These drivers assert that the logical schema and rows are unchanged.
// Keep the dump digest distinct from the order-independent per-table row digest.
function runtimeDumpArgs(runtime) {
  return ['-c',`import sqlite3,pathlib,hashlib,json,sys
result={}
for path in sorted(pathlib.Path(sys.argv[1]).glob('*.sqlite3')):
    with sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True) as db:
        result[path.name]=hashlib.sha256(('\\n'.join(db.iterdump())).encode()).hexdigest()
print(json.dumps(result,sort_keys=True))`,runtime];
}

module.exports={bounded,browserRunIdentity,pinBrowserExecutables,runtimeRows,runtimeDumpArgs,startViewer,finishViewer};
