// Bounded review admission/measurements; never an oracle for prose meaning.
const fs = require('node:fs'), assert = require('node:assert/strict');
function createOutput(output) {
  // A rerun must have a new identity, including after a failed launch.
  fs.mkdirSync(output, {recursive:false});
}
function publication(caseInput, status) {
  const expected = caseInput.expected_repository_state;
  if (expected !== undefined) {
    assert.ok(['current','missing','stale','unavailable','withheld','deleted','unsupported'].includes(expected), 'explicit repository lifecycle expectation');
    assert.equal(status.repository_explanation?.explanation_state, expected,
      'selected Project repository publication must satisfy its declared case, independently of Work');
  }
  if (caseInput.normal_work) {
    const work = status.work_history.find(w => w.work_item_id === caseInput.normal_work);
    assert.ok(work, 'exact normal Work must exist');
    assert.equal(work.answers.explanation_state, 'current', 'normal article cannot pass as an unavailable control');
  }
  return {repository_state:status.repository_explanation?.explanation_state || 'not_returned',
    work_count:status.work_history.length};
}
function documentMetrics() {
  // Executed in the actual browser; counts include closed secondary layers.
  const codes = [...document.querySelectorAll('code')];
  return {dom_elements:document.querySelectorAll('*').length,
    code_elements:codes.length, token_spans:document.querySelectorAll('code [class^="syn-"]').length,
    code_utf8_bytes:codes.reduce((n,c)=>n+new TextEncoder().encode(c.textContent).length,0),
    visible_text_utf8_bytes:new TextEncoder().encode(document.body.innerText).length};
}
module.exports = {createOutput, publication, documentMetrics};

function sourceCaptureName(destination, offline, task) {
  assert.ok(['repository', 'work'].includes(destination), 'exact Source destination required');
  return (offline ? 'offline-' : '') + destination + '-source'
    + (task ? `-u${task.unit_index}-c${task.citation_index}` : '');
}
module.exports.sourceCaptureName = sourceCaptureName;

// CDP SystemInfo CPU is cumulative OS time across every thread of each process.
// Unlike document TaskDuration, these counters survive navigation. Processes
// lost between samples leave an explicit partial measurement.
function processCpuDelta(before, after) {
  const previous = new Map();
  for (const p of before) {
    assert.ok(!previous.has(p.id) && Number.isFinite(p.cpuTime) && p.cpuTime >= 0, 'valid CPU sample');
    previous.set(p.id,p.cpuTime);
  }
  const seen=new Set();let seconds=0;
  for (const p of after) {
    assert.ok(!seen.has(p.id) && Number.isFinite(p.cpuTime) && p.cpuTime >= 0, 'valid CPU sample');
    seen.add(p.id);
    const delta=p.cpuTime-(previous.get(p.id)||0);
    assert.ok(delta>=0,'process CPU counter regressed');seconds+=delta;
  }
  const omitted=[...previous.keys()].filter(id=>!seen.has(id)).length;
  return {browser_process_cpu_ms:seconds*1000,cpu_processes:after.length,
    cpu_omitted_processes:omitted,cpu_state:omitted?'partial':'observed'};
}
module.exports.processCpuDelta=processCpuDelta;

