const {execFileSync}=require('node:child_process');
const {createHash}=require('node:crypto');
const fs=require('node:fs');
const path=require('node:path');

const hash=bytes=>createHash('sha256').update(bytes).digest('hex');

function reconstructionSourceEvidence(){
  const git=(...args)=>execFileSync('git',args);
  const root=git('rev-parse','--show-toplevel').toString().trimEnd();
  const status=git('status','--porcelain=v1','-z','--untracked-files=all','--','rebuild');
  const untracked=git('ls-files','--others','--exclude-standard','--full-name','-z','--','rebuild');
  const files=untracked.toString().split('\0').filter(Boolean).map(name=>{
    const input=path.join(root,name);
    const bytes=fs.lstatSync(input).isSymbolicLink()?fs.readlinkSync(input,{encoding:'buffer'}):fs.readFileSync(input);
    return [name,hash(bytes)];
  });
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
