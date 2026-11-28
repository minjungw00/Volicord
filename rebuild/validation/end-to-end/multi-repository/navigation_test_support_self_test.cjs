const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {test}=require('node:test');
const {pinBrowserExecutables}=require('./navigation_test_support.cjs');

test('recorded executables stay together and retain their bytes when the inputs change',()=>{
  const inputs=fs.mkdtempSync(path.join(os.tmpdir(),'volicord-browser-inputs-'));
  try{
    const viewer=path.join(inputs,'candidate-viewer'),cli=path.join(inputs,'candidate-cli');
    fs.writeFileSync(viewer,'original Viewer');
    fs.writeFileSync(cli,'original CLI');
    const pinned=pinBrowserExecutables({viewer,cli});
    fs.writeFileSync(viewer,'replacement Viewer');
    fs.unlinkSync(cli);
    fs.writeFileSync(cli,'replacement CLI');

    assert.notEqual(path.dirname(pinned.viewer),inputs);
    assert.equal(pinned.viewer,path.join(path.dirname(pinned.cli),'volicord-viewer'));
    assert.equal(fs.readFileSync(pinned.viewer,'utf8'),'original Viewer');
    assert.equal(fs.readFileSync(pinned.cli,'utf8'),'original CLI');
    assert.equal(fs.statSync(pinned.viewer).mode & 0o700,0o500);
  }finally{
    fs.rmSync(inputs,{recursive:true,force:true});
  }
});

test('termination removes pinned binaries and stops the owned Viewer',async()=>{
  const {spawn}=require('node:child_process');
  const {once}=require('node:events');
  const {bounded}=require('./navigation_test_support.cjs');
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'volicord-browser-signal-'));
  const viewer=path.join(root,'viewer');
  fs.writeFileSync(viewer,"#!/bin/sh\nprintf 'http://127.0.0.1:1234/\n' >&2\nwhile :; do sleep 0.1; done\n",{mode:0o700});
  const script=`
    const {pinBrowserExecutables,startViewer}=require(process.argv[1]);
    const pinned=pinBrowserExecutables({viewer:process.argv[2]});
    startViewer(pinned.viewer,{runtime:process.argv[3],project:'fixture'}).then(()=>{
      console.log(pinned.viewer);
      setInterval(()=>{},1000);
    });
  `;
  const child=spawn(process.execPath,['-e',script,require.resolve('./navigation_test_support.cjs'),viewer,root]);
  const exited=once(child,'close');
  let pinned;
  try{
    const [bytes]=await bounded(once(child.stdout,'data'),'signal fixture startup',5000);
    pinned=bytes.toString().trim();
    assert(fs.existsSync(pinned));
    child.kill('SIGTERM');
    assert.deepEqual(await bounded(exited,'signal fixture exit',5000),[143,null]);
    assert(!fs.existsSync(path.dirname(pinned)));
  }finally{
    if(child.exitCode===null&&child.signalCode===null)child.kill('SIGKILL');
    await exited;
    if(pinned)fs.rmSync(path.dirname(pinned),{recursive:true,force:true});
    fs.rmSync(root,{recursive:true,force:true});
  }
});

test('untracked reconstruction contents bind browser source evidence',()=>{
  const {execFileSync}=require('node:child_process');
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'volicord-browser-git-'));
  const git=(...args)=>execFileSync('git',args,{cwd:root});
  try{
    git('init','-q');
    fs.mkdirSync(path.join(root,'rebuild'));
    const scratch=path.join(root,'rebuild','untracked.js');
    git('-c','user.name=Fixture','-c','user.email=fixture@example.invalid',
      '-c','commit.gpgSign=false','-c','core.hooksPath=/dev/null','commit','--allow-empty','-qm','fixture');
    const helper=require.resolve('../../shared/source_worktree.cjs');
    const evidence=(cwd=root)=>JSON.parse(execFileSync(process.execPath,['-e',
      'console.log(JSON.stringify(require(process.argv[1]).reconstructionSourceEvidence()))',helper],{cwd}));
    assert.equal(evidence().source_worktree_clean,true);
    fs.writeFileSync(scratch,'first');
    const first=evidence();
    fs.writeFileSync(scratch,'second');
    const second=evidence();
    assert.equal(first.source_worktree_clean,false);
    assert.deepEqual(evidence(path.join(root,'rebuild')),second);
    assert.equal(first.diff_sha256,second.diff_sha256);
    assert.notEqual(first.source_worktree_sha256,second.source_worktree_sha256);
    const recorded=path.join(root,'rebuild','recorded.txt');
    fs.writeFileSync(recorded,'baseline\n');
    git('add','rebuild/recorded.txt');
    git('-c','user.name=Fixture','-c','user.email=fixture@example.invalid',
      '-c','commit.gpgSign=false','-c','core.hooksPath=/dev/null','commit','-qm','large diff baseline');
    fs.writeFileSync(recorded,'ordinary tracked content for the source evidence fixture\n'.repeat(26000));
    const large=evidence(path.join(root,'rebuild'));
    const diff=execFileSync('git',['diff','HEAD','--','rebuild'],{cwd:root,maxBuffer:4*1024*1024});
    assert(diff.length>1024*1024);
    const sha=bytes=>require('node:crypto').createHash('sha256').update(bytes).digest('hex');
    const status=git('status','--porcelain=v1','-z','--untracked-files=all','--','rebuild');
    assert.equal(large.source_worktree_clean,false);
    assert.equal(large.diff_sha256,sha(diff));
    assert.equal(large.source_worktree_sha256,sha(JSON.stringify([
      sha(status),sha(diff),[[Buffer.from('rebuild/untracked.js').toString('base64'),sha('second')]]
    ])));
  }finally{
    fs.rmSync(root,{recursive:true,force:true});
  }
});
