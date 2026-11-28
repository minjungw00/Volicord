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
