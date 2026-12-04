// Real TTL transition on one normally admitted polyglot diagram publication.
// Focused local support; no provider, regeneration or semantic/design verdict.
const fs = require('node:fs'), path = require('node:path'), assert = require('node:assert/strict');
const {spawn, spawnSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const crypto = require('node:crypto');
const {createOutput,citationInspection,citationReady,embeddedCode} = require('../../viewer-design/product_review_controls.cjs');
const config = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
createOutput(config.output);
const write = (name, data) => fs.writeFileSync(path.join(config.output, name), data, {flag:'wx'});
const result = {outcome:'failed', commands:[], external_requests:[], scope:'technical retained-reading controls; human/R3 acceptance separate'};
const hash = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
const fileIdentity = name => {const bytes=fs.readFileSync(path.join(config.output,name));return {path:name,bytes:bytes.length,sha256:hash(bytes)};};
const meaning = answers => ({provenance:answers.provenance,prose:answers.prose,diagrams:answers.diagrams});
let listener, browser, sequence = 0;
function command(label, argv, env = {}) {
  const child = spawnSync(argv[0], argv.slice(1), {env:{...process.env, ...env}, maxBuffer:8*1024*1024, timeout:180000});
  const key = `${++sequence}-${label}`;
  write(key+'.stdout', child.stdout || ''); write(key+'.stderr', child.stderr || '');
  result.commands.push({label, argv, exit:child.status, signal:child.signal, error:child.error?.message});
  assert.equal(child.error, undefined, `${label}: process observation failed`);
  assert.equal(child.status, 0, `${label}: ${child.stderr}`);
  return child.stdout.toString();
}
function callMcp(label, runtime, requests) {
  const child = spawnSync(config.mcp, [], {
    input: requests.map(request => JSON.stringify(request)).join('\n') + '\n',
    env: {...process.env, VOLICORD_RUNTIME_DIR: runtime},
    maxBuffer: 8 * 1024 * 1024,
    timeout: 30000,
  });
  write(label + '.stdout', child.stdout || '');
  write(label + '.stderr', child.stderr || '');
  result.commands.push({label, exit:child.status, signal:child.signal});
  assert.equal(child.status, 0);
  const responses = child.stdout.toString().trim().split('\n').map(line => JSON.parse(line));
  return requests.map(request => {
    const matches = responses.filter(response => response.id === request.id);
    assert.equal(matches.length, 1, label);
    return matches[0];
  });
}
const mcpTool = (id, name, parameters) => ({
  jsonrpc:'2.0', id, method:'tools/call', params:{name, arguments:parameters},
});
function mcpValue(response) {
  assert.equal(response.error, undefined, JSON.stringify(response.error));
  assert.equal(response.result.isError, false);
  return response.result.structuredContent;
}
function verifyRepositoryMcp(fixture) {
  const subject = {
    project_id:fixture.project, subject_kind:'repository', subject_id:fixture.analysis, language:'en',
  };
  const requests = [
    {jsonrpc:'2.0', id:1, method:'initialize', params:{capabilities:{}}},
    mcpTool(2, 'repository_understanding', {
      project_id:fixture.project, requested_language:'en', reading_focus:'repository_explanation',
    }),
    mcpTool(3, 'explanation_read', {...subject, action:'page', offset:0}),
  ];
  const [, reply, independent] = callMcp('mcp', fixture.runtime, requests);
  const reading = mcpValue(reply);
  const firstPage = mcpValue(independent);
  assert.equal(firstPage.publication_id, fixture.publication);
  if (reading.read_status !== 'publication_page') {
    const answers = reading.repository_explanation;
    assert.deepEqual(answers.prose, fixture.answers.prose);
    assert.equal(answers.provenance.publication_id, fixture.publication);
    assert.ok(!answers.source_excerpts.some(entry => entry.text === fixture.originals[8]));
    assert.ok(answers.source_excerpts.some(entry => entry.text === fixture.originals[9]));
    return;
  }

  let page = reading.publication_read;
  const fingerprint = firstPage.fingerprint;
  const totalBytes = firstPage.total_utf8_bytes;
  assert.equal(page.chunk, firstPage.chunk);
  assert.equal(reading.handoff_readback.publication_id, fixture.publication);
  assert.deepEqual(reading.continuation, page.next_offset === null ? null : {
    tool:'explanation_read',
    arguments:{...subject, action:'page', offset:page.next_offset, expected_fingerprint:fingerprint},
  });
  const chunks = [];
  let offset = 0;
  while (true) {
    assert.equal(page.offset, offset);
    assert.equal(page.publication_id, fixture.publication);
    assert.equal(page.language, subject.language);
    assert.equal(page.fingerprint, fingerprint);
    assert.equal(page.total_utf8_bytes, totalBytes);
    const size = Buffer.byteLength(page.chunk);
    assert.ok(size > 0 && offset + size <= totalBytes);
    chunks.push(page.chunk);
    offset += size;
    if (page.state === 'complete') {
      assert.equal(page.next_offset, null);
      assert.equal(offset, totalBytes);
      break;
    }
    assert.equal(page.state, 'partial');
    assert.equal(page.next_offset, offset);
    const [continued] = callMcp('mcp-page-' + chunks.length, fixture.runtime, [
      mcpTool(1, 'explanation_read', {...subject, action:'page', offset, expected_fingerprint:fingerprint}),
    ]);
    page = mcpValue(continued);
  }
  const compact = chunks.join('');
  assert.equal('sha256:' + hash(compact), fingerprint);
  const publication = JSON.parse(compact);
  assert.equal(publication.publication_id, fixture.publication);
  const units = publication.units.map(unit => ({...unit, citations:unit.citations.map(({binding, ...claim}) => {
    assert.ok(publication.bindings[binding]);
    return {...publication.bindings[binding], ...claim};
  })}));
  const {citations, ...provenance} = fixture.answers.provenance;
  assert.deepEqual(publication.provenance, provenance);
  assert.deepEqual(publication.diagrams, fixture.answers.diagrams);
  assert.deepEqual(units.flatMap(unit => unit.citations), citations);
  const publicUnits = fixture.answers.prose.map(({role, question, ...unit}) => {
    assert.equal(role, 'generated_interpretation');
    return {...unit, question:question.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase()};
  });
  assert.deepEqual(units, publicUnits);
  assert.ok(!compact.includes(fixture.originals[8]), 'expired Source body must not ride in publication pages');

  const citation = {...subject, action:'citation', unit_index:1, offset:0, publication_id:fixture.publication,
    realization_fingerprint:page.realization_fingerprint};
  const [expired, available] = callMcp('mcp-citations', fixture.runtime, [
    mcpTool(1, 'explanation_read', {...citation, citation_index:0}),
    mcpTool(2, 'explanation_read', {...citation, citation_index:1}),
  ]);
  assert.equal(expired.error, undefined);
  assert.equal(expired.result.isError, true);
  assert.equal(expired.result.structuredContent.details.reason, 'expired');
  assert.equal(expired.result.structuredContent.details.publication_readable, true);
  const cited = mcpValue(available);
  assert.equal(cited.publication_id, fixture.publication);
  assert.equal(cited.chunk.text, fixture.originals[9]);
  assert.equal(cited.chunk.next_offset, null);
  result.mcp_publication_pages = chunks.length;
}
async function start(fixture) {
  let stderr = '', stdout = '';
  const process = spawn(config.viewer, ['--runtime',fixture.runtime,'--project',fixture.project,'--bind','127.0.0.1:0','--view','repository']);
  process.stdout.on('data', b => stdout += b); process.stderr.on('data', b => stderr += b);
  const exit = new Promise(resolve => process.on('close', (code, signal) => resolve({code, signal})));
  const base = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('listener timeout: '+stderr)), 10000);
    process.once('error', error => {clearTimeout(timer); reject(error);});
    process.stderr.on('data', () => {const match=stderr.match(/http:\/\/127\.0\.0\.1:\d+\//); if(match){clearTimeout(timer); resolve(match[0]);}});
  });
  return {base, async stop() {process.kill('SIGTERM'); const status=await exit;
    write(`listener-${++sequence}.stdout`,stdout); write(`listener-${sequence}.stderr`,stderr); result.commands.push({label:'listener',...status});}};
}
(async () => {
  try {
    const candidate=command('candidate-before',['git','rev-parse','HEAD']).trim();
    const diff=hash(command('diff-before',['git','diff','--binary','HEAD']));
    const sourceStatus=command('status-before',['git','status','--porcelain']).trim()?'dirty preview':'clean committed candidate';
    const executables=Object.fromEntries(['cli','viewer','mcp'].map(k=>[k,hash(fs.readFileSync(config[k]))]));
    const fixturePath = path.join(config.output,'fixture');
    command('seed', config.seed_command, {VOLICORD_RETAINED_REVIEW_ROOT:fixturePath});
    const f = JSON.parse(fs.readFileSync(path.join(fixturePath,'fixture.json'),'utf8'));
    const prefix=[config.cli,'--runtime',f.runtime,'--project',f.project];
    const before=JSON.parse(command('before-read',[...prefix,'--json','repository','explain','read','--language','en']));
    assert.equal(before.answers.provenance.publication_id,f.publication);
    assert.ok(before.answers.source_excerpts.some(e=>e.text===f.originals[8]),'genuine pre-expiry body');
    write('before-public.json',JSON.stringify(before));
    command('before-export',[...prefix,'--json','viewer','export','--output',path.join(config.output,'before-expiry.html'),'--language','en']);
    const baselineAt=Date.now();
    listener = await start(f);
    browser = await require(config.playwright).chromium.launch({executablePath:config.chromium,headless:true,args:['--no-sandbox'],
      env:{...process.env,...(config.fontconfig?{FONTCONFIG_FILE:config.fontconfig}:{})}});
    const context=await browser.newContext();
    await context.route('**/*', route => {
      if(new URL(route.request().url()).origin===new URL(listener.base).origin) return route.continue();
      result.external_requests.push(route.request().url()); return route.abort();
    });
    const page=await context.newPage(); await page.setViewportSize({width:1440,height:900});
    await page.goto(listener.base+'?view=repository');
    const point=(u,c)=>page.locator(`.source-point[data-unit-index="${u}"][data-citation-index="${c}"]`);
    const initial=point(1,0), id=await initial.getAttribute('id');
    await page.goto(listener.base+'?view=repository#'+id);
    await (await citationInspection(initial,true)).locator('.citation-status').filter({hasText:'Displayed'}).waitFor();
    assert.equal(await (await citationReady(initial)).textContent(),f.originals[8]);
    const expectedUnits=await page.locator('#repository-explanation .unit-text').allTextContents();
    const diagrams=await page.locator('#repository-explanation .admitted-diagram').count(); assert.ok(diagrams);
    await page.screenshot({path:path.join(config.output,'before-expiry.png')});
    const wait=Math.max(0,Math.ceil(f.expires_at/1000-Date.now())+100);
    assert.ok(wait<60000,'seed must have sufficient remaining real TTL');
    assert.ok(baselineAt*1000<f.expires_at,'baseline must precede the original Source deadline');
    await page.waitForTimeout(wait);
    // The typed original deadline clears every cached/hidden copy while idle;
    // this must precede a new request or a diagnostic flag.
    assert.equal(await (await embeddedCode(initial)).count(),0);
    assert.ok(!(await page.locator('code').allTextContents()).includes(f.originals[8]));
    write('idle-expiry-dom.html',await page.content());
    await (await citationInspection(initial,true)).locator('.citation-read').click();
    await (await citationInspection(initial,true)).locator('.citation-status').filter({hasText:'expired'}).waitFor();
    assert.equal(await (await embeddedCode(initial)).count(),0);
    assert.equal(await page.locator('#repository-explanation .admitted-diagram').count(),diagrams);
    assert.deepEqual(await page.locator('#repository-explanation .unit-text').allTextContents(),expectedUnits);
    assert.equal(await page.locator('.publication-unavailable').count(),0);
    await page.screenshot({path:path.join(config.output,'same-page-expired-range.png')});
    const validId=await point(1,1).getAttribute('id');
    await page.goto(listener.base+'?view=repository#'+validId);
    await (await citationInspection(point(1,1),true)).locator('.citation-status').filter({hasText:'Displayed'}).waitFor();
    assert.equal(await (await citationReady(point(1,1))).textContent(),f.originals[9]);
    assert.ok(await page.locator('[data-range-state="expired"]').count());
    fs.appendFileSync(path.join(f.repository,'inventory0.py'),'# changed uncited dependency\n');
    await (await citationInspection(point(1,1),true)).locator('.citation-read').click();
    // Applicability is intentionally folded metadata; assert its updated binding.
    await page.locator('.applicability[data-comparison-state="changed"]').waitFor({state:'attached'});
    assert.equal(await (await citationReady(point(1,1))).textContent(),f.originals[9]);
    await page.screenshot({path:path.join(config.output,'same-page-repository-changed.png')});
    fs.renameSync(f.repository,f.repository+'.unavailable');
    try {
      await (await citationInspection(point(1,1),true)).locator('.citation-read').click();
      await page.locator('.applicability[data-comparison-state="unavailable"]').waitFor({state:'attached'});
      assert.equal(await (await citationReady(point(1,1))).textContent(),f.originals[9]);
      assert.equal(await page.locator('#repository-explanation .admitted-diagram').count(),diagrams);
      await page.screenshot({path:path.join(config.output,'same-page-comparison-unavailable.png')});
    } finally {fs.renameSync(f.repository+'.unavailable',f.repository);}
    command('actual-expiry-cleanup',config.seed_command,{VOLICORD_RETAINED_CLEANUP_FIXTURE:fixturePath});
    const cli=JSON.parse(command('cli-read',[...prefix,'--json','repository','explain','read','--language','en']));
    assert.deepEqual(meaning(cli.answers),meaning(before.answers),'same exact publication, authored meaning and admission basis');
    write('after-public.json',JSON.stringify(cli));
    assert.equal(cli.answers.provenance.publication_id,f.publication);
    assert.deepEqual(cli.answers.prose,f.answers.prose);
    assert.ok(cli.answers.applicability.source_ranges.some(r=>r.limitation==='expired'));
    assert.ok(!cli.answers.source_excerpts.some(e=>e.text===f.originals[8]));
    assert.ok(cli.answers.source_excerpts.some(e=>e.text===f.originals[9]));
    const human=command('cli-human',[...prefix,'repository','explain','read','--language','en']);
    assert.ok(human.includes('expired')&&!human.includes('return verify(value)'));
    verifyRepositoryMcp(f);
    const offline=path.join(config.output,'after-expiry.html');
    command('export',[...prefix,'--json','viewer','export','--output',offline,'--language','en']);
    await context.close(); await listener.stop(); listener=null;
    // A new listener process opens the same publication and permission state.
    listener=await start(f);
    const restarted=await browser.newPage();await restarted.goto(listener.base+'?view=repository');
    assert.equal(await restarted.locator('#repository-explanation .admitted-diagram').count(),diagrams);
    assert.ok(await restarted.locator('[data-range-state="expired"]').count());await restarted.close();
    const nojs=await browser.newContext({javaScriptEnabled:false});const native=await nojs.newPage();
    for(const width of [1440,390]) {
      await native.setViewportSize({width,height:900});await native.goto(pathToFileURL(offline).href+'#repository-explanation');
      assert.equal(await native.locator('script').count(),0);assert.ok(await native.locator('.admitted-diagram').count());
      const code=await native.locator('code').allTextContents();assert.ok(!code.includes(f.originals[8]));assert.ok(code.includes(f.originals[9]));
      assert.ok(await native.locator('[data-range-state="expired"]').count());
      await native.screenshot({path:path.join(config.output,`offline-${width}.png`)});
    }
    await nojs.close();
    assert.equal(command('candidate-after',['git','rev-parse','HEAD']).trim(),candidate,'candidate continuity');
    assert.equal(hash(command('diff-after',['git','diff','--binary','HEAD'])),diff,'tracked source continuity');
    assert.deepEqual(Object.fromEntries(['cli','viewer','mcp'].map(k=>[k,hash(fs.readFileSync(config[k]))])),executables,'executable continuity');
    const renderers=[...new Set([...fs.readFileSync(offline,'utf8').matchAll(/data-renderer="([^"]+)"/g)].map(m=>m[1]))];
    assert.equal(renderers.length,1,'actual exported renderer identity');
    write('lifecycle.json',JSON.stringify({
      classification:'new synthetic polyglot lifecycle; separate from current implementation and genuine Work corpus',
      candidate,diff_sha256:diff,source_status:sourceStatus,executables,renderers,
      format_version:f.format_version,document_metadata_version:f.document_metadata_version,
      project:f.project,subject:before.answers.provenance.subject,publication:f.publication,
      realization_fingerprint:before.answers.provenance.realization_fingerprint,
      semantic_sha256:hash(JSON.stringify(meaning(before.answers))),
      after_semantic_sha256:hash(JSON.stringify(meaning(cli.answers))),
      baseline_at_unix_micros:baselineAt*1000,after_at_unix_micros:Date.now()*1000,
      source_ranges:before.answers.applicability.source_ranges.map(r=>({...r,
        source_id:before.answers.prose[r.unit_index].citations[r.citation_index].source_id,
        range_sha256:before.answers.prose[r.unit_index].citations[r.citation_index].range_sha256})),
      cleanup:JSON.parse(fs.readFileSync(path.join(fixturePath,'cleanup.json'))),restart:true,
      before:fileIdentity('before-expiry.html'),after:fileIdentity('after-expiry.html'),
      before_public:fileIdentity('before-public.json'),after_public:fileIdentity('after-public.json'),
      expected_changes:'expired range payload removed; availability/comparison/check times and HTML hashes may change; permitted prose, diagrams, publication and realization stay identical'
    },null,2));
    // Actual supported deletion, after testing independent lifetime/readability.
    // Revalidate an already open body so stale DOM/buffers cannot survive denial.
    const deniedContext=await browser.newContext();
    await deniedContext.route('**/*',route=>{
      if(new URL(route.request().url()).origin===new URL(listener.base).origin)return route.continue();
      result.external_requests.push(route.request().url());return route.abort();
    });
    const denied=await deniedContext.newPage();
    await denied.goto(listener.base+'?view=repository#'+validId);
    const permitted=denied.locator(`[id="${validId}"]`);
    await (await citationInspection(permitted,true)).locator('.citation-status').filter({hasText:'Displayed'}).waitFor();
    assert.equal(await (await citationReady(permitted)).textContent(),f.originals[9]);
    command('delete-source',[...prefix,'--json','repository','source','delete','--analysis',f.analysis,'--source',f.answers.prose[1].citations[1].source_id]);
    await (await citationInspection(permitted,true)).locator('.citation-read').click();
    await denied.locator('.publication-unavailable:visible').first().waitFor();
    assert.equal(await denied.locator('.admitted-diagram svg').count(),0);
    write('actual-deletion-dom.html',await denied.content());
    assert.equal(await denied.locator(`[data-reader-publication="${f.publication}"] code`).count(),0,'all dependent visible/hidden/shared code is removed');
    const remaining=await denied.locator('code').allTextContents();
    assert.ok(f.originals.every(original=>!remaining.includes(original)),'no original Source body remains anywhere, including hidden/shared payloads');
    assert.equal(await denied.locator('#repository-explanation .unit-text').count(),0);
    await denied.screenshot({path:path.join(config.output,'actual-deletion.png')});
    await deniedContext.close();result.actual_deletion_invalidated_open_publication=true;
    assert.deepEqual(result.external_requests,[]);
    result.outcome='passed';result.publication=f.publication;result.real_ttl_expiry=true;result.same_page_meaning_preserved=true;result.restart=true;
  } catch(error) {result.error=error.stack;process.exitCode=1;}
  finally {if(browser)await browser.close();if(listener)await listener.stop();write('result.json',JSON.stringify(result,null,2));console.log(JSON.stringify(result));}
})();
