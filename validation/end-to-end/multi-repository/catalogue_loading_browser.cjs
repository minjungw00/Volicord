// Real authoritative list GETs with held delivery; no replacement catalogue data.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {createOutput}=require('../../viewer-design/product_review_controls.cjs');
const config=JSON.parse(fs.readFileSync(process.argv[2]));createOutput(config.output);
const result={outcome:'failed',checks:[],human_acceptance:'unobserved'};let viewer,browser,active,startupFailure;const releases=[];
const {bounded,browserRunIdentity,pinBrowserExecutables,runtimeRows,startViewer,finishViewer}=require('./navigation_test_support.cjs');
(async()=>{try{
 Object.assign(config,pinBrowserExecutables(config));
 Object.assign(result,browserRunIdentity({driver:__filename,config:process.argv[2],viewer:config.viewer,cli:config.cli}));
 const before=runtimeRows(config.runtime);
 viewer=await startViewer(config.viewer,config,{startupTimeout:30000});
 const base=viewer.address;
 browser=await require(config.playwright).chromium.launch({executablePath:config.chromium,args:['--no-sandbox'],env:{...process.env,FONTCONFIG_FILE:config.fontconfig}});
 const expected=(odd=false)=>Object.entries(config.ids).filter(([k])=>Number(k.slice(8))%2===(odd?1:0)).sort(([a],[b])=>a.localeCompare(b)).map(([,v])=>v);
 for(const locale of ['ko','en'])for(const width of config.widths||[390,768,1440]){
  const context=await browser.newContext({viewport:{width,height:900}});context.setDefaultTimeout(10000);await context.route('**/*',r=>r.request().url().startsWith(base)?r.continue():r.abort());const page=await context.newPage();active=page;const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const url=new URL(base);url.search=new URLSearchParams({project:config.project,view:'work',locale,language:'en'});await page.goto(url.href);await page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true');
  const rememberCatalogue=()=>page.evaluate(()=>window.keptCatalogue={form:document.querySelector('.catalog-controls'),search:document.querySelector('#work-search'),sort:document.querySelector('select[name=sort]'),filters:document.querySelector('.status-filters'),header:document.querySelector('.catalogue-page .page-header'),sideFilters:[...document.querySelectorAll('.status-side-link:not([data-state=open],[data-state=superseded])')],rail:document.querySelector('.project-rail')});
  await rememberCatalogue();
  const search=page.locator('#work-search'),sort=page.locator('select[name=sort]'),results=page.locator('[data-catalogue-results]');
  const stable=async()=>{
   assert(await page.evaluate(()=>{const n=keptCatalogue;return n.form===document.querySelector('.catalog-controls')&&n.search===document.querySelector('#work-search')&&n.sort===document.querySelector('select[name=sort]')&&n.filters===document.querySelector('.status-filters')&&n.header===document.querySelector('.catalogue-page .page-header')&&n.rail===document.querySelector('.project-rail')&&n.sideFilters.every(link=>link.isConnected);}),'basic controls keep their original DOM nodes');
   assert(await search.isVisible());assert(await search.isEnabled());assert(await sort.isEnabled());assert.equal(await page.locator('main[aria-busy=true],.snapshot-page.page-loading').count(),0);assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1));
  };
  const matcher=u=>u.pathname==='/'&&u.searchParams.get('view')==='work'&&!u.searchParams.has('work');
  async function hold(action,rewrite=null){let release,arrive,failure;const held=new Promise(r=>release=r),arrival=new Promise(r=>arrive=r);releases.push(release);
   await context.route(matcher,async route=>{try{
    const response=await route.fetch(),options={response};
    if(rewrite)options.body=await rewrite(await response.text());
    arrive();await held;await route.fulfill(options).catch(()=>{});
   }catch(e){failure=e;arrive();}},{times:1});await action();await bounded(arrival,'held catalogue response');if(failure)throw failure;return release;
  }
  const pending=async()=>{await page.locator('.page-loading').waitFor();await stable();assert.equal(await results.getAttribute('aria-busy'),'true');assert.equal(await page.locator('.work-row,[data-result-count]').count(),0,'old rows and counts disappear while the new query loads');};
  const ready=async()=>{await page.waitForFunction(()=>document.querySelector('[data-catalogue-results]')?.getAttribute('aria-busy')==='false'&&!document.querySelector('.page-loading,.page-navigation-error'));await stable();};
  const ids=()=>page.locator('.work-row').evaluateAll(nodes=>nodes.map(n=>n.dataset.workId));
  const check=name=>{result.checks.push({locale,width,name});console.log(locale,width,name);};
  const oversized='가'.repeat(43),atLimit='가'.repeat(42)+'ab';
  const searchError=page.locator('[data-catalogue-search-error]');
  const originalUrl=page.url();
  let invalidRequests=0;
  const countInvalid=request=>{if(new URL(request.url()).searchParams.get('q')===oversized)invalidRequests++;};
  page.on('request',countInvalid);
  await search.fill(oversized);await search.press('Enter');
  assert.equal(page.url(),originalUrl);
  assert.equal(invalidRequests,0);
  assert.equal(await search.inputValue(),oversized);
  assert.equal(await search.getAttribute('aria-errormessage'),await searchError.getAttribute('id'));
  assert(await searchError.isVisible());
  assert.match(await searchError.textContent(),locale==='ko'?/128바이트/:/128 UTF-8 bytes/);
  await search.fill(atLimit);
  assert(!await searchError.isVisible());
  let release=await hold(()=>search.press('Enter'));await pending();release();await ready();
  assert.equal(new URL(page.url()).searchParams.get('q'),atLimit);
  page.off('request',countInvalid);check('search-uses-utf8-byte-limit');
  const native=await browser.newPage({javaScriptEnabled:false,viewport:{width,height:900}});
  try{
   await native.goto(url.href);
   const search=native.locator('#work-search');
   await search.fill(oversized);
   const response=native.waitForResponse(r=>new URL(r.url()).searchParams.get('q')===oversized);
   await search.press('Enter');assert.equal((await response).status(),400);
   assert.equal(await search.inputValue(),oversized);
   assert.equal(await search.getAttribute('aria-invalid'),'true');
   assert(await native.locator('[data-catalogue-search-error]').isVisible());
   assert.equal(await native.locator('.work-row,[data-result-count]').count(),0);
   await search.fill(atLimit);await search.press('Enter');
   await native.locator('[data-result-count]').waitFor();
  }finally{await native.close();}
  check('native-search-error-retains-editable-term');
  const rejected=new URL(page.url());
  rejected.searchParams.set('q',oversized);
  const rejectedRead=page.waitForResponse(response=>response.url()===rejected.href);
  // An incoming URL can contain a query the editor itself would not submit.
  await page.evaluate(href=>{
   const link=document.createElement('a');link.href=href;
   document.getElementById('viewer-content').prepend(link);
   link.click();
  },rejected.href);
  assert.equal((await rejectedRead).status(),400);
  await ready();
  assert.equal(await search.inputValue(),oversized);
  assert(await searchError.isVisible());
  assert.equal(await page.locator('#page-navigation-status[aria-live=polite]').textContent(),await searchError.textContent());
  check('enhanced-search-rejection-announces-delivered-error');
  await search.fill('needle');await search.evaluate(n=>n.setSelectionRange(3,3));const rect=await search.boundingBox();
  release=await hold(()=>search.press('Enter'));await pending();await page.screenshot({path:path.join(config.output,'pending-'+locale+'-'+width+'.png')});assert(await search.evaluate(n=>n===document.activeElement&&n.selectionStart===3));assert.deepEqual(await search.boundingBox(),rect);await search.fill('needle draft');release();await ready();assert.equal(await search.inputValue(),'needle draft','typing during the request survives the completed response');assert.equal(await page.locator('[data-result-count]').getAttribute('data-result-count'),'17');check('search-focus-and-unsubmitted-draft');
  // Supply fresh Project metadata in a controlled copy of the real response.
  // The fixture's database stays read-only during browser navigation.
  const renamed=locale==='ko'?'가나다 <프로젝트>':'Renamed <Project>';
  const identity={name:renamed,mark:[...renamed][0],revision:'42'};
  const addedProject={id:'fedcba9876543210fedcba9876543210',name:'New local Project'};
  const projectChoice=id=>page.locator(`[data-project-choice="${id}"]`);
  const retainedChoice=await projectChoice(config.project).elementHandle();
  assert.equal(await projectChoice(addedProject.id).count(),0);
  const replaceIdentity=html=>page.evaluate(({html,identity,addedProject})=>{
   const fresh=new DOMParser().parseFromString(html,'text/html');
   for(const [field,value] of Object.entries(identity)){
    const targets=fresh.querySelectorAll(`[data-project-${field}]`);
    if(!targets.length)throw Error('missing Project field '+field);
    for(const target of targets)target.textContent=value;
   }
   const choices=fresh.querySelector('[data-project-choices]');
   const link=choices.querySelector('[aria-current=true]').cloneNode(true);
   link.dataset.projectChoice=addedProject.id;
   link.removeAttribute('aria-current');
   const name=link.querySelector('[data-project-choice-name]');
   name.removeAttribute('data-project-name');
   name.textContent=addedProject.name;
   link.querySelector('small').textContent=addedProject.id;
   const url=new URL(link.href,location.origin);
   url.searchParams.set('project',addedProject.id);
   link.setAttribute('href',url.pathname+url.search);
   choices.prepend(link);
   return '<!doctype html>'+fresh.documentElement.outerHTML;
  },{html,identity,addedProject});
  await search.fill('needle');release=await hold(()=>search.press('Enter'),replaceIdentity);await pending();
  await search.fill('needle draft');release();await ready();
  assert.equal(await search.inputValue(),'needle draft');
  assert(await search.evaluate(n=>n===document.activeElement),'Project label refresh retains search focus');
  for(const selector of ['.catalogue-page .page-header .eyebrow','.mobile-project','.project-picker > summary [data-project-name]','.project-picker nav a[aria-current=true] [data-project-choice-name]']){
   assert.equal(await page.locator(selector).textContent(),identity.name,'current Project label refreshed: '+selector);
  }
  assert.equal(await page.locator('.project-picker .project-mark').textContent(),identity.mark);
  assert.equal(await page.locator('.rail-bottom [data-project-revision]').textContent(),identity.revision);
  check('project-metadata-refresh-keeps-editor');
  assert.equal(await page.locator('[data-project-choices] > :first-child').getAttribute('data-project-choice'),addedProject.id);
  assert.equal(await projectChoice(addedProject.id).locator('[data-project-choice-name]').textContent(),addedProject.name);
  assert.equal(new URL(await projectChoice(addedProject.id).getAttribute('href'),page.url()).searchParams.get('project'),addedProject.id);
  assert(await retainedChoice.evaluate((link,id)=>link===document.querySelector(`[data-project-choice="${id}"]`),config.project));
  await search.fill('needle');await sort.focus();release=await hold(()=>sort.selectOption('oldest'));await pending();assert(await sort.evaluate(n=>n===document.activeElement));release();await ready();assert.deepEqual(await ids(),expected().slice(0,8));check('sort-keeps-focus-and-current-search');
  assert.equal(await projectChoice(addedProject.id).count(),0);
  await retainedChoice.dispose();
  check('partial-catalogue-reconciles-project-choices');
  const controlOrder=html=>page.evaluate(html=>{
   const fresh=new DOMParser().parseFromString(html,'text/html');
   const filters=fresh.querySelector('.status-filters');
   const paused=[...filters.querySelectorAll('.filter-tab')].find(link=>new URL(link.href,location.href).searchParams.get('state')==='paused');
   paused.querySelector('span').textContent='731';
   filters.prepend(paused);
   const languages=fresh.querySelector('[data-language-picker]');
   languages.prepend(languages.lastElementChild);
   return '<!doctype html>'+fresh.documentElement.outerHTML;
  },html);
  const pausedTab=page.locator('.filter-tab').filter({hasText:locale==='ko'?'일시 중지':'Paused'});
  const pausedNode=await pausedTab.elementHandle();
  await search.fill('needle');release=await hold(()=>search.press('Enter'),controlOrder);await pending();
  await pausedNode.focus();release();await ready();
  assert(await pausedNode.evaluate(link=>link.isConnected&&link===document.activeElement&&
   new URL(link.href).searchParams.get('state')==='paused'&&link.querySelector('span').textContent==='731'));
  await pausedNode.dispose();
  assert.deepEqual(await page.locator('[data-language-picker] option[value]').evaluateAll(options=>options.map(option=>{
   const target=new URL(option.value,location.href).searchParams;
   return [option.lang,target.get('locale'),target.get('language'),target.get('q')];
  })),[['en','en','en','needle'],['ko','ko','ko','needle']]);
  check('partial-response-controls-match-state-and-language-keys');
  const observation=page.locator('meta[name=volicord-observation]');
  const projectHeading=page.locator('.catalogue-page .page-header [data-project-name]');
  const priorObservation=await observation.getAttribute('content'),priorProject=await projectHeading.textContent();
  assert(priorObservation&&priorProject);
  const incompleteCatalogue=(html,selector)=>page.evaluate(({html,selector})=>{
   const fresh=new DOMParser().parseFromString(html,'text/html');
   fresh.querySelector(selector).remove();
   fresh.querySelector('meta[name=volicord-observation]').content='incomplete response';
   fresh.querySelectorAll('[data-project-name]').forEach(label=>label.textContent='Incomplete Project');
   return '<!doctype html>'+fresh.documentElement.outerHTML;
  },{html,selector});
  await search.fill('other');
  release=await hold(()=>search.press('Enter'),html=>incompleteCatalogue(html,'.filter-tab > span'));await pending();release();
  await results.locator('.page-navigation-error').waitFor();await stable();
  assert.equal(await observation.getAttribute('content'),priorObservation);
  assert.equal(await projectHeading.textContent(),priorProject);
  assert.equal(await page.locator('.work-row,[data-result-count]').count(),0);
  assert.equal(await search.inputValue(),'other');
  await page.locator('[data-retry-page]').click();await ready();
  assert.deepEqual(await ids(),expected(true).slice(0,8));
  check('incomplete-catalogue-leaves-last-attached-context-unmodified');
  if(width===390){
   for(const [region,selector] of [
    ['project-picker','[data-project-choices]'],
    ['sidebar-states','.rail-states'],
    ['language-picker','select[data-language-picker]']
   ]){
    const previous=await observation.getAttribute('content');
    const label=await projectHeading.textContent();
    const language=await page.locator('[data-language-picker] option[value]').evaluateAll(nodes=>nodes.map(node=>node.value));
    await search.fill('needle');
    release=await hold(()=>search.press('Enter'),html=>incompleteCatalogue(html,selector));await pending();release();
    await results.locator('.page-navigation-error').waitFor();
    assert.equal(await observation.getAttribute('content'),previous);
    assert.equal(await projectHeading.textContent(),label);
    assert.deepEqual(await page.locator('[data-language-picker] option[value]').evaluateAll(nodes=>nodes.map(node=>node.value)),language);
    assert.equal(await results.locator('.work-row,[data-result-count]').count(),0);
    await page.locator('[data-retry-page]').click();await ready();
    assert.equal(await results.locator('[data-result-count]').getAttribute('data-result-count'),'17');
    check('incomplete-catalogue-rejects-missing-'+region);
   }
   for(const [region,selector,mutation] of [
    ['empty-project-choices','[data-project-choices] > [data-project-choice]','remove'],
    ['missing-required-state','.rail-states > [data-state=paused]','remove'],
    ['duplicate-project-choice','[data-project-choices] > [data-project-choice]','duplicate'],
    ['duplicate-work-state','.rail-states > [data-state=completed]','duplicate'],
    ['wrong-work-state-destination','.rail-states > [data-state=paused]','redirect'],
    ['ambiguous-work-state-destination','.rail-states > [data-state=paused]','append-state'],
    ['invalid-sidebar-page','.rail-states > [data-state=paused]','empty-page'],
    ['wrong-language-view','[data-language-picker] option[lang=ko]','wrong-view'],
    ['wrong-filter-locale','.filter-tab[href*="state=paused"]','wrong-locale']
   ]){
    const links=()=>page.locator('[data-project-choice],.rail-states > [data-state],.filter-tab,select[data-language-picker] option').evaluateAll(nodes=>nodes.map(node=>node.outerHTML));
    const priorLinks=await links(),previous=await observation.getAttribute('content');
    const changeLinks=html=>page.evaluate(({html,selector,mutation})=>{
     const response=new DOMParser().parseFromString(html,'text/html');
     const links=[...response.querySelectorAll(selector)];
     if(!links.length)throw Error('test requires an existing navigation link');
     if(mutation==='duplicate')links[0].after(links[0].cloneNode(true));
     else if(mutation==='redirect')links[0].setAttribute('href',response.querySelector('.rail-states > [data-state=completed]').getAttribute('href'));
     else if(mutation==='append-state')links[0].setAttribute('href',links[0].getAttribute('href')+'&state=completed');
     else if(['empty-page','wrong-view','wrong-locale'].includes(mutation)){
      const attribute=selector.includes('option')?'value':'href';
      const url=new URL(links[0].getAttribute(attribute),location.href);
      if(mutation==='empty-page')url.searchParams.set('page','');
      if(mutation==='wrong-view'){
       url.searchParams.set('view','overview');
       for(const field of ['q','page','sort','state','basis'])url.searchParams.delete(field);
      }
      if(mutation==='wrong-locale')url.searchParams.set('locale',url.searchParams.get('locale')==='ko'?'en':'ko');
      links[0].setAttribute(attribute,url.pathname+url.search);
     }
     else links.forEach(link=>link.remove());
     return '<!doctype html>'+response.documentElement.outerHTML;
    },{html,selector,mutation});
    release=await hold(()=>search.press('Enter'),changeLinks);await pending();release();
    await results.locator('.page-navigation-error').waitFor();
    assert.deepEqual(await links(),priorLinks);
    assert.equal(await observation.getAttribute('content'),previous);
    await page.locator('[data-retry-page]').click();await ready();
    check('incomplete-catalogue-rejects-'+region);
   }
  }
  await search.fill('other');
  const inProgress=page.locator('.filter-tab').filter({hasText:locale==='ko'?'진행 중':'In progress'});release=await hold(()=>inProgress.click());await pending();assert.equal(new URL(page.url()).searchParams.get('q'),'other');assert.equal(new URL(page.url()).searchParams.get('sort'),'oldest');assert.equal(await page.locator('.catalog-controls input[name=state]').inputValue(),'in_progress');release();await ready();assert.deepEqual(await ids(),Object.entries(config.ids).filter(([k])=>Number(k.slice(8))%2===1&&Number(k.slice(8))%3===0).sort(([a],[b])=>a.localeCompare(b)).map(([,v])=>v));check('filter-includes-edited-query-and-sort');
  await context.route(matcher,r=>r.abort(),{times:1});await search.fill('needle');await search.press('Enter');await results.locator('.page-navigation-error').waitFor();await stable();assert.equal(await results.getAttribute('aria-busy'),'false');
  release=await hold(()=>sort.selectOption('name'));await pending();release();await ready();check('local-error-can-be-corrected-with-live-controls');
  await context.route(matcher,r=>r.abort(),{times:1});await search.press('Enter');await results.locator('.page-navigation-error').waitFor();
  const failedQuery=new URL(page.url()).searchParams.get('q');
  await search.fill('different draft');
  await page.locator('[data-retry-page]').focus();
  release=await hold(()=>page.keyboard.press('Enter'));await pending();
  assert.equal(await search.inputValue(),'different draft');
  assert(await search.evaluate(n=>n===document.activeElement));
  assert.equal(new URL(page.url()).searchParams.get('q'),failedQuery);
  release();await ready();
  assert.equal(await search.inputValue(),'different draft');
  assert(await search.evaluate(n=>n===document.activeElement));
  check('local-error-keyboard-retry-keeps-draft-and-focus');
  const all=page.locator('.filter-tab').first();await search.fill('not-a-match');release=await hold(()=>all.click());await pending();release();await ready();assert.equal(await page.locator('.work-row').count(),0);assert(await page.locator('.catalogue-empty').isVisible());check('empty-results-keep-controls');
  await page.locator('.result-summary a').click();await ready();assert.equal(await search.inputValue(),'');assert.equal(await sort.inputValue(),'recent');assert.equal(await page.locator('.catalog-controls input[name=state]').count(),0);check('reset-applies-to-retained-controls');
  await search.fill('needle');await sort.selectOption('oldest');await ready();
  const pageNumber=n=>page.locator('.pagination a').filter({hasText:new RegExp('^'+n+'$')});
  await pageNumber(2).focus();
  release=await hold(()=>page.keyboard.press('Enter'));await pending();
  assert(await results.evaluate(node=>node===document.activeElement));
  release();await ready();assert.deepEqual(await ids(),expected().slice(8,16));
  assert(await pageNumber(2).evaluate(node=>node===document.activeElement&&node.getAttribute('aria-current')==='page'));
  await page.keyboard.press('Tab');
  assert(await pageNumber(3).evaluate(node=>node===document.activeElement));
  check('keyboard-pagination-restores-the-selected-page');
  release=await hold(()=>page.keyboard.press('Enter'));await pending();
  await search.focus();release();await ready();assert.deepEqual(await ids(),expected().slice(16));
  assert(await search.evaluate(node=>node===document.activeElement));
  await pageNumber(2).focus();
  await context.route(matcher,route=>route.abort(),{times:1});
  await page.keyboard.press('Enter');
  await page.waitForFunction(()=>document.activeElement?.matches('[data-retry-page]'));
  await page.keyboard.press('Enter');await ready();assert.deepEqual(await ids(),expected().slice(8,16));
  check('pagination-respects-user-focus-and-offers-keyboard-recovery');
  await search.fill('needle');const old=await hold(()=>search.press('Enter'));await pending();await search.fill('other');const latest=await hold(()=>search.press('Enter'));await pending();latest();await ready();old();await page.waitForTimeout(70);assert.equal(await search.inputValue(),'other');assert.deepEqual(await ids(),expected(true).slice(0,8));check('last-query-wins');
  release=await hold(()=>page.goBack());await pending();assert.equal(await search.inputValue(),'needle');release();await ready();assert.deepEqual(await ids(),expected().slice(0,8));release=await hold(()=>page.goForward());await pending();release();await ready();assert.equal(await search.inputValue(),'other');assert.deepEqual(await ids(),expected(true).slice(0,8));check('history-restores-query-without-replacing-controls');
  const side=page.locator('.status-side-link[data-state=paused]');if(width<=980)await page.locator('.project-shell > summary').click();release=await hold(()=>side.click());await pending();release();await ready();assert.equal(await search.inputValue(),'');assert.equal(await page.locator('.catalog-controls input[name=state]').inputValue(),'paused');assert.equal(await side.getAttribute('aria-current'),'true');check('sidebar-state-controls-stay-connected');
  const rail=page.locator('.rail-states');
  const optionalStates=rail.locator('[data-state=open],[data-state=superseded]');
  const rewriteStates=wanted=>html=>page.evaluate(({html,wanted})=>{
   const document=new DOMParser().parseFromString(html,'text/html');
   const rail=document.querySelector('.rail-states');
   rail.querySelectorAll('[data-state=open],[data-state=superseded]').forEach(link=>link.remove());
   for(const state of wanted){
    const link=rail.querySelector('[data-state=abandoned]').cloneNode(true);
    const url=new URL(link.getAttribute('href'),location.href);url.searchParams.set('state',state);
    link.setAttribute('href',url.pathname+url.search);
    link.dataset.state=state;
    link.childNodes[1].textContent=state;
    link.querySelector('.nav-count').textContent='1';
    rail.append(link);
   }
   return '<!doctype html>'+document.documentElement.outerHTML;
  },{html,wanted});
  await search.fill('needle');release=await hold(()=>search.press('Enter'),rewriteStates(['superseded']));await pending();release();await ready();
  assert.deepEqual(await optionalStates.evaluateAll(links=>links.map(link=>link.dataset.state)),['superseded']);
  const superseded=await optionalStates.first().elementHandle();
  await search.fill('other');release=await hold(()=>search.press('Enter'),rewriteStates(['open','superseded']));await pending();
  if(width<=980){
   await page.locator('.project-shell > summary').click();
   await page.locator('body[data-nav-open=true]').waitFor();
  }
  await superseded.focus();
  assert(await superseded.evaluate(link=>document.activeElement===link),'focus is on the retained link before the response');
  release();await ready();
  assert.deepEqual(await optionalStates.evaluateAll(links=>links.map(link=>link.dataset.state)),['open','superseded']);
  assert(await superseded.evaluate(link=>link.isConnected&&document.activeElement===link));
  await superseded.dispose();
  if(width<=980)await page.locator('.rail-close').click();
  check('sidebar-keeps-authoritative-order-and-focus');
  await search.fill('needle');const obsolete=await hold(()=>search.press('Enter'));await pending();if(width<=980)await page.locator('.project-shell > summary').click();await page.locator('.project-navigation a[data-destination=overview]').click();await page.waitForFunction(()=>document.body.dataset.view==='overview'&&!document.querySelector('.page-loading'));obsolete();await page.waitForTimeout(70);assert.equal(await page.locator('#works').count(),0);check('leaving-list-aborts-local-update');
  const beforeLanguage=new URL(url);
  beforeLanguage.searchParams.set('language',locale);
  beforeLanguage.searchParams.set('q','other');
  beforeLanguage.searchParams.set('sort','oldest');
  beforeLanguage.searchParams.set('state','in_progress');
  for(const failed of [false,true]){
   await page.goto(beforeLanguage.href);
   await page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true');
   await search.fill('needle');
   let pendingLanguage;
   if(failed){
    await context.route(matcher,route=>route.abort(),{times:1});
    await search.press('Enter');
    await results.locator('[data-navigation-error]').waitFor();
   }else{
    pendingLanguage=await hold(()=>search.press('Enter'));
    await results.locator('.page-loading').waitFor();
   }
   await search.fill('other draft');
   if(width<=980){
    await page.locator('.project-shell > summary').click();
    await page.locator('body[data-nav-open=true]').waitFor();
   }
   const nextLocale=locale==='ko'?'en':'ko';
   try{
    await page.locator('[data-language-picker]').selectOption({label:nextLocale==='ko'?'한국어':'English'});
    await page.waitForFunction(language=>document.documentElement.lang===language&&document.body.dataset.readerEnhanced==='true'&&document.querySelector('[data-catalogue-results][aria-busy=false]'),nextLocale);
    const target=new URL(page.url()).searchParams;
    assert.equal(target.get('q'),'needle');
    assert.equal(target.get('sort'),'oldest');
    assert.equal(target.get('state'),'in_progress');
    assert.equal(target.get('language'),nextLocale);
    assert(!target.has('basis'));
    assert.equal(await search.inputValue(),'needle');
   }finally{pendingLanguage?.();}
   check(failed?'language-change-retains-the-failed-query':'language-change-retains-the-pending-query');
  }
  const outOfRange=new URL(url);
  outOfRange.searchParams.set('language',locale);
  outOfRange.searchParams.set('page','99');
  await page.goto(outOfRange.href);
  await page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true');
  assert.equal(await page.locator('.pagination [aria-current=page]').textContent(),'1');
  assert(await page.locator('[data-catalogue-results] .catalogue-refresh').isVisible());
  if(width<=980){
   await page.locator('.project-shell > summary').click();
   await page.locator('body[data-nav-open=true]').waitFor();
  }
  const nextLocale=locale==='ko'?'en':'ko';
  await page.locator('[data-language-picker]').selectOption({label:nextLocale==='ko'?'한국어':'English'});
  await page.waitForFunction(language=>document.documentElement.lang===language&&document.body.dataset.readerEnhanced==='true'&&document.querySelector('[data-catalogue-results][aria-busy=false]'),nextLocale);
  const translated=new URL(page.url()).searchParams;
  assert.equal(translated.get('page'),'0');
  assert(!translated.has('basis'));
  assert.equal(await page.locator('.pagination [aria-current=page]').textContent(),'1');
  assert.equal(await page.locator('[data-catalogue-results] .catalogue-refresh').count(),0);
  check('language-change-uses-the-applied-page-after-correction');
  const implicit=new URL('/?view=work',base);
  if(locale==='ko')implicit.searchParams.set('locale',locale);
  await page.goto(implicit.href);
  await page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true');
  const input=await search.elementHandle();
  const allResults=await results.locator('[data-result-count]').getAttribute('data-result-count');
  await search.fill('needle');await search.press('Enter');
  await results.locator('[data-result-count="17"]').waitFor();
  const implicitRead=page.waitForResponse(response=>response.url()===implicit.href&&response.request().resourceType()==='fetch');
  await page.goBack();
  assert.equal((await implicitRead).status(),200);
  await results.locator(`[data-result-count="${allResults}"]`).waitFor();
  assert.equal(await search.inputValue(),'');
  assert(await input.evaluate(node=>node===document.querySelector('#work-search')&&node===document.activeElement));
  await input.dispose();
  check('history-uses-server-defaults-and-keeps-editor');
  const unnamedList=new URL(url);unnamedList.searchParams.set('state','open');
  await page.goto(unnamedList.href);
  await page.waitForFunction(()=>document.body.dataset.readerEnhanced==='true');
  const unnamedRow=page.locator('.work-row').filter({has:page.locator('h3[data-title-basis=neutral-label]')}).first();
  const unnamedId=await unnamedRow.getAttribute('data-work-id');
  let completeUnnamed,arriveUnnamed;
  const unnamedHeld=new Promise(resolve=>completeUnnamed=resolve),unnamedArrived=new Promise(resolve=>arriveUnnamed=resolve);
  releases.push(completeUnnamed);
  await context.route(u=>u.searchParams.get('work')===unnamedId,async route=>{
   const response=await route.fetch();arriveUnnamed();await unnamedHeld;await route.fulfill({response}).catch(()=>{});
  },{times:1});
  await unnamedRow.click();await bounded(unnamedArrived,'unnamed Work response');
  assert.equal(await page.locator('.page-loading h1 .loading-title-placeholder').count(),1);
  completeUnnamed();
  await page.locator(`.doc[data-work-id="${unnamedId}"]`).waitFor();
  check('neutral-list-title-keeps-the-pending-placeholder');
  if(width===390){
   const ordered=new URL(url);ordered.searchParams.set('sort','oldest');
   await page.goto(ordered.href);
   const selected=page.locator('#works a.work-row').last();
   const workUrl=await selected.evaluate(link=>link.href),rowId=await selected.getAttribute('id');
   for(const scenario of ['matching-basis','changed-basis','absent-row']){
    const entry=await browser.newContext({viewport:{width,height:900}});
    try{
     const detail=await entry.newPage();
     const copied=new URL(workUrl);
     if(scenario==='changed-basis')copied.searchParams.set('basis','sha256:'+'0'.repeat(64));
     if(scenario==='absent-row'){
      copied.searchParams.delete('basis');
      copied.searchParams.set('q','no such work in this fixture');
     }
     await detail.goto(copied.href);
     await detail.locator('body[data-reader-enhanced=true]').waitFor({state:'attached'});
     assert.equal(await detail.evaluate(()=>sessionStorage.getItem('volicord:work-list-positions')),null);
     await detail.locator('.doc .breadcrumb a').press('Enter');
     await detail.locator('#works [data-catalogue-results][aria-busy=false]').waitFor();
     assert.equal(new URL(detail.url()).hash,'#'+rowId);
     if(scenario==='absent-row'){
      await detail.waitForFunction(()=>document.activeElement?.matches('[data-catalogue-results] [role=status]'));
      assert.equal(await detail.locator('#'+rowId).count(),0);
     }else{
      await detail.waitForFunction(id=>document.activeElement?.id===id,rowId);
      assert(await detail.locator('#'+rowId).evaluate(link=>{
       const {top,bottom}=link.getBoundingClientRect();
       return top>=0&&bottom<=innerHeight+1;
      }));
     }
     check('copied-work-list-return-'+scenario);
    }finally{await entry.close();}
   }
   const ids=await page.locator('#works a.work-row').evaluateAll(rows=>rows.slice(0,2).map(row=>row.id));
   assert.equal(ids.length,2);
   for(const id of [...ids,ids[0]]){
    ordered.hash=id;
    await page.goto(ordered.href);
    await page.waitForFunction(id=>[...document.querySelectorAll('.work-row[data-return-selected=true]')]
     .map(row=>row.id).join(' ')===id,id);
   }
   check('fragment-history-keeps-one-selected-row');
   const languageList=new URL(url);languageList.searchParams.set('q','needle');
   for(const failed of [false,true]){
    const entry=await browser.newContext({viewport:{width:1440,height:900}});
    let finish;
    try{
     const detail=await entry.newPage();
     await detail.goto(languageList.href);
     await detail.locator('body[data-reader-enhanced=true]').waitFor({state:'attached'});
     const workRow=detail.locator('#works a.work-row').first();
     const work=await workRow.getAttribute('data-work-id');
     const firstLanguage=new URL(await workRow.evaluate(link=>link.href)).searchParams.get('language');
     const held=new Promise(resolve=>finish=resolve);
     await entry.route(u=>u.searchParams.get('work')===work&&u.searchParams.get('locale')===locale&&u.searchParams.get('language')===firstLanguage,async route=>{
      if(failed)await route.abort();
      else{await held;await route.continue().catch(()=>{});}
     },{times:1});
     await workRow.press('Enter');
     await detail.locator(failed?'.page-navigation-error':'main[aria-busy=true]').waitFor();
     const nextLocale=locale==='en'?'ko':'en';
     await detail.locator('[data-language-picker]').selectOption({label:nextLocale==='ko'?'한국어':'English'});
     await detail.locator(`.doc[data-work-id="${work}"]`).waitFor();
     const translated=new URL(detail.url()).searchParams;
     assert.equal(translated.get('locale'),nextLocale);
     assert.equal(translated.get('work'),work);
     assert.equal(translated.get('from'),'list');
     assert.equal(translated.get('q'),'needle');
     assert(!translated.has('basis'));
     check(failed?'language-keeps-failed-work':'language-keeps-pending-work');
    }finally{finish?.();await entry.close();}
   }
  }
  if(width===1440){
   await page.goto(url.href);
   await page.locator('body[data-reader-enhanced=true]').waitFor({state:'attached'});
   await rememberCatalogue();
   await ready();
   const prior=await observation.getAttribute('content');
   await context.route(matcher,async route=>{
    const other=new URL(route.request().url());other.searchParams.set('q','no matching Work in this fixture');
    const response=await route.fetch({url:other.href});assert.equal(response.status(),200);
    await route.fulfill({response});
   },{times:1});
   await search.fill('needle');await search.press('Enter');
   await results.locator('.page-navigation-error').waitFor();
   assert.equal(await observation.getAttribute('content'),prior);
   assert.equal(await search.inputValue(),'needle');
   assert.equal(await results.locator('.work-row,[data-result-count]').count(),0);
   await page.locator('[data-retry-page]').click();await ready();
   assert.equal(await results.locator('[data-result-count]').getAttribute('data-result-count'),'17');
   check('same-project-response-with-a-different-query-is-refused');

   await context.route(u=>matcher(u)&&u.searchParams.get('page')==='1',async route=>{
    const requested=await route.fetch();
    const other=new URL(route.request().url());other.searchParams.set('page','2');
    const different=await route.fetch({url:other.href});
    assert.equal(requested.status(),200);assert.equal(different.status(),200);
    const body=await page.evaluate(({requested,different})=>{
     const parser=new DOMParser(),marker='meta[name=volicord-reader-route]';
     const expected=parser.parseFromString(requested,'text/html');
     const response=parser.parseFromString(different,'text/html');
     response.querySelector(marker).content=expected.querySelector(marker).content;
     return '<!doctype html>'+response.documentElement.outerHTML;
    },{requested:await requested.text(),different:await different.text()});
    await route.fulfill({response:different,body});
   },{times:1});
   await page.locator('.pagination a').filter({hasText:/^2$/}).press('Enter');
   await results.locator('.page-navigation-error').waitFor();
   assert.equal(new URL(page.url()).searchParams.get('page'),'1');
   assert.equal(await results.locator('.work-row,[data-result-count]').count(),0);
   await page.locator('[data-retry-page]').click();await ready();
   assert.equal(await page.locator('.pagination [aria-current=page]').textContent(),'2');
   check('matching-request-route-with-an-unrelated-applied-page-is-refused');

   await page.locator('.pagination a').filter({hasText:/^1$/}).press('Enter');
   await ready();
   await context.route(u=>matcher(u)&&u.searchParams.get('page')==='1',async route=>{
    const requested=await route.fetch();
    const other=new URL(route.request().url());other.searchParams.set('page','0');
    const different=await route.fetch({url:other.href});
    const body=await page.evaluate(({requested,different})=>{
     const parser=new DOMParser(),marker='meta[name=volicord-reader-route]';
     const expected=parser.parseFromString(requested,'text/html');
     const response=parser.parseFromString(different,'text/html');
     response.querySelector(marker).content=expected.querySelector(marker).content;
     response.querySelector('[data-result-count]').dataset.resultCount='';
     const reset=response.createElement('p');reset.dataset.catalogueReset='';
     response.querySelector('[data-catalogue-results]').append(reset);
     return '<!doctype html>'+response.documentElement.outerHTML;
    },{requested:await requested.text(),different:await different.text()});
    await route.fulfill({response:different,body});
   },{times:1});
   await page.locator('.pagination a').filter({hasText:/^2$/}).press('Enter');
   await results.locator('.page-navigation-error').waitFor();
   assert.equal(await results.locator('.work-row,[data-result-count]').count(),0);
   await page.locator('[data-retry-page]').click();await ready();
   assert.equal(await results.locator('.pagination [aria-current=page]').textContent(),'2');
   check('empty-result-count-cannot-authorize-a-catalogue-reset');

   const pair=await page.locator('a.work-row').evaluateAll(rows=>rows.slice(0,2).map(row=>({id:row.dataset.workId,href:row.href})));
   assert.equal(pair.length,2);
   await context.route(u=>u.searchParams.get('work')===pair[0].id,async route=>{
    const response=await route.fetch({url:pair[1].href});assert.equal(response.status(),200);
    await route.fulfill({response});
   },{times:1});
   await page.locator('a.work-row').first().press('Enter');
   await page.locator('main .page-navigation-error').waitFor();
   assert.equal(new URL(page.url()).searchParams.get('work'),pair[0].id);
   assert.equal(await page.locator('.doc').count(),0);
   await page.locator('[data-retry-page]').click();
   await page.locator('.doc[data-work-id="'+pair[0].id+'"]').waitFor();
   check('same-project-response-for-a-different-work-is-refused');

   const missing=new URL(pair[0].href),absent='ffffffffffffffffffffffffffffffff';
   missing.searchParams.set('work',absent);
   const nextLocale=locale==='en'?'ko':'en';
   for(const scripted of [true,false]){
    const native=scripted?null:await browser.newContext({javaScriptEnabled:false});
    try{
     const detail=scripted?page:await native.newPage();
     await detail.goto(missing.href);
     assert.equal(await detail.locator('[data-unavailable-work]').getAttribute('data-unavailable-work'),absent);
     if(scripted){
      await detail.locator('body[data-reader-enhanced=true]').waitFor({state:'attached'});
      await detail.locator('[data-language-picker]').selectOption({label:nextLocale==='ko'?'한국어':'English'});
     }else await detail.locator('.rail-language a[hreflang="'+nextLocale+'"]').click();
     await detail.locator('html[lang="'+nextLocale+'"] [data-unavailable-work]').waitFor();
     const translated=new URL(detail.url()).searchParams;
     assert.equal(translated.get('work'),absent);
     assert.equal(translated.get('from'),'list');
     assert.equal(translated.get('q'),'needle');
     assert(!translated.has('basis'));
     await detail.locator('a.catalogue-return').click();
     await detail.locator('#works [data-catalogue-results][aria-busy=false]').waitFor();
     assert.equal(new URL(detail.url()).searchParams.get('q'),'needle');
     assert(!new URL(detail.url()).searchParams.has('work'));
     check(scripted?'enhanced-language-keeps-the-missing-work':'native-language-keeps-the-missing-work');
    }finally{await native?.close();}
   }
  }
  assert.deepEqual(errors,[]);await context.close();
 }
 assert.equal(runtimeRows(config.runtime),before);result.database_rows_unchanged=true;result.outcome='passed';
}catch(e){startupFailure=e;result.error=e.stack||String(e);await active?.screenshot({path:path.join(config.output,'failure.png')}).catch(()=>{});throw e;}finally{for(const release of releases)release();await browser?.close();result.listener=await finishViewer(config.output,viewer,startupFailure);fs.writeFileSync(path.join(config.output,'result.json'),JSON.stringify(result,null,2)+'\n',{flag:'wx'});}console.log(JSON.stringify({outcome:result.outcome,checks:result.checks.length}));})().catch(e=>{console.error(e);process.exitCode=1;});
