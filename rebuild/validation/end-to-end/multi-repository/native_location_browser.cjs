const {nativeEvidenceContext}=require('../../viewer-design/product_review_controls.cjs');
// Real request/fragment ownership with scripting disabled at context creation.
const fs=require('node:fs'),path=require('node:path'),http=require('node:http');
const assert=require('node:assert/strict'),crypto=require('node:crypto'),{spawn}=require('node:child_process');
const {pathToFileURL}=require('node:url');
const {revealGraphicalDiagram}=require('./overview_entry.cjs');
const {createOutput,citationPoint,openEmbeddedCode,returnFromEmbeddedCode}=require('../../viewer-design/product_review_controls.cjs');
const config=JSON.parse(fs.readFileSync(process.argv[2]));createOutput(config.output);
const write=(n,x)=>fs.writeFileSync(path.join(config.output,n),JSON.stringify(x,null,2),{flag:'wx'});
const hash=b=>crypto.createHash('sha256').update(b).digest('hex');
const result={outcome:'failed',scope:'actual script-free file/HTTP and live-no-JS navigation; no human/assistive verdict',checks:[],external:[],viewer:hash(fs.readFileSync(config.viewer)),driver:hash(fs.readFileSync(__filename))};
let browser,files,child,active;
const pause=p=>p.waitForTimeout(100);
const projectShell=page=>page.locator('body > .project-shell, body > [data-initial-content] > .project-shell');
async function linkedDocument(page,context,address,launcher){
 // Route interception can omit Fetch Metadata from Playwright Request headers.
 // Observe final browser wire headers instead, without changing the request.
 const wire=await context.newCDPSession(page);await wire.send('Network.enable');
 let selected,complete;const extra=new Map(),metadata=new Promise(resolve=>complete=resolve);
 const publish=()=>{if(selected&&extra.has(selected))complete(extra.get(selected));};
 wire.on('Network.requestWillBeSent',e=>{if(e.request.url===address){selected=e.requestId;publish();}});
 wire.on('Network.requestWillBeSentExtraInfo',e=>{extra.set(e.requestId,e.headers);publish();});
 let timer;
 try{
  await page.goto(launcher);
  const navigation=page.waitForResponse(r=>r.url()===address&&r.request().isNavigationRequest());
  await page.locator('#open-viewer').click();const response=await navigation;
  const headers=await Promise.race([metadata,new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('browser navigation metadata missing')),10000);})]);
  return {response,headers:Object.fromEntries(Object.entries(headers).map(([k,v])=>[k.toLowerCase(),v]))};
 }finally{clearTimeout(timer);await wire.detach();}
}
async function cue(page,kind,c,width,snapshot,projectName){
 const names=c.locale==='ko'?{overview:'개요',repository:'저장소 설명',work:'작업'}:{overview:'Overview',repository:'Repository explanation',work:'Work'};
 const shell=projectShell(page);
 if(width<=980){assert.equal(await shell.locator('.mobile-location').isVisible(),true,'the location cue cannot be hidden');assert.equal((await shell.locator('.mobile-location').innerText()).trim(),names[kind],'native location must match owning destination');}
 assert.equal(await shell.locator('.mobile-project').textContent(),projectName,'exact Project identity display');
 const selected=await shell.locator('.project-navigation .nav-link').evaluateAll(ns=>ns.filter(n=>getComputedStyle(n).backgroundColor==='rgb(226, 242, 253)').map(n=>n.dataset.destination));
 assert.deepEqual(selected,[kind],'one truthful native destination');
 if(snapshot){assert.equal(await page.locator('script').count(),0,'genuine script-free export');assert.equal(await page.locator('main>.snapshot-page:visible').count(),1,'exactly the owning document, including Overview');
  const accessible=await shell.locator('.project-navigation .native-current').evaluateAll(ns=>ns.filter(n=>getComputedStyle(n).display!=='none').map(n=>n.closest('a').dataset.destination));assert.deepEqual(accessible,[kind],'accessible current-page text shares native ownership');
  assert.equal(await shell.locator(':scope > summary').getAttribute('aria-label'),null,'a frozen label must not override Project and native context');
 }
}
async function navigate(page,destination,width){
 const shell=projectShell(page), summary=shell.locator(':scope > summary');
 if(width<=980){await summary.focus();await page.keyboard.press('Enter');}
 await shell.locator(`.project-navigation a[data-destination="${destination}"]`).click();
 if(width<=980&&await shell.evaluate(n=>n.open)){await summary.focus();await page.keyboard.press('Enter');}
 await pause(page);
}
async function timelineReturn(page,element,origin,c,state){
 assert.equal(new URL(page.url()).hash,'#'+origin,'native primary return retains the exact sequence role');
 assert(await element.isVisible());await cue(page,state.kind,c,state.width,state.snapshot,state.projectName);
}
// Check the actual page owner and exact role on return. The first participant
// cannot establish correct return to a later message or guard.
async function timelineOrigins(page,c,{kind,width,snapshot,projectName,prefix,address}){
 const publication=JSON.parse(fs.readFileSync(c.public));
 assert.equal(publication.provenance.publication_id,c.publication);
 const documentAddress=new URL(address);documentAddress.hash='';
 if(snapshot)documentAddress.hash=c.work?'work-'+c.work:'repository-explanation';
 else {documentAddress.searchParams.set('view',kind);if(c.work)documentAddress.searchParams.set('work',c.work);}
 const observations=[];
 for(const d of publication.diagrams.filter(d=>d.meaning.kind==='sequence')){
  const figure=page.locator(`.admitted-diagram[data-semantic-fingerprint="${d.semantic_fingerprint}"]`);
  const ns=await figure.getAttribute('id');
  const groups=d.meaning.groups,guard=groups.findIndex(g=>g.condition);
  const last=groups.flatMap(g=>g.messages).at(-1);
  const selections=[{id:last.id,label:last.label},...(guard<0?[]:[{id:'guard:'+(guard+1),label:groups[guard].condition}])];
  for(const selection of selections){
   await page.goto(documentAddress.href);await pause(page);
   await revealGraphicalDiagram(figure);
   const origin=ns+'-'+selection.id,element=figure.locator(`a[id="${origin}"]`);
   await element.focus();assert(await element.evaluate(n=>n===document.activeElement),'activate the actual visible timeline role');await page.keyboard.press('Enter');await pause(page);
   const claim=page.locator(`[id="${origin}-claim"]`),unit=publication.prose[selection.label.unit];
   const index=unit.citations.findIndex(q=>q.claim_start_byte<=selection.label.start_byte&&q.claim_end_byte>=selection.label.end_byte);
   assert(index>=0,'original role has its own covering Source');
   const citation=unit.citations[index],link=claim.locator(`a.evidence-link[href$="-c${index+1}"]`);
   const point=await citationPoint(page,await link.getAttribute('href'));
   await link.click();await pause(page);await cue(page,kind,c,width,snapshot,projectName);
   const code=await openEmbeddedCode(point),directCode=page.url();
   const expected=fs.readFileSync(path.join(c.repository,citation.locator)).subarray(citation.start_byte,citation.end_byte);
   assert.equal('sha256:'+hash(expected),citation.range_sha256,'independent original range');
   assert.equal(await code.textContent(),expected.toString('utf8'),'complete native timeline role evidence');
   await cue(page,kind,c,width,snapshot,projectName);
   await page.screenshot({path:path.join(config.output,`${prefix}-${d.id}-${selection.id.replaceAll(':','-')}-timeline-code.png`)});
   for(const deep of [false,true]){
    if(deep){await page.goto(directCode);await page.reload();await pause(page);await cue(page,kind,c,width,snapshot,projectName);}
    await returnFromEmbeddedCode(point);await (await nativeEvidenceContext(point)).locator('a.return:visible').click();await pause(page);
    await timelineReturn(page,element,origin,c,{kind,width,snapshot,projectName});
   }
   await page.screenshot({path:path.join(config.output,`${prefix}-${d.id}-${selection.id.replaceAll(':','-')}-timeline-returned.png`)});
   // The current sequence has one scene. Select a genuinely different admitted
   // origin; writing the correct origin back cannot be a negative control.
   // Mutate only the disposable page, never its public export.
   await page.goto(directCode);await returnFromEmbeddedCode(point);
   const wrongOrigin=ns+'-'+d.meaning.participants[0].id;
   assert.notEqual(wrongOrigin,origin,'negative control must change the return identity');
   assert.equal(await figure.locator(`a[id="${wrongOrigin}"]`).count(),1,'wrong origin is a real same-publication role');
   const back=(await nativeEvidenceContext(point)).locator('a.return:visible');await back.evaluate((a,target)=>a.setAttribute('href','#'+target),wrongOrigin);
   await back.click();await pause(page);
   await assert.rejects(()=>timelineReturn(page,element,origin,c,{kind,width,snapshot,projectName}),{code:'ERR_ASSERTION'},'another admitted role cannot satisfy exact return');
   observations.push({diagram:d.id,element:selection.id,origin,source:citation.source_id,range: citation.range_sha256,wrong_origin:wrongOrigin,wrong_origin_rejected:true});
  }
 }
 return observations;
}
(async()=>{try{
 const sources=new Map(config.cases.map(c=>['/'+c.key+'.html',fs.readFileSync(c.offline)]));
 files=http.createServer((req,res)=>{const b=sources.get(new URL(req.url,'http://localhost').pathname);if(!b){res.writeHead(404).end();return;}res.setHeader('Content-Type','text/html; charset=utf-8');res.end(b);});
 await new Promise(r=>files.listen(0,'127.0.0.1',r));const fileBase=`http://127.0.0.1:${files.address().port}`;
 browser=await require(config.playwright).chromium.launch({executablePath:config.chromium,args:['--no-sandbox'],env:{...process.env,FONTCONFIG_FILE:config.fontconfig}});
 for(const c of config.cases){
  const runtime=path.join(config.output,c.key+'-runtime');fs.cpSync(c.runtime,runtime,{recursive:true,force:false,errorOnExist:true});
  child=spawn(config.viewer,['--runtime',runtime,'--project',c.project,'--bind','127.0.0.1:0']);let stderr='';child.stderr.on('data',b=>stderr+=b);const done=new Promise(r=>child.once('close',r));
  const base=await new Promise((r,j)=>{const timer=setTimeout(()=>j(Error(stderr||'listener timeout')),10000);child.once('error',j);child.stderr.on('data',()=>{const m=stderr.match(/http:\/\/127\.0\.0\.1:\d+\//);if(m){clearTimeout(timer);r(m[0]);}});});
  for(const transport of ['live-no-js','snapshot-http'])for(const width of config.widths||[1440,1024,768,390,320]){
   const snapshot=transport==='snapshot-http',prefix=`${c.key}-${transport}-${width}`,context=await browser.newContext({javaScriptEnabled:false,viewport:{width,height:900}});context.setDefaultTimeout(15000);const page=await context.newPage();active=page;
   const launcher=pathToFileURL(path.join(config.output,prefix+'-entry.html')).href;
   await context.route('**/*',route=>(!snapshot&&route.request().url()===launcher)||[new URL(base).origin,fileBase].includes(new URL(route.request().url()).origin)?route.continue():(result.external.push(route.request().url()),route.abort()));
   const address=snapshot?fileBase+'/'+c.key+'.html':base+`?project=${c.project}&view=overview&locale=${c.locale}&language=${c.language}`;
   let response;
   if(snapshot){response=await page.goto(address);assert.equal(hash(await response.body()),hash(fs.readFileSync(c.offline)),'server delivers unchanged export bytes');}
   else {
    // Follow the delivered file-to-live link. Direct goto has Fetch-Site:none
    // and cannot detect a Viewer that rejects actual user link navigation.
    const entry=path.join(config.output,prefix+'-entry.html');
    fs.writeFileSync(entry,'<!doctype html><a id="open-viewer" href="'+address.replaceAll('&','&amp;').replaceAll('"','&quot;')+'">Open Viewer</a>',{flag:'wx'});
    const observed=await linkedDocument(page,context,address,launcher);response=observed.response;
    const headers=observed.headers;
    assert.equal(headers['sec-fetch-site'],'cross-site');
    assert.equal(headers['sec-fetch-mode'],'navigate');
    assert.equal(headers['sec-fetch-dest'],'document');
    assert.equal(headers['sec-fetch-user'],'?1');
    assert.equal(response.status(),200,'user activation from the delivered local launcher opens the actual Viewer');
   }
   await pause(page);
   const projectName=await projectShell(page).locator('.mobile-project').textContent();
   await cue(page,'overview',c,width,snapshot,projectName);await page.screenshot({path:path.join(config.output,prefix+'-overview.png')});
   await navigate(page,c.work?'work':'repository',width);
   await cue(page,c.work?'work':'repository',c,width,snapshot,projectName);
   if(c.work){await page.locator(snapshot?`main a[href="#work-${c.work}"]:visible`:`.work-row[data-work-id="${c.work}"]`).first().click();await pause(page);}
   const kind=c.work?'work':'repository';await cue(page,kind,c,width,snapshot,projectName);await page.screenshot({path:path.join(config.output,prefix+'-document.png')});
   const toc=page.locator('.document-nav').first();if(await toc.count()){if(await toc.locator('summary').isVisible())await toc.locator('summary').click();await toc.locator('a').first().click();await pause(page);await cue(page,kind,c,width,snapshot,projectName);}
   const element=page.locator('.admitted-diagram a.diagram-element').first();
   if(await element.count()){
    await revealGraphicalDiagram(element.locator('xpath=ancestor::figure[1]'));
    const origin=await element.getAttribute('id'),claim=(await element.getAttribute('href')).slice(1);
    await element.focus();await page.keyboard.press('Enter');await pause(page);await cue(page,kind,c,width,snapshot,projectName);
    const link=page.locator(`[id="${claim}"] a.evidence-link`).first(),href=await link.getAttribute('href'),point=await citationPoint(page,href);await link.click();await pause(page);await cue(page,kind,c,width,snapshot,projectName);
    const code=await openEmbeddedCode(point);assert.ok((await code.textContent()).length,'permitted native complete code remains available');const directCode=page.url();await cue(page,kind,c,width,snapshot,projectName);await page.screenshot({path:path.join(config.output,prefix+'-code.png')});await returnFromEmbeddedCode(point);
    await (await nativeEvidenceContext(point)).locator('a.return:visible').click();await pause(page);assert.equal(new URL(page.url()).hash,'#'+origin);await cue(page,kind,c,width,snapshot,projectName);await page.screenshot({path:path.join(config.output,prefix+'-returned.png')});
    await page.goBack();await pause(page);await cue(page,kind,c,width,snapshot,projectName);await page.goForward();await pause(page);await cue(page,kind,c,width,snapshot,projectName);
    await page.goto(directCode);await pause(page);await cue(page,kind,c,width,snapshot,projectName);await page.reload();await pause(page);await cue(page,kind,c,width,snapshot,projectName);
    await returnFromEmbeddedCode(point);await (await nativeEvidenceContext(point)).locator('a.return:visible').click();await pause(page);await cue(page,kind,c,width,snapshot,projectName);
   }
   const timelines=await timelineOrigins(page,c,{kind,width,snapshot,projectName,prefix,address});
   if(snapshot){await page.goto(address+'#unknown-native-destination');await pause(page);await cue(page,'overview',c,width,true,projectName);assert.equal(await page.locator('#overview').isVisible(),true);assert.equal(await page.locator('.snapshot-link-help').isVisible(),true,'unknown target has an explicit unavailable-link notice');}
   await navigate(page,'overview',width);await cue(page,'overview',c,width,snapshot,projectName);
   result.checks.push({case:c.key,transport,width,publication:c.publication,export_sha256:hash(fs.readFileSync(c.offline)),timelines});await context.close();active=null;
  }
  const context=await browser.newContext({javaScriptEnabled:false,viewport:{width:390,height:900}}),page=await context.newPage();await page.goto(pathToFileURL(c.offline).href+'#'+(c.work?'work-'+c.work:'repository-explanation'));await pause(page);await cue(page,c.work?'work':'repository',c,390,true,await projectShell(page).locator('.mobile-project').textContent());await context.close();
  child.kill('SIGTERM');await done;write(c.key+'-listener.json',{stderr});child=null;
 }
 assert.deepEqual(result.external,[]);result.outcome='passed';
}catch(e){result.error=String(e.stack||e);if(active&&!active.isClosed())await active.screenshot({path:path.join(config.output,'failure.png')}).catch(()=>{});process.exitCode=1;}finally{child?.kill('SIGTERM');await browser?.close();await new Promise(r=>files?files.close(r):r());write('result.json',result);console.log(JSON.stringify({outcome:result.outcome,checks:result.checks.length,error:result.error}));}})();
