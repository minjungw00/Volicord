// Read-only journeys through the actual grouped draft, against frozen original facts.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {pathToFileURL}=require('node:url');
const {citationPoint,openEmbeddedCode,returnFromEmbeddedCode}=require('./product_review_controls.cjs');

function inventory(){
  const doc=document.querySelector('.snapshot-page[id^="work-"] .doc');
  const intro=doc.querySelector('[data-original-summary]')||doc.querySelector('.doc-head [data-question="Synopsis"]');
  const units=[...doc.querySelectorAll('.unit[id]')].filter(n=>n.querySelector(':scope > .unit-text')).map(n=>[n.id,n.querySelector(':scope > .unit-text').textContent]).sort();
  const identified=[...document.querySelectorAll('[id]')];
  return {units,texts:[...doc.querySelectorAll('.unit-text')].map(n=>n.textContent).sort(),
    ids:identified.filter(n=>!n.closest('svg')||n.matches('a')).map(n=>n.id),allIds:identified.map(n=>n.id),
    code:[...document.querySelectorAll('pre.code-region code')].map(n=>n.textContent).sort(),
    goal:doc.querySelector('blockquote.goal').textContent,
    canonicalLimits:[...doc.querySelectorAll('.limits-section p')].filter(n=>n.textContent.startsWith('최신 Checkpoint에 기록된 한계:')).map(n=>n.textContent),
    sourceLimitText:doc.querySelector('.reading-warning').textContent,
    intro:{id:intro.closest('[id]').id,text:intro.textContent},
    json:doc.querySelector('[id$="-full-verification"] pre').textContent,
    raw:[...doc.querySelectorAll('pre:not(.code-region,.diagram-text)')].map(n=>n.textContent).sort(),
    duplicateDiagramIds:[...doc.querySelectorAll('.diagram-timeline[id],.diagram-timeline [id]')].map(n=>n.id),
    diagramRoles:[...doc.querySelector('.diagram-full-view .diagram-viewport svg').querySelectorAll('a.diagram-element')].map(n=>[n.id,n.getAttribute('href'),n.getAttribute('aria-label')]).sort(),
    diagramClaims:[...doc.querySelectorAll('.diagram-claim')].map(n=>({id:n.id,context:n.querySelector('.diagram-claim-context').textContent.replace(/^원래 주장과 중요한 조건/,''),citations:n.querySelector('[data-citation-targets]')?JSON.parse(n.querySelector('[data-citation-targets]').dataset.citationTargets):[...n.querySelectorAll('a.evidence-link')].map(a=>a.getAttribute('href'))})),
    diagramCaptionCitations:[...doc.querySelector('.diagram-caption').querySelectorAll('.evidence-actions a')].flatMap(n=>n.dataset.citationTargets?JSON.parse(n.dataset.citationTargets):[n.getAttribute('href')]),
    timelineReturns:[...document.querySelectorAll('.appendix a.return[href]')].filter(n=>doc.querySelector('.diagram-timeline')?.querySelector('[id="'+n.getAttribute('href').slice(1)+'"]')).map(n=>({origin:n.closest('.source-origin-target,.source-point').id,target:n.getAttribute('href').replace(':timeline-','-')})),
    citations:[...doc.querySelectorAll('.unit > .evidence-actions')].map(n=>({unit:n.parentElement.id,links:[...n.querySelectorAll('a.evidence-link')].map(a=>({href:a.getAttribute('href'),origin:a.dataset.origin}))})),
    checks:[...doc.querySelectorAll('.verification-check')].map(n=>[...n.children].filter(n=>n.matches('h4, dl, blockquote')).map(n=>n.textContent))};
}