// Frozen task-to-claim bindings precede browser reading. They are technical
// correspondence expectations, never a prose-entailment or importance oracle.
function sourceTasks(caseInput, destination, answers, language=caseInput.language) {
  const configured=caseInput.source_tasks?.[destination];
  const task=configured?.by_language?configured.by_language[language]:configured;
  assert.ok(task,'explicit Source task applicability required for '+destination);
  assert.ok(answers,'exact selected public answers required');
  if(task.state==='absent') {
    assert.ok(['missing','stale','deleted','withheld','unavailable','unsupported','corrupt'].includes(task.explanation_state),'absence requires an exact non-current state');
    assert.equal(answers.explanation_state,task.explanation_state,'negative case lifecycle changed');
    assert.ok(answers.prose.every(u=>!u.citations.length),'unavailable article discloses no cited code');
    return [];
  }
  assert.equal(answers.explanation_state,'current','required publication must be current');
  if(task.state==='record_only') {
    assert.equal(destination,'work','repository normal outcome requires code reading');
    assert.ok(answers.prose.every(u=>!u.citations.length),'record-only applicability cannot hide code journeys');
    return [];
  }
  assert.equal(task.state,'required','typed Source applicability');
  assert.equal(answers.provenance.realization_fingerprint,task.realization_fingerprint,'task publication replaced');
  assert.ok(Array.isArray(task.claims)&&task.claims.length,'required critical claims cannot be empty');
  const sha=text=>'sha256:'+require('node:crypto').createHash('sha256').update(text).digest('hex');
  return task.claims.map(claim=>{
    assert.ok(Number.isSafeInteger(claim.unit_index)&&claim.unit_index>=0&&Number.isSafeInteger(claim.citation_index)&&claim.citation_index>=0,'exact unit/citation indices');
    const unit=answers.prose[claim.unit_index];assert.ok(unit,'critical unit missing');
    assert.equal(sha(unit.text),claim.text_sha256,'critical claim changed');
    const citation=unit.citations[claim.citation_index];
    assert.deepEqual(citation,claim.citation,'critical Source binding changed or missing');
    assert.equal(sha(Buffer.from(unit.text).subarray(citation.claim_start_byte,citation.claim_end_byte)),citation.claim_sha256,'exact claim bytes');
    return {...claim,text:unit.text,realization_fingerprint:task.realization_fingerprint};
  });
}
module.exports.sourceTasks=sourceTasks;

async function criticalLink(article,task) {
  const unit=article.locator(`.unit[id$="-p${task.unit_index+1}"]`);
  assert.equal(await unit.count(),1,'exact critical unit must be present');
  assert.equal(await unit.locator('.unit-text').textContent(),task.text);
  // Verification and supporting evidence are deliberate reader disclosures.
  // Use their actual controls so a task is never "opened" from a hidden link.
  for(const disclosure of await unit.locator('xpath=ancestor::details').all()) {
    if(!await disclosure.evaluate(n=>n.open))await disclosure.locator(':scope > summary').click();
  }
  await unit.scrollIntoViewIfNeeded();
  const link=unit.locator(`a.evidence-link[href$="-c${task.citation_index+1}"]`);
  assert.equal(await link.count(),1,'critical claim must own its exact Source control');
  return link;
}
async function criticalPoint(point,task) {
  assert.equal(await point.getAttribute('data-source-id'),task.citation.source_id,'critical Source identity');
  assert.equal(await point.locator('.claim-quote').textContent(),Buffer.from(task.text).subarray(task.citation.claim_start_byte,task.citation.claim_end_byte).toString('utf8'),'critical claim span');
}
module.exports.criticalLink=criticalLink;
module.exports.criticalPoint=criticalPoint;

