// Real Viewer response chunks through a local transport gate. The shell is
// forwarded immediately; only later bytes are held. No generated page fixture.
const fs=require('node:fs'),path=require('node:path'),http=require('node:http'),assert=require('node:assert/strict'),crypto=require('node:crypto');
const {execFileSync}=require('node:child_process');
const {createOutput}=require('../../viewer-design/product_review_controls.cjs');
const config=JSON.parse(fs.readFileSync(process.argv[2]));createOutput(config.output);
const hash=b=>crypto.createHash('sha256').update(b).digest('hex');
const result={outcome:'failed',conditions:[],requests:[],human_acceptance:'unobserved'};
let viewer,browser,proxy,active,gate=null,startupFailure;
const {bounded,runtimeRows,startViewer,finishViewer}=require('./navigation_test_support.cjs');
function newGate(){
 let arrive;const g={released:false,buffer:[],started:performance.now(),arrival:new Promise(r=>arrive=r),arrive};
 g.completed=new Promise(resolve=>g.complete=resolve);
 g.arrive=arrive;g.release=()=>{g.released=true;for(const b of g.buffer)g.response.write(b);g.buffer=[];if(g.ended)g.response.end();};
 return g;
}
async function capturePendingFrame(context,page,destination){
 // Playwright's normal screenshot waits for document.fonts.ready. The test
 // deliberately holds the rest of the document until this frame is captured.
 const session=await context.newCDPSession(page);
 try{
  const {data}=await session.send('Page.captureScreenshot',{format:'png',captureBeyondViewport:false});
  fs.writeFileSync(destination,Buffer.from(data,'base64'));
 }finally{await session.detach();}
}
async function main(){
 try{
  result.candidate=execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim();result.diff_sha256=hash(execFileSync('git',['diff','HEAD','--','rebuild']));result.driver_sha256=hash(fs.readFileSync(__filename));result.navigation_support_sha256=hash(fs.readFileSync(require.resolve('./navigation_test_support.cjs')));result.viewer_sha256=hash(fs.readFileSync(config.viewer));result.config_sha256=hash(fs.readFileSync(process.argv[2]));
  const before=runtimeRows(config.runtime);
  viewer=await startViewer(config.viewer,config,{args:['--view','work','--locale','ko','--language','ko'],startupTimeout:30000});
  const upstream=new URL(viewer.address);
  proxy=http.createServer((request,response)=>{
   const initial=request.headers['sec-fetch-mode']==='navigate'&&request.headers['sec-fetch-dest']==='document';const g=initial?gate:null;
   const headers={...request.headers,host:upstream.host};if(headers.origin)headers.origin=upstream.origin;
   result.requests.push({path:request.url,method:request.method,destination:request.headers['sec-fetch-dest']});
   const forward=http.request(new URL(request.url,upstream),{method:request.method,headers},incoming=>{
    response.writeHead(incoming.statusCode,incoming.headers);
    let prefix=Buffer.alloc(0),sent=false;
    incoming.on('data',bytes=>{
     if(g?.truncated)return;
     if(!g){response.write(bytes);return;}
     if(!sent){prefix=Buffer.concat([prefix,bytes]);const marker=Buffer.from(g.beforeScript?'<script data-viewer-reading>':'<div data-initial-content>'),at=prefix.indexOf(marker);if(at<0)return;
      const end=g.beforeScript?at:at+marker.length;response.write(prefix.subarray(0,end));sent=true;g.response=response;g.shell_ms=performance.now()-g.started;g.arrive();
      if(prefix.length>end)g.buffer.push(prefix.subarray(end));prefix=null;
     }else if(g.released)response.write(bytes);else g.buffer.push(bytes);
    });
    incoming.on('end',()=>{if(!g){response.end();return;}g.ended=true;g.upstream_complete_ms=performance.now()-g.started;g.complete();if(!sent){response.end(prefix);g.arrive();}else if(g.released)response.end();});
    incoming.on('error',()=>{if(!response.writableEnded)response.destroy();});
   });
   forward.on('error',()=>{if(!response.headersSent)response.writeHead(502);if(!response.writableEnded)response.end();});request.pipe(forward);
  });await new Promise(r=>proxy.listen(0,'127.0.0.1',r));const base='http://127.0.0.1:'+proxy.address().port+'/';
  result.transport='local proxy forwards real shell and holds later bytes; Host/Origin rewritten to the owned upstream authority';
  browser=await require(config.playwright).chromium.launch({executablePath:config.chromium,args:['--no-sandbox'],env:{...process.env,FONTCONFIG_FILE:config.fontconfig}});
  const target=(view,locale,work,fragment='',query={})=>{const u=new URL(base);const q={locale,language:locale,...query};if(view)q.view=view;if(work)q.work=work;u.search=new URLSearchParams(q);u.hash=fragment;return u.href;};
  async function journey(name,{view,locale='ko',work,width=1440,scripted=true,reduce=false,fragment='',query,reload=false,truncate=false,beforeScript=false,reloadWhilePending=false,pendingFocus,deliveredFocus,pendingDrawer=false,lateFailure=false},reuse){
   const context=reuse?.context||await browser.newContext({javaScriptEnabled:scripted,...(reduce?{reducedMotion:'reduce'}:{})});context.setDefaultTimeout(30000);
   if(!reuse)await context.route('**/*',r=>r.request().url().startsWith(base)?r.continue():r.abort());
   const page=reuse?.page||await context.newPage();active=page;await page.setViewportSize({width,height:900});
   const errors=[];page.on('pageerror',e=>errors.push(e.message));gate=newGate();const g=gate;g.beforeScript=beforeScript;const url=target(view,locale,work,fragment,query);let settled=false;
   const navigation=(reload?page.reload():page.goto(url)).then(response=>{settled=true;return response;});
   // The gated checks run before awaiting navigation. Preserve their first
   // failure and observe a rejected navigation when the gate is released.
   navigation.catch(()=>{});
   await bounded(g.arrival,'initial shell did not arrive');await page.locator('.page-loading-spinner').waitFor();
   assert.equal(settled,false,'the document is still loading while its animation is already visible');
   assert.equal(await page.locator('[data-reader-publication],[data-citation-url]').count(),0,'no old or premature body/source meaning');
   assert.equal(await page.locator('body').getAttribute('data-reader-enhanced'),null,'reader initialization waits for the whole response');
   const initialReload=page.locator('.initial-recovery a[data-native-navigation]');
   const enhancedShell=scripted&&!beforeScript;
   if(enhancedShell)await page.locator('body[data-initial-enhanced=true]').waitFor({state:'attached'});
   assert.equal(await initialReload.isVisible(),true,'the initially delivered frame offers recovery');
   assert.equal(await page.locator('[data-native-reload-note]:visible').count(),enhancedShell?0:1,'the native hint follows actual initialization');
   if(enhancedShell){
    assert.equal(await initialReload.getAttribute('href'),url,'enhanced recovery keeps the actual address');
   }else{
    const target=new URL(await initialReload.getAttribute('href'),base);
    assert.equal(target.searchParams.get('project'),config.project);
    assert.equal(target.searchParams.get('language'),locale);
    if(work)assert.equal(target.searchParams.get('work'),work);
   }
   const pendingReturn=page.locator('.page-loading .breadcrumb a[href]');
   const returnAddress=await pendingReturn.count()?await pendingReturn.evaluate(link=>link.href):null;
   if(pendingDrawer){
    await page.locator('.mobile-header').focus();
    await page.keyboard.press('Enter');
    await page.locator('.project-shell[open]').waitFor({state:'attached'});
   }
   if(pendingFocus)await page.locator(pendingFocus).focus();
   if(enhancedShell&&!truncate&&!reloadWhilePending)await page.evaluate(()=>window.initialLive=document.querySelector('#page-navigation-status'));
   const sample=()=>page.locator('.page-loading-spinner').evaluate(n=>({reduce:matchMedia('(prefers-reduced-motion: reduce)').matches,animation:getComputedStyle(n).animationName,transform:getComputedStyle(n).transform,time:n.getAnimations()[0]?.currentTime}));
   const first=await sample();await page.waitForTimeout(230);const second=await sample();
   if(first.reduce)assert.equal(first.animation,'none');else assert(first.transform!==second.transform&&second.time>first.time,'first-entry CSS animation advances before body completion');
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1));
   await capturePendingFrame(context,page,path.join(config.output,name+'-loading.png'));
   let response;
   if(reloadWhilePending){
    gate=null;
    const recovery=page.waitForNavigation();
    // A held main document can defer Playwright's normal click for fonts.
    await initialReload.focus();
    await page.keyboard.press('Enter');
    response=await recovery;
   }else if(lateFailure){
    // Hold actual shell bytes, then deliver a controlled late 422 body. The
    // Rust HTTP test separately verifies the renderer's genuine 422 envelope.
    await bounded(g.completed,'late failure transport');
    const original=Buffer.concat(g.buffer).toString();
    const rewritten=original.replace(/<template data-initial-head>.*?<\/template>/s,'')
     .replace(/(<main\b[^>]*>).*?(<\/main>)/s,'$1<section data-navigation-error role="alert"><h1>Could not load this page</h1><button data-retry-page hidden>Try again</button><a data-native-navigation href="/">Reload</a></section>$2')
     .replace('data-initial-status="200"','data-initial-status="422"');
    assert.match(rewritten,/data-initial-status="422"/);
    g.buffer=[rewritten];g.release();
    response=await navigation;
   }else{
    if(truncate){g.truncated=true;g.response.end();g.released=true;g.buffer=[];}else g.release();
    response=await navigation;
   }
   assert.equal(response.status(),200);assert.equal(response.headers()['transfer-encoding'],'chunked');
   if(truncate){
    gate=null;
    if(enhancedShell){
     await page.locator('.page-navigation-error').waitFor();await page.locator('[data-retry-page]').click();await page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true'&&!document.querySelector('.page-navigation-error,.page-loading'));
    }else{
     assert.equal(await initialReload.isVisible(),true,'an interrupted native response keeps its reload link');
     if(beforeScript)assert.equal(await page.locator('script[data-viewer-reading]').count(),0,'the connection ended before the bundle');
     assert.equal(await page.locator('[data-native-reload-note]:visible').count(),1,'script-free recovery explains exact browser reload');
     await capturePendingFrame(context,page,path.join(config.output,name+'-interrupted.png'));
     if(fragment)assert.equal((await page.reload()).status(),200);
     else{
      const recovery=page.waitForNavigation();await initialReload.press('Enter');
      assert.equal((await recovery).status(),200);
     }
     assert.equal(new URL(page.url()).searchParams.get('work'),work);
    }
   }
   assert.equal(await page.locator('.page-loading:visible,.initial-recovery:visible').count(),0);
   assert.equal(await page.locator('#viewer-content').count(),1);
   assert.equal(await page.locator('script[data-viewer-reading]').count(),1);
   if(scripted){assert.equal(await page.locator('body').getAttribute('data-reader-enhanced'),'true');assert.equal(await page.locator('[data-initial-content]').count(),0);}
   else assert.equal(await page.locator('body').getAttribute('data-reader-enhanced'),null);
   const heading=page.locator('#viewer-content h1').first();assert(await heading.isVisible(),'the final native document is visible');
   if(enhancedShell&&!truncate&&!reloadWhilePending){
    const status=await page.evaluate(()=>({
     retained:window.initialLive===document.querySelector('#page-navigation-status'),
     text:document.querySelector('#page-navigation-status')?.textContent
    }));
    assert(status.retained,'stream completion updates the existing live region');
    assert.match(status.text,lateFailure?/^Could not load this page$/:locale==='ko'?/불러왔습니다$/:/Loaded$/);
   }
   if(deliveredFocus)assert(await page.locator(deliveredFocus).evaluate(node=>node===document.activeElement));
   if(pendingDrawer){
    assert.equal(await page.locator('.project-shell[open] .project-rail[aria-modal=true]').count(),1);
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('.project-shell[open]').count(),0);
    assert(await page.locator('.mobile-header').evaluate(node=>node===document.activeElement));
   }
   if(returnAddress&&!lateFailure){
    assert.equal(await page.locator('.doc .breadcrumb a').evaluate(link=>link.href),returnAddress,'initial and delivered Work/Repository breadcrumbs share the exact return');
    if(query?.from==='list'){
     const selected=new URL(returnAddress);
     assert.equal(selected.hash,'#row-'+work);
     assert.equal(selected.searchParams.get('q'),query.q);
     assert.equal(selected.searchParams.get('page'),String(Number(query.page)));
     assert.equal(selected.searchParams.get('sort'),query.sort);
     assert.equal(selected.searchParams.get('state'),query.state);
     assert.equal(selected.searchParams.get('basis'),query.basis);
    }
   }
   if(fragment){assert.equal(new URL(page.url()).hash,'#'+fragment);assert(await page.locator('[id="'+fragment+'"]').isVisible(),'exact deep fragment survives first entry');}
   assert.equal(await page.locator('body').getAttribute('data-requested-language'),locale,'streamed and ordinary reading retain the requested language');
   assert.deepEqual(errors,[]);result.conditions.push({name,scripted,reduce:first.reduce,locale,width,shell_ms:g.shell_ms,upstream_complete_ms:g.upstream_complete_ms});gate=null;console.log(name);
   return{context,page};
  }
  async function workHistory(name,first,second,{reuseTitle=false}={}){
   const context=await browser.newContext({viewport:{width:390,height:900}});
   context.setDefaultTimeout(30000);
   const page=await context.newPage();active=page;
   const mounted=()=>page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true'&&!document.querySelector('.page-loading,.page-navigation-error'));
   const heading=page.locator('#viewer-content .doc-head h1');
   const deliveredTitle=()=>heading.evaluate(node=>({
    text:node.innerText,published:node.dataset.titleBasis==='generated-interpretation'
   }));
   await page.goto(first);await mounted();const firstTitle=await deliveredTitle();
   // Honour both links through the installed reader without relying on a
   // particular publication having authored a link to the other destination.
   await page.evaluate(href=>{
    const link=document.createElement('a');link.href=href;link.textContent='Open the test destination';
    document.getElementById('viewer-content').prepend(link);
   },second);
   await page.getByText('Open the test destination',{exact:true}).click();
   await mounted();const secondTitle=await deliveredTitle();
   for(const [direction,destination,title] of [['back',first,firstTitle],['forward',second,secondTitle]]){
    const reusePublishedTitle=reuseTitle&&title.published;
    let arrive,release;
    const arrived=new Promise(resolve=>arrive=resolve),held=new Promise(resolve=>release=resolve);
    await context.route(destination,async route=>{arrive(route.request());await held;await route.continue();},{times:1});
    try{
     await (direction==='back'?page.goBack():page.goForward());
     const request=await bounded(arrived,'history document request unavailable');
     assert.equal(request.isNavigationRequest(),false,'history uses the enhanced reader');
     const loading=page.locator('.page-loading');await loading.waitFor();
     assert.equal(await loading.locator('.work-identifier code').textContent(),new URL(destination).searchParams.get('work'));
     if(reusePublishedTitle)assert.equal(await loading.locator('h1').textContent(),title.text,'matching Work keeps its published title');
     else assert.equal(await loading.locator('h1 .loading-title-placeholder').count(),1,'unknown, different Work or different-language titles need a placeholder');
     await capturePendingFrame(context,page,path.join(config.output,name+'-'+direction+'-loading.png'));
    }finally{release();}
    await mounted();assert.deepEqual(await deliveredTitle(),title,'the response supplies the selected document title');
    result.conditions.push({name:name+'-'+direction,scripted:true,width:390,publishedTitleReused:reusePublishedTitle});
   }
   await context.close();
  }
  for(const locale of ['ko','en'])for(const view of ['overview','work','detail','repository']){
   const item=await journey(view+'-'+locale,{view:view==='detail'?'work':view,locale,work:view==='detail'?config.work:undefined,width:locale==='ko'?390:1440});await item.context.close();
  }
  const defaults=await journey('default-view',{view:null});await journey('reload',{view:null,reload:true},defaults);await defaults.context.close();
  const native=await journey('native-work',{view:'work',work:config.work,scripted:false});
  const point=await native.page.locator('.source-point').first().getAttribute('id');await native.context.close();
  const deep=await journey('native-deep-fragment',{view:'work',work:config.work,scripted:false,fragment:point,width:390});await deep.context.close();
  const exactQuery={from:'list',q:"테스트 !'()* % +",page:'01',sort:'oldest',state:'open',basis:'sha256:'+'b'.repeat(64)};
  const scopedEntry=await journey('list-context-initial-return',{view:'work',work:config.work,query:exactQuery,width:390});await scopedEntry.context.close();
  const pendingReload=await journey('enhanced-pending-reload-fragment',{view:'work',work:config.work,fragment:point,width:390,reloadWhilePending:true});await pendingReload.context.close();
  const nativeExactReload=await journey('native-incomplete-browser-reload-fragment',{view:'work',work:config.work,scripted:false,fragment:point,width:390,truncate:true});await nativeExactReload.context.close();
  const beforeBundle=await journey('truncated-before-bundle-fragment',{view:'work',work:config.work,fragment:point,width:390,truncate:true,beforeScript:true});await beforeBundle.context.close();
  for(const [name,pendingFocus,deliveredFocus,lateFailure] of [
   ['reload-focus-to-content','.initial-recovery a','#viewer-content',false],
   ['breadcrumb-focus-to-breadcrumb','.page-loading .breadcrumb a','.doc .breadcrumb a',false],
   ['chrome-focus-to-chrome','.mobile-header','.mobile-header',false],
   ['late-failure-focus-to-retry','.initial-recovery a','[data-retry-page]',true]
  ]){
   const item=await journey(name,{view:'work',work:config.work,locale:'en',width:390,pendingFocus,deliveredFocus,lateFailure});await item.context.close();
  }
  // The desktop brand and Overview link lead to the same URL. Keep focus on
  // the exact navigation control used while the document was pending.
  const overviewLink='.project-navigation a[data-destination=overview]';
  const navigationFocus=await journey('desktop-navigation-focus-to-same-control',{
   view:'work',work:config.work,locale:'en',pendingFocus:overviewLink,deliveredFocus:overviewLink
  });
  await navigationFocus.context.close();
  const drawerFocus=await journey('mobile-drawer-focus-to-same-control',{
   view:'work',work:config.work,locale:'en',width:390,
   pendingFocus:overviewLink,deliveredFocus:overviewLink,pendingDrawer:true
  });
  await drawerFocus.context.close();
  const repository=await journey('native-repository',{view:'repository',locale:'en',scripted:false});await repository.context.close();
  const reduced=await journey('reduced-motion',{view:'overview',reduce:true});await reduced.context.close();
  const incomplete=await journey('incomplete-response-retry',{view:'work',work:config.work,truncate:true});await incomplete.context.close();
  const nativeIncomplete=await journey('native-incomplete-response-reload',{view:'work',work:config.work,scripted:false,width:390,truncate:true});await nativeIncomplete.context.close();
  const scopedWork=(locale,work)=>{
   const url=new URL(target('work',locale,work));url.searchParams.set('project',config.project);return url.href;
  };
  const first=scopedWork('ko',config.work),inList=new URL(first);
  inList.searchParams.set('from','list');
  await workHistory('same-work-history',first,inList.href,{reuseTitle:true});
  await workHistory('language-history',first,scopedWork('en',config.work));
  if(config.history_work)await workHistory('different-work-history',first,scopedWork('ko',config.history_work));
  for(const locale of ['ko','en']){
   const context=await browser.newContext();
   const page=await context.newPage();active=page;
   await page.goto(scopedWork(locale,config.work));
   await page.locator('body[data-reader-enhanced=true]').waitFor({state:'attached'});
   const missing=scopedWork(locale,'0'.repeat(32));
   await page.evaluate(href=>{
    const link=document.createElement('a');link.href=href;link.textContent='Open missing Work';
    document.getElementById('viewer-content').prepend(link);
   },missing);
   const response=page.waitForResponse(reply=>reply.url()===missing);
   await page.getByText('Open missing Work',{exact:true}).press('Enter');
   assert.equal((await response).status(),404);
   const heading=page.locator('.page-not-found h1');
   const message=locale==='ko'?'작업을 이용할 수 없습니다':'Work unavailable';
   assert.equal(await heading.textContent(),message);
   const announcement=page.locator('#page-navigation-status[aria-live=polite]');
   assert.equal(await announcement.textContent(),message);
   result.conditions.push({name:'missing-work-announcement-'+locale,scripted:true});
   await context.close();
  }
  assert.equal(runtimeRows(config.runtime),before,'initial reads, completion and retry preserve canonical, Derived, provider and retention rows');result.get_state_unchanged=true;result.outcome='passed';
 }catch(error){startupFailure=error;result.error=error.stack||String(error);await active?.screenshot({path:path.join(config.output,'failure.png'),timeout:2000}).catch(()=>{});throw error;}
 finally{await browser?.close();if(gate?.response&&!gate.response.writableEnded)gate.response.destroy();if(proxy)await new Promise(r=>proxy.close(r));result.listener=await finishViewer(config.output,viewer,startupFailure);fs.writeFileSync(path.join(config.output,'result.json'),JSON.stringify(result,null,2)+'\n',{flag:'wx'});}
 console.log(JSON.stringify({outcome:result.outcome,conditions:result.conditions.length}));
}
main().catch(error=>{console.error(error);process.exitCode=1;});
