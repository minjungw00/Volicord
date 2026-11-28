const {execFileSync}=require('node:child_process');
const {createHash}=require('node:crypto');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');

const hash=bytes=>createHash('sha256').update(bytes).digest('hex');

function* readChunks(descriptor){
  const buffer=Buffer.allocUnsafe(64*1024);
  for(let offset=0;;){
    const length=fs.readSync(descriptor,buffer,0,buffer.length,offset);
    if(length===0)return;
    offset+=length;
    yield buffer.subarray(0,length);
  }
}

function fileDigest(descriptor){
  const digest=createHash('sha256');
  let bytes=0;
  for(const chunk of readChunks(descriptor)){
    digest.update(chunk);
    bytes+=chunk.length;
  }
  return {bytes,sha256:digest.digest('hex')};
}

function* pathnames(descriptor){
  let remaining=Buffer.alloc(0);
  for(const chunk of readChunks(descriptor)){
    const records=remaining.length?Buffer.concat([remaining,chunk]):chunk;
    let offset=0;
    for(let end;(end=records.indexOf(0,offset))>=0;offset=end+1){
      yield records.subarray(offset,end);
    }
    remaining=Buffer.from(records.subarray(offset));
  }
  if(remaining.length)throw Error('incomplete Git pathname record');
}

function reconstructionSourceEvidence(){
  const root=execFileSync('git',['rev-parse','--show-toplevel']).toString().replace(/\r?\n$/,'');
  const temporary=fs.mkdtempSync(path.join(os.tmpdir(),'volicord-source-evidence-'));
  function gitOutput(args,consume){
    // Write Git's stdout directly to a private file and consume it in chunks.
    const descriptor=fs.openSync(path.join(temporary,'stdout'),'w+',0o600);
    try{
      execFileSync('git',args,{cwd:root,stdio:['ignore',descriptor,'pipe']});
      return consume(descriptor);
    }finally{
      fs.closeSync(descriptor);
    }
  }
  try{
    const status=gitOutput(['status','--porcelain=v1','-z','--untracked-files=all','--','rebuild'],fileDigest);
    const diff=gitOutput(['diff','HEAD','--','rebuild'],fileDigest);
    const source=createHash('sha256');
    source.update(`["${status.sha256}","${diff.sha256}",[`);
    const prefix=Buffer.from(root+path.sep);
    const hasUntracked=gitOutput(['ls-files','--others','--exclude-standard','--full-name','-z','--','rebuild'],descriptor=>{
      let first=true;
      for(const name of pathnames(descriptor)){
        const input=Buffer.concat([prefix,name]);
        let sha256;
        if(fs.lstatSync(input).isSymbolicLink()){
          sha256=hash(fs.readlinkSync(input,{encoding:'buffer'}));
        }else{
          const file=fs.openSync(input,'r');
          try{sha256=fileDigest(file).sha256;}finally{fs.closeSync(file);}
        }
        if(!first)source.update(',');
        source.update(JSON.stringify([name.toString('base64'),sha256]));
        first=false;
      }
      return !first;
    });
    source.update(']]');
    const clean=status.bytes===0&&diff.bytes===0&&!hasUntracked;
    return {
      diff_sha256:diff.sha256,
      source_worktree_clean:clean,
      source_worktree_sha256:clean?hash(Buffer.alloc(0)):source.digest('hex')
    };
  }finally{
    fs.rmSync(temporary,{recursive:true,force:true});
  }
}

module.exports={reconstructionSourceEvidence};