function citationResponse(page,task,offset) {
 const matches=(r,n)=>{const u=new URL(r.url());return u.pathname==='/citation'&&u.searchParams.get('unit')===String(task.unit_index)&&u.searchParams.get('citation')===String(task.citation_index)&&u.searchParams.get('offset')===String(n)&&u.searchParams.get('realization')===task.realization_fingerprint;};
 const responses=new Map();
 const collect=r=>{const n=Number(new URL(r.url()).searchParams.get('offset'));if(matches(r,n))responses.set(n,r);};
 page.on?.('response',collect);
 const pending=page.waitForResponse(r=>matches(r,offset));
 pending.catch(()=>{});
 pending.waitForOffset=n=>responses.has(n)?Promise.resolve(responses.get(n)):page.waitForResponse(r=>matches(r,n));
 pending.dispose=()=>page.off?.('response',collect);
 return pending;
}
// Resolve only an exact native payload alias; expected text/hashes still come
// from the independently recorded Source, never from the compact/render helper.
async function citationPoint(page,href) {
 const target=page.locator('[id="'+href.slice(1)+'"]');
 assert.equal(await target.count(),1,'exact citation fragment must exist');
 const own=await target.getAttribute('data-selected-point');
 return own?page.locator('.source-point[id="'+own+'"]'):target;
}
module.exports.citationPoint=citationPoint;
async function nativeEvidenceContext(point) {
 const alias=point.locator(':scope > .source-origin-target:target');
 const origin=await alias.count()?await alias.getAttribute('data-origin'):null;
 const id=origin?origin+'-evidence-context':null;
 if(!id)return await alias.count()?alias:point;
 const context=point.page().locator('.source-origin-context[id="'+id+'"]');
 // Immutable earlier exports keep their original inline native header.
 if(!await context.count()&&await alias.locator(':scope > .point-bar').count())return alias;
 assert.equal(await context.count(),1,'one exact native origin presentation');
 assert.equal(await context.getAttribute('data-reader-publication'),await point.getAttribute('data-reader-publication'),'same managed publication');
 return context;
}
module.exports.nativeEvidenceContext=nativeEvidenceContext;
async function embeddedReference(point) {
 const id=new URL(point.page().url()).hash.slice(1).split('!')[0];
 const native=point.locator(':scope > .source-origin-target[id="'+id+'"]');
 if(await native.count())return native.locator(':scope > .source-code-reference a');
 // While shared code is open its native origin is its own explicit return.
 const shared=point.page().locator('.shared-source-target[id="'+id+'"]');
 if(await shared.count()) {
  const back=await shared.locator('.shared-source-return').getAttribute('href');
  const origin=point.locator(':scope > .source-origin-target[id="'+back.slice(1)+'"]');
  if(await origin.count())return origin.locator(':scope > .source-code-reference a');
 }
 return point.locator(':scope > .source-code-reference a');
}
async function embeddedCode(point) {
 const inline=await inlineCodeDisclosure(point);
 if(inline)return inline.locator(':scope > pre.code-region code');
 const own=point.locator(':scope > pre.code-region code');
 if(await own.count())return own;
 const ref=await embeddedReference(point);
 if(!await ref.count())return own;
 assert.equal(await ref.count(),1,'one exact shared code reference');
 const href=await ref.getAttribute('href');assert(href?.startsWith('#'),'native shared payload');
 const target=point.page().locator('[id="'+href.slice(1)+'"]');
 assert.equal(await target.count(),1,'shared payload target must exist');
 assert.equal(await target.getAttribute('data-source-id'),await point.getAttribute('data-source-id'),'shared Source identity');
 assert.equal(await target.getAttribute('data-range-sha256'),await ref.getAttribute('data-range-sha256'),'shared range identity');
 const back=await target.locator('a.shared-source-return').getAttribute('href');
 assert.equal(await (await citationPoint(point.page(),back)).getAttribute('id'),await point.getAttribute('id'),'exact shared claim return');
 return target.locator('xpath=..').locator(':scope > pre.code-region code');
}
async function openEmbeddedCode(point) {
 const inline=await inlineCodeDisclosure(point);
 if(inline){
  const url=point.page().url(),pages=point.page().context().pages().length;
  if(!await inline.evaluate(n=>n.open)){const summary=inline.locator(':scope > summary');await summary.focus();await summary.press('Enter');}
  const code=inline.locator(':scope > pre.code-region code');await code.waitFor({state:'visible'});
  assert.equal(point.page().url(),url,'inline code preserves exact claim/range fragment');
  assert.equal(point.page().context().pages().length,pages,'inline code opens no new page');return code;
 }
 const code=await embeddedCode(point),ref=await embeddedReference(point);
 if(await ref.count() && await code.count()) {
  await ref.focus();await ref.press('Enter');await code.waitFor({state:'visible'});
 }
 return code;
}
async function returnFromEmbeddedCode(point) {
 const inline=await inlineCodeDisclosure(point);
 if(inline)return; // Inline code already shares the exact claim fragment and return.
 const ref=await embeddedReference(point);
 if(await ref.count()) {
  const href=await ref.getAttribute('href');
  const back=point.page().locator('[id="'+href.slice(1)+'"] a.shared-source-return');
  await back.focus();await back.press('Enter');
  await point.waitFor({state:'visible'});
 }
}
async function inlineCodeDisclosure(point){
 const id=await point.evaluate(n=>{
  const target=document.getElementById(decodeURIComponent(location.hash.slice(1).split('!')[0]));
  return (target?.closest('.source-point')===n&&target.dataset.citedCode)||n.dataset.citedCode||null;
 });
 if(!id)return null;
 const disclosure=point.page().locator('details.cited-code[id="'+id+'"]');if(!await disclosure.count())return null;assert.equal(await disclosure.count(),1,'one physical inline cited range');
 for(const key of ['data-source-id','data-range-sha256','data-reader-publication'])assert.equal(await disclosure.getAttribute(key),await point.getAttribute(key),'inline identity '+key);
 return disclosure;
}
module.exports.embeddedCode=embeddedCode;
module.exports.openEmbeddedCode=openEmbeddedCode;
module.exports.returnFromEmbeddedCode=returnFromEmbeddedCode;

