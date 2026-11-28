const {execFileSync}=require('node:child_process');
const {createHash}=require('node:crypto');
const fs=require('node:fs');
const path=require('node:path');

const hash=bytes=>createHash('sha256').update(bytes).digest('hex');

function reconstructionSourceEvidence(){
  const root=execFileSync('git',['rev-parse','--show-toplevel']).toString().replace(/\r?\n$/,'');
  const git=(...args)=>execFileSync('git',args,{cwd:root});
  const status=git('status','--porcelain=v1','-z','--untracked-files=all','--','rebuild');
  const untracked=git('ls-files','--others','--exclude-standard','--full-name','-z','--','rebuild');
  const files=[];
  const prefix=Buffer.from(root+path.sep);
  for(let offset=0;offset<untracked.length;){
    const end=untracked.indexOf(0,offset);
    if(end<0)throw Error('incomplete Git pathname record');
    const name=untracked.subarray(offset,end);
    const input=Buffer.concat([prefix,name]);
    const bytes=fs.lstatSync(input).isSymbolicLink()?fs.readlinkSync(input,{encoding:'buffer'}):fs.readFileSync(input);
    files.push([name.toString('base64'),hash(bytes)]);
    offset=end+1;
  }
  const diff=git('diff','HEAD','--','rebuild');
  return {
    diff_sha256:hash(diff),
    source_worktree_clean:status.length===0&&diff.length===0&&files.length===0,
    source_worktree_sha256:hash(status.length||diff.length||files.length
      ?JSON.stringify([hash(status),hash(diff),files])
      :Buffer.alloc(0))
  };
}

module.exports={reconstructionSourceEvidence};
