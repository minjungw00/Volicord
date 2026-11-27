// Read-only exact Product article review. No generation or semantic/human verdict.
const fs = require('node:fs'), path = require('node:path'), assert = require('node:assert/strict');
const {spawnSync, execFileSync} = require('node:child_process');
const {runtimeDumpArgs,startViewer}=require('./navigation_test_support.cjs');
const {pathToFileURL} = require('node:url'), crypto = require('node:crypto');
const {sourceTasks,criticalLink,criticalPoint,citationResponse,criticalBytes,citationPoint,nativeEvidenceContext}=require('../../viewer-design/product_review_controls.cjs');
const config = JSON.parse(fs.readFileSync(process.argv[2]));
const {chromium} = require(config.playwright);
const digest = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
fs.mkdirSync(config.output, {recursive:false});
const result = {candidate:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),
  diff_sha256:digest(execFileSync('git',['diff','HEAD','--','rebuild'])),
  viewer_sha256:digest(fs.readFileSync(config.viewer)),driver_sha256:digest(fs.readFileSync(__filename)),
  navigation_support_sha256:digest(fs.readFileSync(require.resolve('./navigation_test_support.cjs'))),
  semantic_approval:'not_established',human_acceptance:'pending',checks:[],processes:[]};
function command(label, binary, args) {
  const p = spawnSync(binary,args,{encoding:'utf8',timeout:60000,maxBuffer:16 * 1024 * 1024});
  fs.writeFileSync(path.join(config.output,label+'.stdout'),p.stdout||'');
  fs.writeFileSync(path.join(config.output,label+'.stderr'),p.stderr||'');
  result.processes.push({label,binary,args,exit_code:p.status,signal:p.signal,error:p.error?.message});
  assert.equal(p.status,0,label+': '+(p.error?.message || p.stderr)); return p.stdout;
}
function state(c,label) {
  return command(label,'python3',runtimeDumpArgs(c.runtime));
}
async function serve(c) {
  const server=await startViewer(config.viewer,c);
  return {address:server.address,async stop(){
    const {code,signal,stdout,stderr}=await server.stop();
    fs.writeFileSync(path.join(config.output,c.key+'-viewer.stderr'),stderr);
    fs.writeFileSync(path.join(config.output,c.key+'-viewer.stdout'),stdout);
    result.processes.push({label:c.key+'-viewer',exit_code:code,signal,termination:'explicit cleanup'});
  }};
}
async function inspect(page,c,qa,url,width,mode,language) {
  const response=await page.goto(url);if(mode==='live')assert.equal(response.status(),200);
  const doc=page.locator(`[id="work-${c.work}"] .doc`).first();await doc.waitFor();
  const nav=doc.locator('.document-nav');assert.equal(await nav.count(),1);
  const primary=qa.sections.filter(section=>section.layer==='article');
  for(const s of primary.filter(s=>s.heading_index!==null)) {
    const text=qa.prose[s.heading_index].text.trim().replace(/`([^`\n]+)`/g,'$1');
    const link=nav.locator('a').filter({hasText:text});assert.equal(await link.count(),1);
    if(!await nav.evaluate(n=>n.open))await nav.locator(':scope > summary').click();
    const fragment=await link.getAttribute('href');
    await link.focus();await page.keyboard.press('Enter');await page.waitForURL(u=>u.hash===fragment);
    const target=page.locator(`[id="${fragment.slice(1)}"]`);
    assert.equal(await target.evaluate(n=>n.tagName),'H3','contents targets the authored heading below its reading group');
    assert.equal(await target.textContent(),text);
    assert.equal(await target.evaluate(n=>document.activeElement===n),true,'authored section has native fragment focus');
    const geometry=await target.evaluate(n=>({top:n.getBoundingClientRect().top,bottom:document.querySelector('.doc .document-nav').getBoundingClientRect().bottom}));
    assert.ok(geometry.top>=geometry.bottom-2,'sticky controls do not cover heading');
    await page.reload();assert.equal(await target.textContent(),text,'direct fragment survives reload');
  }
  // Check the original positions through the admitted unit anchors. The
  // display groups have their own order, and code spans and links format text.
  for(const [group,sections] of [['work',primary],['checks',qa.sections.filter(s=>s.layer!=='article')]]) {
    const indices=sections.flatMap(section=>[
      ...(section.heading_index===null?[]:[section.heading_index]),...section.unit_indices
    ]);
    const units=await doc.locator(`[data-reading-group="${group}"] .article-section .unit > .unit-text`)
      .evaluateAll((nodes,publication)=>nodes
        .filter(n=>n.closest('[data-reader-publication]')?.dataset.readerPublication===publication)
        .map(node=>({number:Number(node.parentElement.id.split('-p').at(-1)),question:node.dataset.question,text:node.textContent})),
      qa.provenance.publication_id);
    assert.deepEqual(units.map(unit=>[unit.number,unit.question]),indices.map(index=>[index+1,qa.prose[index].question]),
      'each reading group retains exact admitted units and their relative order');
    for(const [position,index] of indices.entries()){
      const {question,text}=qa.prose[index];
      const hasFormatting=['`','[','|'].some(mark=>text.includes(mark));
      if(question!=='SectionHeading'&&!hasFormatting)assert.equal(units[position].text,text);
    }
  }
  for(const [role,selector] of [['Verification','.verification-reading'],['Limits','.limits-section']]) {
    const nodes=doc.locator(`[data-reading-group="checks"] .article-section [data-question="${role}"]`);
    assert.equal(await nodes.count(),qa.prose.filter(u=>u.question===role).length);
    assert(await nodes.evaluateAll((units,boundary)=>units.every(unit=>unit.closest(boundary)),selector));
  }
  assert.equal(await doc.locator('.doc-head p.lead').count(),1,'one article lead');
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),'no ordinary overflow');
  if (width <= 390) {
    for (const example of await doc.locator('.authored-example').all()) {
      assert.ok(await example.evaluate(n => n.scrollWidth <= n.clientWidth + 1),
        'authored examples fit the mobile article width');
    }
  }
  await page.goto(url);await page.screenshot({path:path.join(config.output,`${c.key}-${language}-${width}-${mode}.png`)});
  const tasks=sourceTasks(c,'work',qa,language);
  for(const task of tasks) {
    const section=qa.sections.find(candidate=>candidate.unit_indices.includes(task.unit_index));
    assert.ok(section,'critical Source belongs to an admitted article section');
    const group=section.layer==='article'?'work':'checks';
    const evidence=await criticalLink(doc.locator(`:scope > [data-reading-group="${group}"]`),task);
    const origin=await evidence.getAttribute('data-origin'),fragment=await evidence.getAttribute('href');
    const pending=mode==='live'?citationResponse(page,task,0):null;
    await evidence.focus();await page.keyboard.press('Enter');
    const point=await citationPoint(page,fragment);await point.waitFor();
    await criticalPoint(point,task);
    await criticalBytes(page,point,task,mode==='offline',pending);
    await page.screenshot({path:path.join(config.output,`${c.key}-${language}-${width}-${mode}-code.png`)});
    if(mode==='live') {
      assert.equal(await doc.evaluate(n=>n.inert),width<1200);
      assert.equal(await point.evaluate(n=>n.closest('.appendix').getAttribute('aria-modal')),width<1200?'true':null);
      await page.keyboard.press('Escape');
    } else {await (await nativeEvidenceContext(point)).locator('a.return').focus();await page.keyboard.press('Enter');}
    await page.waitForURL(u=>u.hash==='#'+origin);
    // Live inspection restores the exact activating control. Script-free native
    // fragments focus the originating claim, whose anchor is the return target.
    await page.waitForFunction(({origin,fragment,live})=>live
      ? document.activeElement?.getAttribute('data-origin')===origin&&document.activeElement?.getAttribute('href')===fragment
      : document.activeElement?.id===origin,{origin,fragment,live:mode==='live'});
    if(mode==='live')assert.equal(await evidence.evaluate(n=>document.activeElement===n),true,'exact Source trigger return');
    else assert.equal(await page.evaluate(()=>document.activeElement.id),origin,'exact offline claim return');
    await page.goBack();await page.waitForURL(url=>url.hash===fragment);
    await page.goForward();await page.waitForURL(url=>url.hash==='#'+origin);
  }
  if(mode==='offline')assert.equal(await page.locator('script,form').count(),0);
  const ids=await page.locator('[id]').evaluateAll(ns=>ns.map(n=>n.id));assert.equal(ids.length,new Set(ids).size);
  result.checks.push({case:c.key,language,width,mode,authored_sections:primary.filter(s=>s.heading_index!==null).length,status:'passed'});
}
(async()=>{
  const browser=await chromium.launch({executablePath:config.chromium,headless:true,args:['--no-sandbox','--disable-dev-shm-usage'],env:{...process.env,...(config.fontconfig?{FONTCONFIG_FILE:config.fontconfig}:{})}});
  result.browser_version=browser.version();
  try {
    for(const c of config.cases) {
      const before=state(c,c.key+'-state-before');const live=await serve(c);
      try {for(const language of ['en','ko']) {
        const raw=command(c.key+'-status-'+language,config.cli,['--runtime',c.runtime,'--project',c.project,'--json','status','--language',language]);
        const status=JSON.parse(raw);const qa=status.work_history.find(w=>w.work_item_id===c.work).answers;
        assert.equal(qa.explanation_state,'current');
        const snapshot=path.join(config.output,c.key+'-'+language+'.html');
        command(c.key+'-export-'+language,config.viewer,['--runtime',c.runtime,'--project',c.project,'--language',language,'--locale',language,'--snapshot',snapshot]);
        for(const width of [1440,1024,768,390,320])for(const mode of ['live','offline']) {
          const ctx=await browser.newContext({viewport:{width,height:900},javaScriptEnabled:mode==='live'});
          try {const page=await ctx.newPage();await inspect(page,c,qa,mode==='live'?`${live.address}?view=work&work=${c.work}&locale=${language}&language=${language}`:pathToFileURL(snapshot).href+'#work-'+c.work,width,mode,language);}
          finally {await ctx.close();}
        }
      }} finally {await live.stop();}
      assert.equal(state(c,c.key+'-state-after'),before,'GET/navigation/Source/export leave logical stores unchanged');
    }
    result.status='passed';
  } finally {await browser.close();}
})().catch(error=>{result.status='failed';result.error=error.stack;process.exitCode=1;}).finally(()=>{
  fs.writeFileSync(path.join(config.output,'result.json'),JSON.stringify(result,null,2));
  console.log(JSON.stringify({status:result.status,checks:result.checks.length,error:result.error}));
});