// Resolve controls through the exact per-claim metadata binding; shared bytes
// live once at appendix level and are independently Source/range/publication bound.
async function citationInspection(point,open=false){
 const id=await point.getAttribute('data-source-metadata');assert(id,'bound observation metadata');
 const metadata=point.page().locator('[id="'+id+'"]');assert.equal(await metadata.count(),1);
 assert.equal(await metadata.getAttribute('data-source-context'),await point.getAttribute('id'));
 for(const key of ['data-source-id','data-reader-publication'])assert.equal(await metadata.getAttribute(key),await point.getAttribute(key),'same observation '+key);
 if(open&&!await metadata.evaluate(n=>n.open))await metadata.locator(':scope > summary').click();
 return metadata.locator('.citation-inspection');
}
async function citationReady(point){
 const inspection=await citationInspection(point);
 await point.page().waitForFunction(n=>n?.isConnected&&!n.disabled,await inspection.locator('.citation-read').elementHandle());
 const code=await embeddedCode(point);await code.waitFor({state:'visible'});return code;
}
module.exports.citationInspection=citationInspection;
module.exports.citationReady=citationReady;

async function criticalBytes(page,point,task,offline,pending) {
 const hash=bytes=>require('node:crypto').createHash('sha256').update(bytes).digest('hex');
 let bytes=0,pages=0;
 if(offline) {
  const code=await openEmbeddedCode(point);assert.equal(await code.count(),1,'offline critical window cannot be omitted');
  const text=await code.textContent();bytes=Buffer.byteLength(text);
  assert.equal(bytes,task.citation.end_byte-task.citation.start_byte,'offline complete critical window');
  assert.equal('sha256:'+hash(Buffer.from(text)),task.citation.range_sha256,'offline exact critical bytes');
  await returnFromEmbeddedCode(point);
 }else{
   const inspection=await citationInspection(point);
   assert.equal(await inspection.getAttribute('data-realization'),task.realization_fingerprint);
   const chunks=[];let offset=0;const target=await point.getAttribute('id');const stream=pending;
   while(true){
    const response=await pending;assert.equal(response.status(),200,'critical permitted read must succeed');
    const value=await response.json(),chunk=value.chunk;
    assert.deepEqual(chunk.citation,task.citation,'HTTP must return the frozen exact binding');
    assert.equal(chunk.displayed_start_byte,task.citation.start_byte+offset);
    assert.ok(Buffer.byteLength(chunk.text)>0&&Buffer.byteLength(chunk.text)<=4096);
    assert.equal(chunk.displayed_end_byte,chunk.displayed_start_byte+Buffer.byteLength(chunk.text));
    chunks.push(chunk.text);pages++;bytes+=Buffer.byteLength(chunk.text);
    await page.waitForFunction(({id,text})=>{const p=document.getElementById(id);return document.getElementById(p?.dataset.citedCode)?.querySelector('code')?.textContent.startsWith(text);},{id:target,text:chunks.join('')});
    if(chunk.next_offset===null)break;
    assert.equal(chunk.next_offset,offset+Buffer.byteLength(chunk.text));offset=chunk.next_offset;
    pending=stream.waitForOffset(offset);
   }
   stream.dispose?.();
   assert.equal(await (await embeddedCode(point)).textContent(),chunks.join(''),'complete visible original range');
   assert.equal(bytes,task.citation.end_byte-task.citation.start_byte,'complete critical cited range');
   assert.equal('sha256:'+hash(Buffer.from(chunks.join(''))),task.citation.range_sha256,'complete critical Source hash');

 }
 return {bytes,pages};
}
module.exports.citationResponse=citationResponse;
module.exports.criticalBytes=criticalBytes;

async function repositoryFacts(article,answers){
 for(const fact of answers.facts||[]){
  const field=article.locator(`[data-question="${fact.question}"]`);
  assert.equal(await field.count(),1,'repository fact must have one visible field');
  assert.equal(await field.textContent(),fact.text,'repository fact must match the selected fixed locale');
 }
}
module.exports.repositoryFacts=repositoryFacts;

// Native streaming keeps the hidden loading shell in the DOM after delivery.
function renderedProjectShell(page) {
 return page.locator('body > .project-shell, body > [data-initial-content] > .project-shell');
}
module.exports.renderedProjectShell=renderedProjectShell;
