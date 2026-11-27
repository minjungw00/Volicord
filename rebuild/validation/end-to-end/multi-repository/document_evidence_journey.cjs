const {nativeEvidenceContext}=require('../../viewer-design/product_review_controls.cjs');
// Actual admitted document -> grounded element -> exact range -> visible return.
// The unchanged reference is a separate visual oracle; this driver judges bindings.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {spawn,execFileSync}=require('node:child_process'),{pathToFileURL}=require('node:url');
const crypto=require('node:crypto');
const {createOutput,openEmbeddedCode,returnFromEmbeddedCode,citationPoint,citationReady,renderedProjectShell}=require('../../viewer-design/product_review_controls.cjs');
const {inspectDiagram}=require('./diagram_geometry.cjs');
const {observeFigureEntry,installEntryObserver}=require('./overview_entry.cjs');
const {citationBytes}=require('./citation_originals.cjs');
const hash=p=>crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function settled(page){await page.bringToFront();if(page.readerNoScript){await delay(100);return;}await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));await delay(80);}
async function listener(config,c,runtime,write){
 const child=spawn(config.viewer,['--runtime',runtime,'--project',c.project,'--bind','127.0.0.1:0']);let stdout='',stderr='';child.stdout.on('data',b=>stdout+=b);child.stderr.on('data',b=>stderr+=b);
 const done=new Promise(r=>child.once('close',(code,signal)=>r({code,signal})));
 const base=await new Promise((r,j)=>{const timer=setTimeout(()=>j(Error('listener '+stderr)),10000);child.once('error',j);child.stderr.on('data',()=>{const m=stderr.match(/http:\/\/127\.0\.0\.1:\d+\//);if(m){clearTimeout(timer);r(m[0]);}});});
 return{base,async stop(){child.kill('SIGTERM');const result=await done;write(c.key+'-listener.json',JSON.stringify({...result,stdout,stderr}));}};
}
async function run(config){
 if(config.native_only)assert.ok((config.modes||[]).length&&(config.modes||[]).every(m=>m==='offline'||m==='no-js'),'server-free review uses actual files with scripts disabled');
 createOutput(config.output);const write=(n,v)=>fs.writeFileSync(path.join(config.output,n),v,{flag:'wx'});
 const result={outcome:'failed',classification:'technical real-publication reading; dependent visual comparison; independent/human/assistive acceptance unobserved',checks:[],external:[],identities:{viewer:hash(config.viewer),chromium:hash(config.chromium),driver:hash(__filename),originalsHelper:hash(require.resolve('./citation_originals.cjs')),config:crypto.createHash('sha256').update(JSON.stringify(config)).digest('hex'),sourceObservations:config.cases.map(c=>({key:c.key,receipts:Object.fromEntries(Object.entries(c.source_observations||{}).map(([id,p])=>[id,hash(p)]))}))}};
 const fonts=execFileSync('fc-list',['--format','%{file}\n',':lang=ko'],{env:{...process.env,FONTCONFIG_FILE:config.fontconfig},encoding:'utf8'}).trim().split('\n').filter(Boolean);assert.ok(fonts.length,'Korean fonts required');result.fonts=[...new Set(fonts)].map(p=>({path:p,sha256:hash(p)}));
 let browser,server,activePage;
 try{
 if(config.whole_result){assert.ok(config.reading_contract,'independent reading contract required');require('./reader_hierarchy.cjs').corpusObligations(config.cases,JSON.parse(fs.readFileSync(config.reading_contract)));}
 browser=await require(config.playwright).chromium.launch({executablePath:config.chromium,args:['--no-sandbox'],env:{...process.env,FONTCONFIG_FILE:config.fontconfig}});
 for(const c of config.cases){
  const publicAnswers=JSON.parse(fs.readFileSync(c.public)),runtime=path.join(config.output,c.key+'-runtime');
  if(!config.native_only){fs.cpSync(c.runtime,runtime,{recursive:true,errorOnExist:true,force:false});server=await listener(config,c,runtime,write);}
  const address=server?server.base+`?project=${c.project}&view=${c.work?'work&work='+c.work:'repository'}&locale=${c.locale||c.language}&language=${c.language}`:null;
  for(const width of c.widths||config.widths||[1440,1024,768,390,320])for(const mode of config.modes||['live','offline','no-js']){
   const live=['live','live-no-js','live-unenhanced'].includes(mode),scripted=mode==='live';
   console.log(c.key,width,mode);const context=await browser.newContext({viewport:{width,height:900},javaScriptEnabled:scripted||mode==='live-unenhanced'});context.setDefaultTimeout(15000);context.setDefaultNavigationTimeout(15000);
   const page=await context.newPage();page.readerNoScript=!scripted;activePage=page;const errors=[];page.on('pageerror',e=>errors.push(String(e)));
   if(mode==='live-unenhanced')await context.addInitScript(()=>{window.ResizeObserver=undefined;});
   await context.route('**/*',route=>{const u=route.request().url();if((server&&u.startsWith(server.base))||u.startsWith('file:')||u.startsWith('data:'))return route.continue();result.external.push(u);return route.abort();});
   await installEntryObserver(page);
   if(scripted&&!c.work&&width===(config.widths||[1440])[0]){
    await page.goto(server.base+`?project=${c.project}&view=overview&locale=${c.locale||c.language}&language=${c.language}`);await settled(page);
    await page.screenshot({path:path.join(config.output,c.key+'-overview-entry.png')});
    await page.locator('.repository-reading-link').click();await settled(page);
    assert.equal(new URL(page.url()).searchParams.get('view'),'repository');
    assert.equal(new URL(page.url()).searchParams.get('project'),c.project);
    assert.equal(await renderedProjectShell(page).locator('.project-navigation a[aria-current=page]').getAttribute('data-destination'),'repository');
    write(c.key+'-overview-article.json',JSON.stringify({url:page.url(),project:c.project,actualEntry:true}));
   }
   await page.goto(live?address:pathToFileURL(c.offline).href+'#'+(c.work?'work-'+c.work:'repository-explanation'));if(page.readerNoScript)await delay(200);else await page.evaluate(()=>document.fonts.ready);await settled(page);
   const prefix=`${c.key}-${width}-${mode}`;await page.screenshot({path:path.join(config.output,prefix+'-article-initial.png')});
   if(config.whole_result){const expected=JSON.parse(fs.readFileSync(config.reading_contract)).cases[c.key];assert.deepEqual(require('./reader_hierarchy.cjs').explanatoryObligations(await page.locator('.doc .unit-text').allTextContents(),expected),[],'actual document preserves source-derived explanatory mechanisms');}
   assert.deepEqual(await require('./reader_hierarchy.cjs').citationHierarchy(page),[],
    'whole declared corpus keeps compact article actions and exact accessible purpose/range');
   const projectNavigation=renderedProjectShell(page).locator('.project-navigation');
   if(live)assert.equal(await projectNavigation.locator('a[aria-current=page]').getAttribute('data-destination'),c.work?'work':'repository');
   else assert.equal(await projectNavigation.locator('a').count(),3);
   const figures=page.locator(`.admitted-diagram[data-reader-publication="${c.publication}"]`);assert.equal(await figures.count(),publicAnswers.diagrams.length,'whole exact declared publication figures, independently of other exported documents');
   if(c.diagram_ids)assert.ok(c.diagram_ids.length&&c.diagram_ids.every(id=>publicAnswers.diagrams.some(d=>d.id===id)),'requested real diagrams exist');
   for(const d of publicAnswers.diagrams.filter(d=>!c.diagram_ids||c.diagram_ids.includes(d.id))){
    // A tall figure's automatic "if needed" alignment centers its middle.
    // Ordinary vertical reading starts at its beginning; do not select, expand
    // or pan the canvas to manufacture a complete initial overview.
    const figure=page.locator(`.admitted-diagram[data-semantic-fingerprint="${d.semantic_fingerprint}"]`);await figure.evaluate(n=>n.scrollIntoView({block:'start'}));await settled(page);
    assert.equal(await figure.evaluate(n=>{const description=n.querySelector(':scope > .diagram-caption,:scope > .shared-diagram-basis'),visual=n.querySelector(':scope > .diagram-full-view');return !!description&&!!visual&&!!(description.compareDocumentPosition(visual)&Node.DOCUMENT_POSITION_FOLLOWING);}),true,'authored figure description comes before the visual');
    const baseKey=prefix+'-'+d.id;await page.screenshot({path:path.join(config.output,baseKey+'-initial.png')});
    await figure.screenshot({path:path.join(config.output,baseKey+'-figure.png')});
    const entry=await observeFigureEntry(figure,d);write(baseKey+'-entry.json',JSON.stringify(entry,null,2));assert.deepEqual(entry.errors,[],'ordinary figure entry and explicit graphical disclosure');
    assert.equal(await figure.getAttribute('data-reader-publication'),c.publication,'exact managed publication');
    const svg=figure.locator(':scope > .diagram-full-view svg');assert.equal(await svg.getAttribute('data-renderer'),config.renderer||'volicord-static-svg/23');
    if(scripted&&await svg.evaluate(n=>n.classList.contains('spatial-world'))){await figure.locator('[data-diagram-action=reset]').click();await figure.locator('[data-diagram-action=in]').click();}
    if(!scripted&&await svg.evaluate(n=>n.classList.contains('spatial-world'))){await figure.locator('.native-diagram-controls label').filter({has:page.locator('[data-native-scale=full]')}).click();assert.equal(await figure.locator('[data-native-scale=full]').isChecked(),true,'native full-scale reading precedes glyph checks');await settled(page);}
    const geometry=await inspectDiagram(svg,d,publicAnswers.prose);write(baseKey+'-geometry.json',JSON.stringify(geometry,null,2));assert.ok(geometry.errors.length===0,'independent glyph/path/meaning checks: '+geometry.errors.slice(0,3).map(e=>e.kind).join(', '));
    const routeFocus=await require('./diagram_focus.cjs').inspectRelationFocus(figure,d);write(baseKey+'-route-focus.json',JSON.stringify(routeFocus,null,2));assert.deepEqual(routeFocus.errors,[],'native relationship/condition focus identifies its exact route');
    const m=d.meaning,defaultElement=(m.relations||m.groups?.flatMap(g=>g.messages)||m.nodes||m.participants)[0];
    // Enumerate independently from the public semantic record, including roles
    // that have no standalone admitted element token (guards, owner, identifier).
    const inventory=[...(m.nodes||m.participants),...(m.relations||m.groups?.flatMap(g=>g.messages)||[]),
     ...(m.nodes||m.participants).filter(n=>n.identifier).map(n=>({id:n.id+':identifier',label:n.identifier})),
     ...(m.relations||[]).filter(r=>r.condition).map(r=>({id:r.id+':condition',label:r.condition})),
     ...(m.groups||[]).flatMap((g,i)=>g.condition?[{id:'guard:'+(i+1),label:g.condition}]:[]),
     ...(m.owner?[{id:'state:owner',label:m.owner}]:[])];
    const tasks=config.all_elements?inventory.map(e=>e.id):(c.elements?.[d.id]||[defaultElement.id]);assert.ok(tasks.length,'explicit evidence tasks cannot be empty');
    for(const [taskIndex,elementId] of tasks.entries()) {
    const semantic=inventory.find(e=>e.id===elementId);assert.ok(semantic,'declared exact element exists');
    const key=baseKey+(taskIndex?'-'+elementId:'');
    const label=semantic.label,unit=publicAnswers.prose[label.unit];const citationIndex=unit.citations.findIndex(q=>q.claim_start_byte<=label.start_byte&&q.claim_end_byte>=label.end_byte);assert.ok(citationIndex>=0,'covering admitted Source');
    const citation=unit.citations[citationIndex],expected=citationBytes(c,citation).toString('utf8');
    const figureId=await figure.getAttribute('id'),element=figure.locator(`a.diagram-element[id="${figureId}-${semantic.id}"]`),claimId=(await element.getAttribute('href')).slice(1),claim=page.locator(`[id="${claimId}"]`);
    await element.focus();await settled(page);const before=await element.evaluate(n=>({top:n.getBoundingClientRect().top,left:n.getBoundingClientRect().left,y:scrollY}));
    let implicitRequests=0;const countImplicit=request=>{if(new URL(request.url()).pathname==='/citation')implicitRequests++;};
    page.on('request',countImplicit);
    await page.keyboard.press('Enter');await settled(page);
    page.off('request',countImplicit);assert.equal(implicitRequests,0,'element selection alone fetches no Source');
    const exactLink=claim.locator(`a.evidence-link[href$="-c${citationIndex+1}"]`);
    const href=await exactLink.count()?await exactLink.getAttribute('href'):await claim.locator('a.evidence-link').first().getAttribute('href');
    const point=await citationPoint(page,href),pointId=await point.getAttribute('id');let returnPoint=point;
    if(scripted){
     assert.equal(await page.locator('body').getAttribute('data-source-open'),'false','local element description precedes explicit Source inspection');
     assert.equal(await page.locator('.source-point[data-selected=true]').count(),0);
     await claim.locator('a.evidence-link').first().click();
     await point.waitFor({state:'visible'});assert.equal(await point.getAttribute('data-reader-publication'),c.publication);
     assert.equal(await point.locator(':scope > .evidence-claim').textContent(),label.text,'selected heading is exact admitted action wording, without a generated prefix');
     assert.ok((await point.locator(':scope > .evidence-selection-context').innerText()).length,'qualified actor/order/guard context remains adjacent');
     if(publicAnswers.prose.some(u=>u.question==='Heading'))assert.equal(await point.locator(':scope > .point-title span').textContent(),publicAnswers.prose.find(u=>u.question==='Heading').text,'live question keeps this publication heading');
     assert.equal(await (await citationReady(point)).textContent(),expected,'complete exact cited bytes');
     assert.equal(await point.locator('xpath=..').getAttribute('aria-modal'),width<1200?'true':null,'whole evidence pane owns modality');
     assert.equal(await point.locator('.evidence-original').getAttribute('open'),null,'original wording deliberately disclosed');
     assert.equal(await page.locator('main').evaluate(n=>n.inert),false,'Source remains operable inside main');
     if(width>=1200){assert.equal(await page.locator('.doc').first().evaluate(n=>n.inert),false);}
     else {assert.equal(await renderedProjectShell(page).evaluate(n=>n.inert),true);}
    }else{
     await claim.locator('a.evidence-link').first().click();await settled(page);
     assert.equal(await (await nativeEvidenceContext(point)).locator(':scope > .evidence-claim').textContent(),label.text,'native selected heading keeps the same admitted wording');
     if(publicAnswers.prose.some(u=>u.question==='Heading'))assert.equal(await (await nativeEvidenceContext(point)).locator(':scope > .point-title span').textContent(),publicAnswers.prose.find(u=>u.question==='Heading').text,'native question keeps this publication heading');
     const opened=await openEmbeddedCode(point);assert.equal(await opened.textContent(),expected,'native/offline complete exact code');
     await returnFromEmbeddedCode(point);
    }
    await page.screenshot({path:path.join(config.output,key+'-code.png')});
    if(!scripted){
     const origin=await nativeEvidenceContext(point),chooser=origin.locator('.native-range-selector>summary');
     assert.equal(await origin.count(),1,'native claim origin is retained');
     assert.equal(await chooser.count(),unit.citations.filter(q=>q.claim_start_byte<=label.start_byte&&q.claim_end_byte>=label.end_byte).length>1?1:0,'native range choices reflect admitted covering citations');
     if(await chooser.count()){
      await chooser.click();const next=origin.locator('.native-range-links a:not([href="'+new URL(page.url()).hash+'"])').first();
      const nextHref=await next.getAttribute('href');await next.click();await settled(page);
      const nextPoint=await citationPoint(page,nextHref),n=Number(nextHref.match(/-c(\d+)$/)[1])-1,q=unit.citations[n];
      assert.equal(await nextPoint.getAttribute('data-source-id'),q.source_id,'native alternate exact Source');
      const alternate=citationBytes(c,q).toString('utf8');
      assert.equal('sha256:'+crypto.createHash('sha256').update(alternate).digest('hex'),q.range_sha256);
      assert.equal(await (await openEmbeddedCode(nextPoint)).textContent(),alternate,'native alternate complete bytes');
      await returnFromEmbeddedCode(nextPoint);returnPoint=nextPoint;
      await page.screenshot({path:path.join(config.output,key+'-alternate-code.png')});
     }
    }
    if(scripted)await page.keyboard.press('Escape');else {
      await (await nativeEvidenceContext(returnPoint)).locator('a.return:visible').click();
      assert.equal(new URL(page.url()).hash,'#'+figureId+'-'+semantic.id,'native exact diagram return');
    }await settled(page);
    if(scripted){
     assert.equal(await element.evaluate(n=>n===document.activeElement),true,'exact element focus return');const after=await element.evaluate(n=>({top:n.getBoundingClientRect().top,left:n.getBoundingClientRect().left}));write(key+'-return.json',JSON.stringify({before,after}));assert.ok(Math.abs(before.top-after.top)<3,'visible return after reflow');
     assert.equal(await page.locator('.source-point[data-selected]').count(),0);
     assert.equal(await renderedProjectShell(page).evaluate(n=>n.inert),false,'no stale modal inert state');
    }
    await page.screenshot({path:path.join(config.output,key+'-returned.png')});
    if(config.reading_controls&&scripted&&d===publicAnswers.diagrams[0]){
      const controls=await require('./evidence_interactions.cjs').readingControls(page,{figureId,elementId:figureId+'-'+semantic.id,width});write(key+'-reading-controls.json',JSON.stringify(controls));
    }
    if(config.interactions&&scripted&&d===publicAnswers.diagrams[0]){
      const interaction=await require('./evidence_interactions.cjs').inspect(page,context,{address,figureId,elementId:figureId+'-'+semantic.id,claimId,sourceId:pointId,width});write(key+'-interactions.json',JSON.stringify(interaction,null,2));
    }
    result.checks.push({case:c.key,diagram:d.id,element:semantic.id,width,mode,publication:c.publication,unit:label.unit,citation:citationIndex,code_bytes:Buffer.byteLength(expected),entry,geometry_errors:geometry.errors});
    }
    if(d.meaning.kind==='sequence'){
     const journey=await require('./sequence_views.cjs').inspect(page,figure,d,publicAnswers,{scripted,
      write:(name,value)=>write(baseKey+'-'+name+'.json',JSON.stringify(value,null,2)),
      screenshot:name=>page.screenshot({path:path.join(config.output,baseKey+'-'+name+'.png')}),settled:()=>settled(page)});
     result.checks.push({case:c.key,diagram:d.id,width,mode,view:'timeline',...journey});
    }
    // Restore ordinary entry before observing the next declared figure.
    await page.goto(live?address:pathToFileURL(c.offline).href+'#'+(c.work?'work-'+c.work:'repository-explanation'));await page.reload();await settled(page);
   }
   // A mixed Work has ordinary paragraph command evidence as well as diagrams.
   // Select each actual execution range through its article action and return.
   for(const [unitIndex,unit] of publicAnswers.prose.entries())for(const [citationIndex,q] of unit.citations.entries())if(q.use_kind==='observed_execution'){
    const point=page.locator(`.source-point[data-reader-publication="${c.publication}"][data-unit-index="${unitIndex}"][data-citation-index="${citationIndex}"]`);
    assert.equal(await point.count(),1);const pointId=await point.getAttribute('id'),origin=await point.getAttribute('data-origin');
    const action=page.locator(`.doc a.paragraph-evidence-action[data-origin="${origin}"]`).first();
    // Header synopsis evidence can live in its explicit original-wording disclosure.
    for(const disclosure of await action.locator('xpath=ancestor::details').all())if(!await disclosure.evaluate(n=>n.open))await disclosure.locator(':scope > summary').click();
    await action.click();await settled(page);
    if(scripted){
     const picker=page.locator('.source-point[data-selected] .evidence-choice-picker select');
     await picker.selectOption('#'+pointId);await settled(page);
     assert.equal(await (await citationReady(point)).textContent(),citationBytes(c,q).toString('utf8'));
     await page.keyboard.press('Escape');await settled(page);
     assert.equal(await action.evaluate(n=>n===document.activeElement),true,'execution evidence returns to its exact paragraph action');
    }else{
     await page.goto((live?address:pathToFileURL(c.offline).href)+'#'+pointId);await settled(page);
     assert.equal(await (await openEmbeddedCode(point)).textContent(),citationBytes(c,q).toString('utf8'));
     const back=point.locator(':scope > .point-bar a.return');assert.equal(await back.getAttribute('href'),'#'+origin);await back.focus();await back.press('Enter');
     assert.equal(await page.evaluate(id=>document.activeElement?.id===id,origin),true,'native execution evidence returns to its exact paragraph');
    }
    result.checks.push({case:c.key,width,mode,unit:unitIndex,citation:citationIndex,field:q.field,source:q.source_id,code_bytes:Buffer.byteLength(citationBytes(c,q))});
   }
   assert.deepEqual(errors,[],'Product script errors');await context.close();activePage=null;
  }
  await server?.stop();server=null;
 }
 assert.deepEqual(result.external,[]);result.outcome='passed';
 }catch(error){result.error=String(error);if(activePage&&!activePage.isClosed()){result.url=activePage.url();result.focus=await activePage.evaluate(()=>document.activeElement?.outerHTML.slice(0,2000)).catch(()=>null);await activePage.screenshot({path:path.join(config.output,'failure.png')}).catch(()=>{});}throw error;
 }finally{await browser?.close();await server?.stop();write('result.json',JSON.stringify(result,null,2));}
}
module.exports={run};