(async()=>{
  const c=JSON.parse(fs.readFileSync(process.argv[2])),out=path.resolve(c.work_layout_output);
  assert.ok(out.includes('/rebuild/.local/'));fs.mkdirSync(out);
  const manifest=JSON.parse(fs.readFileSync(path.join(c.output,'manifest.json'))),rows=[],staticRows=[];
  const browser=await require(c.playwright).chromium.launch({executablePath:c.chromium,args:['--no-sandbox'],env:{...process.env,FONTCONFIG_FILE:c.fontconfig}});
  let failure;
  try{
    for(const source of c.cases.filter(n=>n.work)){
      const baseline=await browser.newPage({javaScriptEnabled:false});await baseline.goto(pathToFileURL(source.offline).href+'#work-'+source.work);
      const original=await baseline.evaluate(inventory);await baseline.close();
      const pub=JSON.parse(fs.readFileSync(source.public));
      for(const candidate of manifest.candidates.filter(n=>n.id.startsWith(source.key+'-')&&n.editorial==='edited')){
        for(const scripted of [false,true])for(const width of [1440,1024,768,390,320]){
          const context=await browser.newContext({viewport:{width,height:1000},javaScriptEnabled:scripted}),page=await context.newPage();page.setDefaultTimeout(6000);
          const external=[],errors=[];page.on('pageerror',e=>errors.push(String(e)));await context.route('**/*',r=>{if(r.request().url().startsWith('file:'))return r.continue();external.push(r.request().url());return r.abort();});
          try{
            const url=pathToFileURL(path.join(c.output,candidate.file)).href+'#work-'+source.work;
            await page.goto(url);await page.evaluate(()=>document.fonts.ready);
            const actual=await page.evaluate(inventory);
            const retired=original.units.filter(([id])=>/-p(15|20)$/.test(id));
            assert.deepEqual(retired.map(([,text])=>text).sort(),['무엇을 확인했다고 보고했나','호출 연결과 원래 기록의 근거'].sort(),'only known obsolete presentation headings may be retired');
            assert.deepEqual(actual.units,original.units.filter(([id])=>!retired.some(([old])=>old===id)),'all substantive original units and their identities survive');
            assert.deepEqual(actual.texts,original.texts.filter(text=>!retired.some(([,old])=>old===text)),'body prose stays exact; obsolete headings are removed rather than archived');
            assert.deepEqual(actual.code,original.code,'one physical copy of every original code payload');
            assert.deepEqual(actual.checks,original.checks,'each complete original verification fact appears once');
            assert.equal(actual.goal,original.goal);assert.equal(actual.json,original.json);
            assert.deepEqual(await page.locator('[id$="-limit-originals"] .unit-text').allTextContents(),original.canonicalLimits,'the exact recorded limit quote moves to verification originals');
            assert.equal(await page.locator('[id$="-limit-originals"] .reading-warning').textContent(),original.sourceLimitText,'original source-observation limitations remain intact');
            assert.deepEqual(actual.canonicalLimits,[],'the explanation layer no longer repeats the canonical original');
            assert.deepEqual(actual.raw,original.raw,'every original record/provenance payload remains byte-exact');
            assert.deepEqual(actual.diagramRoles,original.diagramRoles,'the sole drawing retains every original selectable role and exact claim target');
            assert.deepEqual(actual.diagramClaims,original.diagramClaims,'all original claims, conditions and complete citation families survive');
            assert.deepEqual(actual.diagramCaptionCitations,original.diagramCaptionCitations,'caption keeps its exact separately bound evidence family');
            for(const id of original.ids)if(!original.duplicateDiagramIds.includes(id))assert.ok(actual.ids.includes(id),'original fragment lost: '+id);
            assert.equal(await page.locator('a[href]').evaluateAll((ns,retired)=>ns.some(n=>retired.includes(n.getAttribute('href').slice(1))),original.duplicateDiagramIds),false,'no return path targets the removed duplicate timeline');
            assert.equal(new Set(actual.allIds).size,actual.allIds.length,'unique fragment identities');
            const groupState=await page.locator('.doc[data-work-layout]').evaluate(doc=>({
              groups:[...doc.querySelectorAll(':scope > [data-reading-group]')].map(n=>n.dataset.readingGroup),
              headingNumbers:[...doc.querySelectorAll('[data-section-number]')].map(n=>[n.dataset.sectionNumber,getComputedStyle(n,'::before').content]),
              history:doc.querySelector('.recorded-timeline').closest('[data-reading-group]').dataset.readingGroup,
              historyPeer:doc.querySelector('.recorded-timeline').closest('[id$="-record-history"]').parentElement.dataset.readingGroup,
              commands:[...doc.querySelectorAll('.verification-execution')].map(n=>[n.closest('[data-reading-group]').dataset.readingGroup,n.open]),
              rawCommands:doc.querySelector('[id$="-verification-originals"]').querySelectorAll('.verification-execution').length,
              primary:[...doc.querySelector('[data-reading-group="work"]').querySelectorAll('h2')].map(n=>n.textContent),
              navGroups:doc.querySelectorAll('.document-nav .work-toc-group').length,
            }));
            assert.deepEqual(groupState.groups,['work','checks','records']);assert.equal(groupState.history,'records');
            assert.equal(groupState.historyPeer,'records','history is a peer of original instructions and full evidence');
            assert.equal(groupState.rawCommands,groupState.commands.length,'raw verification is the sole detailed-record destination');
            assert.ok(groupState.commands.length>0);assert.ok(groupState.commands.every(([group,open])=>group==='records'&&!open));
            assert.equal(groupState.navGroups,3);assert.equal(groupState.headingNumbers.length,3);
            groupState.headingNumbers.forEach(([number,content],i)=>{assert.equal(number,String(i+1).padStart(2,'0'));assert.equal(content,JSON.stringify(number));});
            assert.ok(!groupState.primary.some(s=>/기록의 흐름|호출 연결과 원래 기록|무엇을 확인/.test(s)));

            const figure=page.locator('.work-overview'),viewport=figure.locator('.diagram-stage > .diagram-viewport').first(),svg=viewport.locator(':scope > svg');
            await figure.scrollIntoViewIfNeeded();
            await page.waitForFunction(()=>{const v=document.querySelector('.work-overview .diagram-stage > .diagram-viewport'),b=v.querySelector('svg').getBoundingClientRect();return b.height>0&&Math.abs(b.width-(v.clientWidth-24))<2;});
            assert.equal(await svg.count(),1,'one primary drawing without an overview copy');
            await page.screenshot({path:path.join(out,`${candidate.id}-${scripted}-${width}-overview.png`)});
            if(scripted&&candidate.navigation==='camera'){
              await figure.locator('[data-world-action="reset"]').click();
              assert.match(await figure.locator('output').textContent(),/^75%/);
              await figure.locator('[data-world-action="fit"]').click();
            }else{
              await figure.locator('[data-native-scale="read"]').check();
              assert.equal(await svg.evaluate(n=>getComputedStyle(n).zoom),'0.75');
              await figure.locator('[data-native-scale="auto"]').check();
            }

            // The complete citation set of every paragraph remains accessible.
            for(const entry of original.citations){
              const unit=page.locator('[id="'+entry.unit+'"]'),text=unit.locator(':scope > p.unit-text');
              if(!await text.count()||!entry.links.length)continue;
              assert.equal(await unit.locator(':scope > .evidence-actions a').count(),1);
              const action=unit.locator('.paragraph-evidence-action');
              assert.equal(await action.getAttribute('href'),entry.links[0].href,'single action directly selects an actual citation');
              assert.deepEqual(JSON.parse(await action.getAttribute('data-citation-targets')),entry.links.map(n=>n.href),'complete exact citation set');
              const target=page.locator('[id="'+entry.links[0].href.slice(1)+'"]');
              assert.deepEqual(await target.locator(':scope > .paragraph-source-picker select option').evaluateAll(ns=>ns.map(n=>n.value)),entry.links.map(n=>n.href));
            }
            for(const claim of original.diagramClaims)for(const href of claim.citations){
              const point=page.locator('[id="'+href.slice(1)+'"]');
              assert.equal(await point.locator(':scope > .paragraph-source-picker').count(),1,'one range chooser per exact diagram source alias');
              assert.deepEqual(await point.locator(':scope > .paragraph-source-picker option').evaluateAll(ns=>ns.map(n=>n.value)),claim.citations,'the chooser retains the original complete claim family');
            }
            // Multiple code citations, a material condition, and report facts use
            // the same actual keyboard route into a single evidence pane.
            for(const index of [8,12,16]){
              const originalEntry=original.citations.find(n=>n.unit.endsWith('-p'+index));if(!originalEntry?.links.length)continue;
              const unit=page.locator('[id="'+originalEntry.unit+'"]');
              await page.evaluate(id=>{let n=document.getElementById(id);while(n){if(n.tagName==='DETAILS')n.open=true;n=n.parentElement;}},originalEntry.unit);
              const action=unit.locator('.paragraph-evidence-action');await action.focus();await page.keyboard.press('Enter');
              assert.equal(new URL(page.url()).hash,originalEntry.links[0].href,'one action reaches the selected evidence directly');
              for(let i=0;i<originalEntry.links.length;i++){
                const href=originalEntry.links[i].href;
                const current=page.locator('[id="'+decodeURIComponent(new URL(page.url()).hash.slice(1))+'"]');
                if(scripted){await current.locator(':scope > .paragraph-source-picker select').selectOption(href);}
                else{
                  const fallback=current.locator(':scope > .paragraph-source-picker .native-range-list');
                  if(!await fallback.evaluate(n=>n.open)){await fallback.locator(':scope > summary').focus();await page.keyboard.press('Enter');}
                  const link=fallback.locator('.paragraph-evidence-list a').nth(i);await link.focus();await page.keyboard.press('Enter');
                }
                await page.waitForFunction(href=>decodeURIComponent(location.hash)===href,href);
                const point=await citationPoint(page,href);await point.waitFor({state:'visible'});
                const citation=pub.prose[index-1]?.citations[i];
                if(citation&&await point.getAttribute('data-cited-code')){
                  const expected=fs.readFileSync(path.join(source.repository,citation.locator)).subarray(citation.start_byte,citation.end_byte).toString();
                  assert.equal(await(await openEmbeddedCode(point)).textContent(),expected);await returnFromEmbeddedCode(point);
                }
              }
              const active=page.locator('[id="'+decodeURIComponent(new URL(page.url()).hash.slice(1))+'"]');
              const back=active.locator(':scope > .point-bar a.return');await back.focus();await page.keyboard.press('Enter');
              assert.equal(new URL(page.url()).hash,'#'+originalEntry.unit);
            }

            // Closed original records must be reachable from the real document
            // navigation and on a fresh direct-fragment load without JavaScript.
            const nav=page.locator('.doc[data-work-layout] .document-nav');await nav.evaluate(n=>n.open=true);
            const originalNav=nav.locator('.work-toc-group').last();
            const rawLink=originalNav.locator('a').last(),href=await rawLink.getAttribute('href');await rawLink.focus();await page.keyboard.press('Enter');
            if(scripted)assert.equal(await nav.evaluate(n=>n.open),false,'TOC selection closes its overlay');
            else if(await nav.evaluate(n=>n.open)){await nav.locator(':scope > summary').focus();await page.keyboard.press('Enter');}
            const raw=page.locator('[id="'+href.slice(1)+'"]');await raw.locator('summary').first().waitFor({state:'visible'});
            if(!await raw.evaluate(n=>n.open)){await raw.locator(':scope > summary').focus();await page.keyboard.press('Enter');}
            const targetBox=await raw.locator(':scope > summary').boundingBox(),navBox=await nav.boundingBox();
            assert.ok(targetBox.y>=navBox.y+navBox.height,'selected original heading remains below persistent TOC');
            const recordsLink=page.locator('.verification-report .verification-records-return'),recordsHref=await recordsLink.getAttribute('href');await recordsLink.focus();await page.keyboard.press('Enter');
            const records=page.locator('[id="'+recordsHref.slice(1)+'"]');
            if(!await records.evaluate(n=>n.open)){await records.locator(':scope > summary').focus();await page.keyboard.press('Enter');}
            const command=records.locator('.verification-execution').first();await command.locator(':scope > summary').focus();await page.keyboard.press('Enter');
            assert.ok(await command.evaluate(n=>n.open));
            const checkId=await command.locator('.verification-check').first().getAttribute('id');
            await page.goto(url.split('#')[0]+'#'+checkId);await page.locator('[id="'+checkId+'"]').waitFor({state:'visible'});
            await page.goto(url.split('#')[0]+'#'+original.intro.id);
            const originalIntro=page.locator('.doc [data-original-summary]');await originalIntro.waitFor({state:'visible'});
            assert.equal(await originalIntro.textContent(),original.intro.text,'the original intro fragment reveals the exact original passage');
            const introBox=await originalIntro.boundingBox(),introNav=await nav.boundingBox();
            assert.ok(introBox.y>=introNav.y+introNav.height&&introBox.y+introBox.height<=1000,'the original passage is in view below the persistent contents');
            const limitsLink=page.locator('.limits-section a[href$="-limit-originals-content"]');await limitsLink.focus();await page.keyboard.press('Enter');
            assert.ok(await page.locator('[id$="-limit-originals"]').evaluate(n=>n.open),'native/scripted limit navigation opens the original text, not just its closed summary');
            assert.ok(original.timelineReturns.length>0,'frozen source aliases supply a real former timeline return');
            const former=original.timelineReturns[0];await page.goto(url.split('#')[0]+'#'+former.origin);
            const formerPoint=page.locator('[id="'+former.origin+'"]');
            const formerReturn=formerPoint.locator('a.return').filter({visible:true}).first();
            assert.equal(await page.locator(scripted?'.appendix .evidence-range-select:visible':'.appendix .native-range-list:visible').count(),1,'only the selected source context exposes a range chooser');
            assert.equal(await formerReturn.getAttribute('href'),former.target);
            await formerReturn.focus();await page.keyboard.press('Enter');
            assert.equal(new URL(page.url()).hash,former.target,'old source aliases return to the exact primary semantic role');
            assert.ok(await page.locator('.diagram-stage svg [id="'+former.target.slice(1)+'"]').isVisible());
            assert.deepEqual(errors,[]);assert.deepEqual(external,[]);
            rows.push({candidate:candidate.id,scripted,width,original_units:actual.texts.length,code_payloads:actual.code.length,all_citation_sets:true,overview:true,nested_record_navigation:true});
          }catch(error){await page.screenshot({path:path.join(out,`${candidate.id}-${scripted}-${width}-failure.png`)});throw error;}finally{await context.close();}
        }
        staticRows.push({candidate:candidate.id,goal_and_verification_bytes:true});
      }
    }
  }catch(e){failure=e.stack;throw e;}finally{
    fs.writeFileSync(path.join(out,'result.json'),JSON.stringify({status:failure?'failed':'passed',failure,rows,staticRows,unobserved:['physical touch','screen reader','independent first reading','live Runtime lifecycle']},null,2));await browser.close();
  }
  console.log(JSON.stringify({status:'passed',conditions:rows.length}));
})().catch(e=>{console.error(e);process.exitCode=1;});
