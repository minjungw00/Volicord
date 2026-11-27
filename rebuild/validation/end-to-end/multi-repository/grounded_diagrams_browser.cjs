const {nativeEvidenceContext}=require('../../viewer-design/product_review_controls.cjs');
// Real retained publications only. Config supplies independently selected element,
// original Source file and exact expected snippet, never a generated SVG oracle.
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const {spawn,execFileSync} = require('node:child_process');
const assert = require('node:assert/strict');
const config = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
if(config.document_reader){require('./document_evidence_journey.cjs').run(config).then(()=>process.exit(0)).catch(error=>{console.error(error);process.exit(1);});}else{
if(config.complete_publications) assert(config.publications?.length,'whole-publication reading requires the independently declared public corpus');
const coverage = require('./publication_coverage.cjs').publicationCoverage(config.cases,config.publications);
if(config.complete_publications) assert(coverage.complete,'whole-publication reading omitted figures: '+JSON.stringify(coverage.publications.filter(p=>p.missing.length)));
const {chromium} = require(config.playwright);
const output = path.resolve(config.output);
fs.mkdirSync(output, {recursive:false});
const hash = p => crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
const executionIdentities={viewer:hash(config.viewer),driver:hash(__filename),chromium:hash(config.chromium)};
if(config.fontconfig) executionIdentities.fontconfig=hash(config.fontconfig);
for(const helper of ['overview_entry.cjs','diagram_focus.cjs','diagram_geometry.cjs','diagram_context.cjs','publication_coverage.cjs','diagram_description_steps.cjs']) executionIdentities[helper]=hash(path.join(__dirname,helper));
const sleep = ms => new Promise(r => setTimeout(r,ms));
const {openEmbeddedCode,returnFromEmbeddedCode,citationResponse,criticalBytes,embeddedCode,citationInspection,citationReady,citationPoint}=require('../../viewer-design/product_review_controls.cjs');
executionIdentities.controls=hash(path.resolve(__dirname,'../../viewer-design/product_review_controls.cjs'));
const failureReasons=['expired','deleted','changed','withheld','comparison_unavailable','unavailable','missing','corrupt','unsupported'];
async function nativeLinkNavigation(page, link, receipt) {
  await link.scrollIntoViewIfNeeded();
  await link.focus();
  await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  const state=()=>page.evaluate(()=>({
    url:location.href,y:scrollY,focus:document.activeElement?.id,
    focusHref:document.activeElement?.getAttribute('href'),
    open:[...document.querySelectorAll('details')].map(n=>n.open),
    selected:[...document.querySelectorAll('.diagram-claim[data-active],.source-point[data-selected]')].map(n=>n.id),
    views:[...document.querySelectorAll('.diagram-viewport')].map(n=>({left:n.scrollLeft,top:n.scrollTop}))
  }));
  const expected=new URL(await link.getAttribute('href'),page.url()).href;
  const before=await state();
  fs.writeFileSync(receipt+'-before.json',JSON.stringify({expected,before},null,2),{flag:'wx'});
  // Modifier-created tabs belong to the browser context; they need not have an opener.
  const opened=page.context().waitForEvent('page',{timeout:10000});
  await link.click({modifiers:['Control']});
  const tab=await opened;
  try {
    await tab.waitForURL(expected,{waitUntil:'load'});
    const after=await state();
    fs.writeFileSync(receipt+'-after.json',JSON.stringify({url:tab.url(),after},null,2),{flag:'wx'});
    assert.deepEqual(after,before,'native new-tab navigation preserves the original reading context');
    return {destination:expected,preserved:true};
  } finally {await tab.close();}
}
(async () => {
  const browserEnv={...process.env,...(config.fontconfig?{FONTCONFIG_FILE:config.fontconfig}:{})};
  const fontPaths=config.cases.some(c=>c.language?.startsWith('ko')||c.ui_locale?.startsWith('ko'))
    ? [...new Set(execFileSync('fc-list',['--format','%{file}\n',':lang=ko'],{encoding:'utf8',env:browserEnv}).trim().split('\n').filter(Boolean))] : [];
  if(config.cases.some(c=>c.language?.startsWith('ko')||c.ui_locale?.startsWith('ko'))) assert(fontPaths.length,'Korean font prerequisite unavailable');
  const koreanFonts=fontPaths.map(p=>({path:p,sha256:hash(p)}));
  const browser = await chromium.launch({executablePath:config.chromium,headless:true,args:['--no-sandbox'],env:browserEnv});
  const results=[];
  try {
    for (const c of config.cases) {
      const pub = JSON.parse(fs.readFileSync(c.public,'utf8'));
      const d = pub.diagrams.find(d=>d.id===c.diagram);
      assert(d, 'actual admitted figure');
      const citation=pub.prose[c.unit].citations[c.citation];
      assert(citation, 'independently chosen critical citation');
      const expected=fs.readFileSync(path.join(c.repository,citation.locator)).subarray(citation.start_byte,citation.end_byte).toString('utf8');
      assert(expected.includes(c.expected_code),'Source-derived implementing range');
      const log=fs.openSync(path.join(output,c.key+'.viewer.stderr'),'wx');
      const child=spawn(config.viewer,['--runtime',c.runtime,'--project',c.project,'--language',c.language || 'en','--locale',c.ui_locale || c.language || 'en','--bind','127.0.0.1:0'],{stdio:['ignore','ignore',log]});
      let activePage;
      try {
        let base;
        for(let i=0;i<300;i++) {
          base=fs.readFileSync(path.join(output,c.key+'.viewer.stderr'),'utf8').match(/http:\/\/127\.0\.0\.1:\d+\//)?.[0];
          if(base) break;
          assert(child.exitCode===null,'live Viewer startup');await sleep(50);
        }
        assert(base,'live address');
        for(const width of c.widths || config.widths || [1440,390]) for(const mode of config.modes || ['live','offline','no-js']) {
          const context=await browser.newContext({viewport:{width,height:900},javaScriptEnabled:mode!=='no-js',serviceWorkers:'block'});
          context.setDefaultTimeout(15000);context.setDefaultNavigationTimeout(15000);
          const page=await context.newPage();activePage=page;const external=[];const errors=[];
          page.on('pageerror',e=>errors.push(e.message));
          await context.route('**/*',route=> {
            const u=route.request().url();
            if(u.startsWith(base)||u.startsWith('file:')||u.startsWith('data:')) return route.continue();
            external.push(u);return route.abort();
          });
          const query=c.work?'?view=work&work='+c.work:'?view=repository';
          await require('./overview_entry.cjs').installEntryObserver(page);
          const started=Date.now();
          await page.goto(mode==='live'?base+query:'file://'+path.resolve(c.offline),{waitUntil:'load'});
          await page.evaluate(()=>document.fonts.ready);
          const load_ms=Date.now()-started;
          const figure=page.locator('.admitted-diagram[data-semantic-fingerprint="'+d.semantic_fingerprint+'"]');
          await figure.waitFor({state:'attached'});
          // A saved snapshot has native top-level page fragments.
          if(mode!=='live') await page.evaluate(id=>{location.hash=id;},c.work?'work-'+c.work:'repository-explanation');
          await require('./overview_entry.cjs').installEntryObserver(page);
          await page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-article-initial.png`)});
          // Ordinary vertical navigation only. Preserve the screen before any
          // expansion, pan, selection, Source lookup or DOM geometry inspection.
          await figure.evaluate(n=>n.scrollIntoView({block:'start'}));
          await page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-initial.png`)});
          const entry=await require('./overview_entry.cjs').observeFigureEntry(figure,d);
          fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-entry.json`),JSON.stringify(entry,null,2),{flag:'wx'});
          assert.deepEqual(entry.errors,[],'ordinary figure entry and explicit graphical disclosure');
          if(config.outline && mode==='live') {
            const toc=page.locator('.document-nav');await toc.locator(':scope > summary').click();
            await toc.locator('a.toc-figure[href=\"#'+await figure.getAttribute('id')+'\"]').click();
            assert(await figure.evaluate(n=>n===document.activeElement),'outline exact figure focus');
          }
          const svg=figure.locator(':scope > .diagram-full-view svg');assert.equal(await svg.count(),1);
          assert.equal(await svg.getAttribute('data-renderer'),(config.renderer || 'volicord-static-svg/23'));
          assert.equal(await page.locator('script').count()>0,mode==='live','live scripting versus script-free static export');
          if(mode==='live') await page.waitForFunction(id=>{
            const viewport=document.getElementById(id)?.querySelector('.diagram-viewport');
            if(!viewport)return false;
            const r=viewport.getBoundingClientRect();
            return [...viewport.querySelectorAll('.participant-box,.sequence-stage-message>text')].some(n=>{
              const b=n.getBoundingClientRect();
              return b.width>0 && b.left>=r.left-1 && b.right<=r.right+1 && b.top>=r.top-1 && b.bottom<=r.bottom+1;
            });
          },await figure.getAttribute('id'));
          const size=await page.evaluate(()=>({body:document.documentElement.scrollWidth,viewport:innerWidth}));
          assert(size.body<=size.viewport+1,JSON.stringify(size));
          await figure.screenshot({path:path.join(output,`${c.key}-${width}-${mode}.png`)});
          if(config.capture_canvas && width===(config.widths || [1440,390])[0] && mode==='live') {
            const canvas=await svg.evaluate(n=>({svg:n.outerHTML,width:n.width.baseVal.value,height:n.height.baseVal.value,styles:[...document.querySelectorAll('style')].map(s=>s.textContent).join('\n')}));
            const html='<meta charset="utf-8"><style>'+canvas.styles+'</style><style>body{margin:0;padding:0}.diagram-viewport{max-height:none;overflow:visible;border:0}.diagram-viewport .connected-overview{width:var(--map-wide-width);height:var(--map-wide-height)}.map-wide{display:inline!important}.map-narrow{display:none!important}</style><div class="diagram-viewport">'+canvas.svg+'</div>';
            fs.writeFileSync(path.join(output,c.key+'-canvas.html'),html,{flag:'wx'});
            const review=await context.newPage();await review.setViewportSize({width:Math.ceil(canvas.width),height:Math.min(1000,Math.ceil(canvas.height))});
            await review.setContent(html);await review.evaluate(()=>document.fonts.ready);await review.screenshot({path:path.join(output,c.key+'-canvas.png'),fullPage:true});await review.close();
          }
          if(mode==='live'&&await svg.evaluate(n=>n.classList.contains('spatial-world'))){await figure.locator('[data-diagram-action=reset]').click();await figure.locator('[data-diagram-action=in]').click();}
          let visual_geometry=null;
          if(config.visual_geometry) {
            visual_geometry=await require('./diagram_geometry.cjs').inspectDiagram(svg,d,pub.prose);
            fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-geometry.json`),JSON.stringify(visual_geometry,null,2),{flag:'wx'});
            if(!config.geometry_report_only) assert.deepEqual(visual_geometry.errors,[],'actual displayed-label and glyph/path geometry');
          }
          const svg_bytes=await svg.evaluate(n=>new TextEncoder().encode(n.outerHTML).length);
          if(config.orientation_only) {
            results.push({entry,visual_geometry,case:c.key,width,mode,realization:pub.provenance.realization_fingerprint,publication:pub.provenance.publication_id,semantic_fingerprint:d.semantic_fingerprint,svg_bytes,load_ms,renderer:(config.renderer||'volicord-static-svg/23'),evidence_journey:'not_exercised'});
            await context.close();continue;
          }
          if(config.context_reading) {
            const context=await require('./diagram_context.cjs').inspectReadingContext(page,figure,d,pub.prose,
              (direction,id)=>page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-reading-${direction}-${id}.png`)}));
            fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-reading.json`),JSON.stringify(context,null,2),{flag:'wx'});
            assert.deepEqual(context.errors,[],'local scope at ordinary forward/reverse reading positions');
          }
          const textFocus=await require('./diagram_focus.cjs').inspectTextOriginFocus(figure);
          fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-text-focus.json`),JSON.stringify(textFocus,null,2),{flag:'wx'});
          assert.deepEqual(textFocus.errors,[],'all selectable guards and state owners have a non-color keyboard focus cue');
          if(textFocus.observations.length) await page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-text-focus.png`)});
          if(config.precise_return && mode==='live') {
            await figure.locator('[data-diagram-scale]').fill('100');
            await figure.locator('[data-diagram-scale]').press('Enter');
            await figure.locator('[data-diagram-action=in]').click();
            assert.equal(await figure.locator('.diagram-scale').textContent(),'125%');
            await figure.locator('[data-diagram-action=reset]').click();
            await figure.locator('[data-diagram-action=expand]').click();
            assert.equal(await figure.locator('[data-diagram-action=expand]').getAttribute('aria-expanded'),'true');
            const viewport=figure.locator('.diagram-viewport');await viewport.focus();
            await page.keyboard.press('ArrowRight');await sleep(100);
            const pan=await viewport.evaluate(n=>({left:n.scrollLeft,overflow:n.scrollWidth>n.clientWidth}));
            if(pan.overflow) assert(pan.left>0,'native keyboard pan');
          }
          const element=figure.locator('svg a[id$="-'+c.element+'"]');assert.equal(await element.count(),1);
          const elementId=await element.getAttribute('id');
          // Exact native SVG/text anchor access, then the actual selected Source.
          await element.focus();
          // Native SVG focus can scroll its viewport. Observe selection only
          // after that separate keyboard-navigation action has settled.
          // Native no-JS documents do not schedule animation callbacks. Force
          // layout synchronously there; enabled documents still settle paint.
          if(mode==='no-js') await element.evaluate(n=>n.getBoundingClientRect().toJSON());
          else await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
          await page.evaluate(id=>{window.__diagramActivation=null;document.addEventListener('click',event=>{const n=event.target.closest('a.diagram-element');if(n?.id===id){const v=n.closest('.diagram-viewport');window.__diagramActivation={left:v.scrollLeft,top:v.scrollTop,y:scrollY,viewportTop:v.getBoundingClientRect().top,elementTop:n.getBoundingClientRect().top,figureTop:n.closest('figure').scrollTop,figurePosition:getComputedStyle(n.closest('figure')).position,figureRect:n.closest('figure').getBoundingClientRect().toJSON(),meaning:[...n.querySelectorAll('text')].map(t=>({text:t.textContent,box:t.getBoundingClientRect()})).filter(t=>t.box.height>0&&t.box.top>=160&&t.box.bottom<=innerHeight).map(t=>({text:t.text,top:t.box.top,left:t.box.left}))};}},{capture:true});},elementId);
          const task={unit_index:c.unit,citation_index:c.citation,citation,realization_fingerprint:pub.provenance.realization_fingerprint};
          const pending=mode==='live'?citationResponse(page,task,0):null;
          await page.keyboard.press('Enter');
          const prior=await page.evaluate(()=>window.__diagramActivation);
          if(mode==='live') {assert(prior,'browser position at actual element activation');assert(prior.meaning.length,'actual visible meaning at activation');}
          if(mode==='live') {
            await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
            const selected=await figure.locator('.diagram-viewport').evaluate(n=>({y:scrollY,left:n.scrollLeft,top:n.scrollTop}));
            fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-local-selection-context.json`),JSON.stringify({prior,selected},null,2),{flag:'wx'});
            for(const coordinate of ['y','left','top']) assert(Math.abs(selected[coordinate]-prior[coordinate])<=1,'element selection preserves the visible figure '+coordinate+' '+JSON.stringify({prior,selected}));
          }
          const claimId=(await element.getAttribute('href')).slice(1);
          const claim=page.locator('[id="'+claimId+'"]');
          if(mode==='live') {
            assert.equal(await page.locator('body').getAttribute('data-source-open'),'false','element selection opens only its local explanation');
            assert.equal(await page.locator('.source-point[data-selected=true]').count(),0,'no implicit Source selection');
            assert.equal(await claim.getAttribute('data-active'),'true','exact local explanation selected');
          }
          const captionBefore=await figure.evaluate(n=>{const caption=n.querySelector(':scope > .diagram-caption,:scope > .shared-diagram-basis'),visual=n.querySelector(':scope > .diagram-full-view');return !!caption&&!!visual&&!!(caption.compareDocumentPosition(visual)&Node.DOCUMENT_POSITION_FOLLOWING);});
          assert.equal(captionBefore,true,'figure description precedes its visual');

          if(config.capture_sources) await claim.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-detail.png`)});
          const native_navigation=[];
          if(config.native_navigation && mode==='live') {
            const receipt=path.join(output,`${c.key}-${width}-${mode}-native`);
            native_navigation.push(await nativeLinkNavigation(page,claim.locator('a.diagram-return'),receipt+'-return'));
            const toc=page.locator('.document-nav');
            await toc.locator(':scope > summary').click();
            native_navigation.push(await nativeLinkNavigation(page,toc.locator('.toc-primary a').last(),receipt+'-outline'));
            await toc.locator(':scope > summary').click();
          }
          if(config.connection_details) {
            const edge=(d.meaning.relations||d.meaning.groups.flatMap(g=>g.messages)).find(e=>e.id===c.element);
            if(edge) {
              const label=l=>l.text;
              const nodes=d.meaning.nodes||d.meaning.participants;
              // The reader presents direction/context in the claim header and
              // the authored wording below it. The old endpoint-card DOM is
              // deliberately hidden; it is not a displayed geometry oracle.
              const heading=claim.locator('.diagram-claim-header > h3');
              const wording=claim.locator(':scope > .diagram-selected-label');
              const endpoints=[edge.from,edge.to].map(id=>label(nodes.find(n=>n.id===id).label));
              assert((await heading.textContent()).includes(endpoints.join(' → ')),'visible header keeps independently admitted directed endpoints');
              assert.equal(await wording.textContent(),label(edge.label),'visible authored connection wording');
              const condition=edge.condition||(d.meaning.groups||[]).find(g=>g.messages.some(m=>m.id===edge.id))?.condition;
              if(condition) assert((await heading.textContent()).includes(label(condition)),'visible connection keeps its actual condition');
              for(const visible of [heading,wording]) {
                assert(await visible.isVisible(),'selected connection text is displayed');
                const box=await visible.boundingBox();assert(box&&box.width<=width-32,'displayed selected connection fits the reading width');
                const geometry=await visible.evaluate(n=>({width:n.clientWidth,scroll:n.scrollWidth,height:n.clientHeight,font:getComputedStyle(n).fontSize}));
                assert(geometry.height>0&&geometry.scroll<=geometry.width+1,'displayed connection text is not horizontally clipped');
              }
              if(config.capture_sources) await claim.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-connection.png`)});
            }
          }
          // A claim may expose only its relevant subset of unit citations.
          // Select the independently specified original coordinates, not the
          // position of a filtered button in the selected detail.
          const boundPoint=page.locator('.source-point[data-reader-publication="'+pub.provenance.publication_id+'"][id$="-p'+(c.unit+1)+'-c'+(c.citation+1)+'"]');
          assert.equal(await boundPoint.count(),1,'exact independently selected citation origin');
          const boundPointId=await boundPoint.getAttribute('id');
          const action=claim.locator('a.evidence-link');assert.equal(await action.count(),1,'one quiet complete-family action');
          const family=JSON.parse(await action.getAttribute('data-citation-targets'));
          const nativeId=family.map(h=>h.slice(1)).find(id=>id.endsWith('-source-c'+(c.citation+1)));
          assert(nativeId,'critical purpose is in the complete native family');
          assert.equal(await page.locator('[id="'+nativeId+'"]').getAttribute('data-selected-point'),boundPointId,'native origin keeps independently selected citation');
          const selectedStarted=Date.now();
          // Both consumers require explicit Source inspection after selection.
          async function openSelectedEvidence() {
            await action.click();
            // Opening a family initially selects its first citation. The picker
            // belongs to that active point until the requested range is chosen.
            const picker=page.locator('.source-point[data-selected] > .evidence-choice-picker select');
            const target='#'+nativeId+'!'+claimId;
            if(await picker.count() && await picker.inputValue()!==target) await picker.selectOption(target);
          }
          if(mode==='live') await openSelectedEvidence();
          else {
            await action.click();
            if((await action.getAttribute('href')).slice(1)!==nativeId) {
              const initial=await citationPoint(page,await action.getAttribute('href'));
              const native=await nativeEvidenceContext(initial);
              await native.locator('.native-range-selector>summary').click();
              await native.locator('a[href="#'+nativeId+'"]').click();
            }
          }
          const pointId=boundPointId;
          const point=page.locator('[id="'+pointId+'"]');
          if(mode==='live') {
            // The Reader automatically assembles bounded HTTP chunks. Its
            // complete DOM is not one transport page; inspect the actual
            // response stream with the shared exact-binding/range control.
            try {await criticalBytes(page,point,task,false,pending);}
            finally {pending.dispose();}
            assert.equal(await (await embeddedCode(point)).textContent(),expected,'all critical implementing bytes across bounded pages');
          } else {
            const code=await (await openEmbeddedCode(point)).allTextContents();
            assert(code.includes(expected),'offline/no-JS complete exact implementing bytes');
            await returnFromEmbeddedCode(point);
          }
          const selected_evidence_ms=Date.now()-selectedStarted;
          const returnStarted=Date.now();let return_ms=null;
          if(config.capture_sources) await page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-source.png`)});
          if(config.precise_return && mode==='live') {
            await page.keyboard.press('Escape');
            await page.waitForFunction(id=>document.activeElement?.id===id,elementId);
            await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));await sleep(100);
            const restored=await figure.locator('.diagram-viewport').evaluate(n=>({left:n.scrollLeft,top:n.scrollTop,y:scrollY,viewportTop:n.getBoundingClientRect().top,elementTop:document.activeElement.getBoundingClientRect().top,figureTop:n.closest('figure').scrollTop,figurePosition:getComputedStyle(n.closest('figure')).position,figureRect:n.closest('figure').getBoundingClientRect().toJSON(),meaning:[...document.activeElement.querySelectorAll('text')].map(t=>({text:t.textContent,box:t.getBoundingClientRect()})).filter(t=>t.box.height>0&&t.box.top>=160&&t.box.bottom<=innerHeight).map(t=>({text:t.text,top:t.box.top,left:t.box.left}))}));
            fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-return-observation.json`),JSON.stringify({prior,restored},null,2),{flag:'wx'});
            for(const coordinate of ['left','top','y','viewportTop','elementTop']) assert(Math.abs(restored[coordinate]-prior[coordinate])<=5,'exact figure/reading return '+coordinate+' '+JSON.stringify({prior,restored}));
            assert.deepEqual(restored.meaning.map(t=>t.text),prior.meaning.map(t=>t.text),'same visible meaning after code return');
            for(let i=0;i<prior.meaning.length;i++)for(const axis of ['top','left'])assert(Math.abs(prior.meaning[i][axis]-restored.meaning[i][axis])<=5,'visible label position after return');
            if(config.route_aliases&&width===320){
              const route=await require('./diagram_context.cjs').inspectRouteAlias(page,figure,element,claim,action,point);
              fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-route.json`),JSON.stringify(route,null,2),{flag:'wx'});
            }
            if(config.capture_sources) await page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-returned.png`)});
            return_ms=Date.now()-returnStarted;
            assert.equal(await figure.locator('.diagram-alternative,.diagram-relations,.diagram-timeline').count(),0,'one normal semantic scene');
            await element.focus();await page.keyboard.press('Enter');await openSelectedEvidence();
            const deep=page.url();await page.reload({waitUntil:'load'});
            await citationReady(point);
            assert.equal(page.url(),deep,'same exact publication/claim deep link');
            await page.keyboard.press('Escape');
            await page.waitForFunction(id=>document.activeElement?.id===id,elementId);
            const descriptionSteps=await require('./diagram_description_steps.cjs').inspect(page,figure);
            fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-description-steps.json`),JSON.stringify(descriptionSteps,null,2),{flag:'wx'});
            if(config.adverse_navigation){
              const checks=await require('./evidence_interactions.cjs').inspect(page,context,{address:base+query,figureId:await figure.getAttribute('id'),elementId,claimId,sourceId:pointId,width});
              fs.writeFileSync(path.join(output,`${c.key}-${width}-${mode}-interactions.json`),JSON.stringify(checks,null,2),{flag:'wx'});
            }
            if(config.faults && c.faults!==false) for(const reason of failureReasons) {
              await page.goto(base+query,{waitUntil:'load'});
              const failedPublication=await (await citationInspection(point)).getAttribute('data-publication-id');
              const independent=await page.locator('[data-reader-publication]').evaluateAll((ns,id)=>ns.filter(n=>n.dataset.readerPublication!==id).map(n=>({id:n.id,publication:n.dataset.readerPublication,html:n.outerHTML})),failedPublication);
              assert(await page.locator('.appendix > .cited-code pre.code-region').count()>1,'multiple original cached Source payloads challenge publication-wide withholding');
              await page.route(/\/citation\?/,route=>route.fulfill({status:410,contentType:'application/json',body:JSON.stringify({reason,publication_readable:false})}));
              await element.focus();await page.keyboard.press('Enter');await action.click();
              await page.waitForFunction(id=>document.getElementById(id)?.dataset.unavailable==='true',await figure.getAttribute('id'));
              assert.equal(await figure.locator('svg,.diagram-alternative,.diagram-claim').count(),0,'known failure removes all cached diagram meanings');
              assert.equal(await page.locator('.appendix > .cited-code[data-reader-publication="'+failedPublication+'"] pre.code-region').count(),0);
              assert.equal(await page.locator('[data-reader-publication]').evaluateAll((ns,id)=>ns.filter(n=>n.dataset.readerPublication===id).reduce((count,n)=>count+n.querySelectorAll('pre.code-region,.claim-quote,.unit-text,svg,.diagram-text,a.evidence-link').length,0),failedPublication),0,'no hidden code, prose, caption or evidence alias survives known publication loss');
              assert.deepEqual(await page.locator('[data-reader-publication]').evaluateAll((ns,id)=>ns.filter(n=>n.dataset.readerPublication!==id).map(n=>({id:n.id,publication:n.dataset.readerPublication,html:n.outerHTML})),failedPublication),independent,'independently published name/summary content is unchanged');
              await page.keyboard.press('Escape');
              assert(await page.locator('[id=\"'+claimId+'\"]').count(),'opaque exact return survives withholding');
              await page.unroute(/\/citation\?/);
            }
          } else if(config.precise_return) {
            await (await nativeEvidenceContext(point)).locator('a.return:visible').click();
            assert.equal(await page.evaluate(()=>location.hash),'#'+elementId,'exact native no-script return');
            if(config.capture_sources) await page.screenshot({path:path.join(output,`${c.key}-${width}-${mode}-returned.png`)});
          } else {
            await (await nativeEvidenceContext(point)).locator('a.return:visible').click();
            await page.goBack(); // native history also preserves script-free access
          }
          if(return_ms===null)return_ms=Date.now()-returnStarted;
          assert.deepEqual(errors,[]);assert.deepEqual(external,[]);
          results.push({entry,visual_geometry,native_navigation,case:c.key,width,mode,language:c.language,ui_locale:c.ui_locale||c.language,publication:pub.provenance.publication_id,realization:pub.provenance.realization_fingerprint,semantic_fingerprint:d.semantic_fingerprint,element:elementId,unit:c.unit,citation:c.citation,exact_source_bytes:Buffer.byteLength(expected),svg_bytes,load_ms,selected_evidence_ms,return_ms,html_bytes:fs.statSync(c.offline).size,controlled_failure_reasons:mode==='live'&&config.faults&&c.faults!==false?failureReasons:[],external_requests:external,renderer:(config.renderer || 'volicord-static-svg/23')});
          await context.close();
        }
      } catch(error) {
        if(activePage && !activePage.isClosed()) {
          const observed=await activePage.evaluate(()=>({url:location.href,focus:document.activeElement?.outerHTML.slice(0,1000),sourceOpen:document.body.dataset.sourceOpen,selected:[...document.querySelectorAll('.source-point[data-selected]')].map(n=>n.id),expanded:[...document.querySelectorAll('.diagram-expanded')].map(n=>n.id)})).catch(()=>null);
          fs.writeFileSync(path.join(output,c.key+'-failure-state.json'),JSON.stringify(observed,null,2),{flag:'wx'});
          await activePage.screenshot({path:path.join(output,c.key+'-failure.png')}).catch(()=>{});
        }
        throw error;
      } finally {child.kill('SIGTERM');fs.closeSync(log);}
    }
    assert.equal(hash(config.viewer),executionIdentities.viewer,'executable unchanged during browser checks');
    assert.equal(hash(__filename),executionIdentities.driver,'driver unchanged during browser checks');
    fs.writeFileSync(path.join(output,'result.json'),JSON.stringify({status:'passed',coverage:{mode:config.complete_publications?'whole_publications':'selected_cases',...coverage},observations:results,identities:executionIdentities,korean_fonts:koreanFonts,human_acceptance:'unobserved'},null,2),{flag:'wx'});
    process.stdout.write(JSON.stringify({status:'passed',observations:results.length})+'\n');
  } finally {await browser.close();}
})().catch(e=>{fs.writeFileSync(path.join(output,'failure.txt'),e.stack,{flag:'wx'});console.error(e);process.exitCode=1;});

}
