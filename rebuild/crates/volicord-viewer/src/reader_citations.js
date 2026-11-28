// Coordinates admitted requests, Source availability and cancellation.
function createCitationReader({lifetime, isSelected, selectedSource, withholdPublication, updateComparison}) {
  let pendingRead = null;
  const reads = new WeakMap();
  // Weak keys preserve native visibility without retaining detached denied code.
  const nativeVisibility = new WeakMap([...document.querySelectorAll('pre.code-region,.code-caption,.code-origin,.initial-range-omission,.source-code-reference')].map(node=>[node,node.hidden]));
  const ko = document.documentElement.lang === 'ko';
  const codeDisplay=createCitationCodeDisplay(ko);
  function inspection(point) {
    const metadata=document.getElementById(point.dataset.sourceMetadata);
    if(metadata?.closest('.appendix')!==point.closest('.appendix')||metadata?.dataset.sourceContext!==point.id||metadata.dataset.readerPublication!==point.dataset.readerPublication||metadata.dataset.sourceId!==point.dataset.sourceId)return null;
    const control=metadata.querySelector('.citation-inspection');
    return control?.dataset.publicationId===point.dataset.readerPublication&&control.dataset.unit===point.dataset.unitIndex&&control.dataset.citation===point.dataset.citationIndex?control:null;
  }
  function purgeBody(source,reason='expired') {
    if(selectedSource()===source)pendingRead?.abort();
    for(const point of document.querySelectorAll('.source-point')){
      if(point.dataset.sourceId!==source)continue;
      codeDisplay.forget(point);
      point.querySelectorAll('pre.code-region,.code-caption,.code-origin,.initial-range-omission,.source-code-reference').forEach(n=>n.remove());
      point.dataset.rangeState=reason;
      let notice=point.querySelector('.range-unavailable');
      if(!notice){notice=document.createElement('p');notice.className='source-note range-unavailable';point.querySelector('.source-path')?.after(notice);}
      notice.dataset.rangeState=reason;
      notice.textContent=reason==='expired'?(ko?'보존 기간이 만료되었습니다. 원래 코드를 제공할 수 없습니다.':'Retained evidence expired. The original code is unavailable.'):(ko?'이 원래 근거 범위를 이용할 수 없습니다.':'This original evidence range is unavailable.');
      const control=inspection(point);
      if(reason==='expired')control?.removeAttribute('data-citation-pages');
      const status=control?.querySelector('.citation-status');if(status)status.textContent=notice.textContent;
    }
    for(const code of document.querySelectorAll('.cited-code'))if(code.dataset.sourceId===source){
      const position=document.createElement('span');position.id=code.id;position.dataset.codePlaceholder='true';
      for(const key of ['sourceId','rangeSha256','readerPublication','codeKey'])position.dataset[key]=code.dataset[key];code.replaceWith(position);
    }
  }
  let expiryTimer;
  function expireBodies(){
    clearTimeout(expiryTimer);let earliest=Infinity;
    for(const marker of document.querySelectorAll('.source-deadline[data-expires-at]')){
      const deadline=Number(marker.dataset.expiresAt)/1000;
      if(!Number.isFinite(deadline))continue;
      if(deadline<=Date.now()){purgeBody(marker.closest('.source-point').dataset.sourceId);marker.remove();}
      else earliest=Math.min(earliest,deadline);
    }
    if(Number.isFinite(earliest))expiryTimer=setTimeout(expireBodies,Math.min(2147483647,Math.max(1,earliest-Date.now()+1)));
  }
  function updateAvailability(publication,basis){
    const points = new Map();
    for (const point of document.querySelectorAll('.source-point')) {
      if (point.dataset.readerPublication !== publication) continue;
      const control = inspection(point);
      if (control) {
        const key = `${control.dataset.unit}:${control.dataset.citation}`;
        if (!points.has(key)) points.set(key, point);
      }
    }
    for(const availability of basis?.source_ranges||[]){
      const point = points.get(`${availability.unit_index}:${availability.citation_index}`);
      if(!point)continue;
      if(!availability.available){purgeBody(point.dataset.sourceId,availability.limitation||'unavailable');continue;}
      if(point.dataset.rangeState!=='expired'){delete point.dataset.rangeState;point.querySelector('.range-unavailable')?.remove();}
      if(Number.isSafeInteger(availability.expires_at_unix_micros)){
        const marker=point.querySelector('.source-deadline');if(marker)marker.dataset.expiresAt=String(availability.expires_at_unix_micros);
      }
    }
    expireBodies();
  }
  async function readCitation(point) {
    if (lifetime.disposed || !point || !isSelected(point) || point.dataset.unavailable === 'true') return;
    const control = inspection(point);
    if (!control) {purgeBody(point.dataset.sourceId,'unavailable');return;}
    pendingRead?.abort();
    codeDisplay.forget(point);
    const controller = new AbortController();
    pendingRead = controller;
    reads.set(control, controller);
    const isCurrent = () => !controller.signal.aborted && reads.get(control) === controller && isSelected(point) && point.isConnected;
    const status = control.querySelector('.citation-status');
    const button = control.querySelector('button');
    button.disabled = true;
    point.querySelectorAll('.source-code-reference').forEach(n => n.hidden = true);
    point.querySelectorAll('pre.code-region,.code-caption').forEach(n => n.hidden = true);
    status.textContent = ko ? '현재 허용된 인용 바이트 확인 중…' : 'Checking current permitted cited bytes…';
    try {
      const codePane=codeDisplay.codeWindow(point,true);if(!codePane)throw Error('code window scope');
      codePane.dataset.open='true';
      codePane.querySelectorAll('pre.code-region,.code-caption').forEach(n=>n.hidden=true);
      const binding = {
        citation: JSON.parse(point.dataset.citationBinding),
        publicationId: control.dataset.publicationId,
        realization: control.dataset.realization,
        unit: control.dataset.unit,
        index: control.dataset.citation,
        sourceId: point.dataset.sourceId,
        claim: point.querySelector('.claim-quote').textContent,
      };
      let offset=0,startLine=binding.citation.start_line;
      while(offset!==null){
        const url = scopedCitationUrl(control.dataset.citationUrl, document.body.dataset.projectId, offset);
        const result = await fetchCitationResponse(url, controller.signal);
        const {chunk, bytes, nextLine} = validateCitationResponse(result,url,binding,offset,startLine);
        if (!isCurrent()) return;
        await verifyCitationPage(chunk,bytes,offset,control);
        if (!isCurrent()) return;
        if(!codePane.isConnected||codeDisplay.codeWindow(point)!==codePane)throw Error('code window changed');
        updateComparison(control.dataset.publicationId,result.applicability);
        updateAvailability(control.dataset.publicationId,result.applicability);
        if(!codePane.isConnected||codeDisplay.codeWindow(point)!==codePane)throw Error('availability removed code window');
        const originalDeadline=point.querySelector('.source-deadline');
        if(point.dataset.rangeState==='expired'||(originalDeadline&&Number(originalDeadline.dataset.expiresAt)/1000<=Date.now())){
          const error=Error('body expired during read');error.reason='expired';error.publicationReadable=true;throw error;
        }
        point.querySelectorAll('pre.code-region,.code-caption,.initial-range-omission').forEach(n => n.hidden = true);
        const firstLine=codeDisplay.render(point,codePane,chunk,bytes.length,offset,result.highlight);
        status.textContent = `${ko ? '표시 범위' : 'Displayed'}: ${firstLine}–${chunk.displayed_end_line} · bytes ${chunk.citation.start_byte}–${chunk.displayed_end_byte} · ${ko ? '생략된 UTF-8 바이트 (앞/뒤)' : 'omitted UTF-8 bytes (before/after)'}: 0/${chunk.omitted_after_utf8_bytes}`;
        offset=chunk.next_offset;
        startLine=nextLine;
        button.textContent = offset === null
          ? (ko ? '인용 범위 처음부터 다시 읽기' : 'Read cited range again from start')
          : (ko ? '전체 인용 범위 읽는 중…' : 'Reading the complete cited range…');
      }
    } catch (error) {
      if (!isCurrent()) return;
      // Remove previously displayed bytes from this failed reading point.
      // A deleted shared Source must not leave an earlier claim's cached code.
      purgeBody(point.dataset.sourceId,error.reason||'unavailable');
      point.querySelectorAll('.initial-range-omission').forEach(n => n.hidden = true);
      const reasons = {
        expired: ko ? '보존 기간이 만료되었습니다.' : 'Retained evidence expired.',
        deleted: ko ? '설명 또는 필수 Source가 삭제되었습니다.' : 'The publication or a required Source was deleted.',
        changed: ko ? '설명 또는 근거가 변경되었습니다.' : 'The publication or its evidence changed.',
        withheld: ko ? '기록 삭제의 읽기 차단으로 보류되었습니다.' : 'Content is withheld by the forgetting barrier.',
        comparison_unavailable: ko ? '현재 저장소와 비교할 수 없습니다.' : 'A current repository comparison is unavailable.',
        unavailable: ko ? '설명 또는 필수 근거를 이용할 수 없습니다.' : 'The publication or required evidence is unavailable.',
        missing: ko ? '설명 또는 필수 근거가 없습니다.' : 'The publication or required evidence is missing.',
        corrupt: ko ? '설명 또는 근거의 무결성을 확인할 수 없습니다.' : 'The publication or evidence failed its integrity check.',
        unsupported: ko ? '설명 또는 근거의 형식이 지원되지 않습니다.' : 'The publication or evidence format is unsupported.'
      };
      if (!error.publicationReadable && Object.hasOwn(reasons,error.reason)) withholdPublication(control.dataset.publicationId,reasons[error.reason]);
      status.textContent = reasons[error.reason] || (ko ? '이 정확한 인용은 이용할 수 없거나 변경되었습니다. 설명으로 돌아가 현재 버전을 다시 여세요.'
        : 'This exact citation is unavailable or changed. Return to the explanation and reopen its current version.');
      button.textContent = ko ? '허용된 인용 다시 확인' : 'Check permitted citation again';
    } finally {
      if (reads.get(control) === controller) button.disabled = false;
    }
  }

  function forgetPublication(publication) {
    pendingRead?.abort();
    for (const point of document.querySelectorAll('.source-point')) {
      if (point.dataset.readerPublication === publication) codeDisplay.forget(point);
    }
  }
  const cancel = () => { pendingRead?.abort(); pendingRead=null; };
  lifetime.cleanup(() => {
    cancel(); clearTimeout(expiryTimer);
    document.querySelectorAll('.source-point').forEach(point=>codeDisplay.forget(point));
    document.querySelectorAll('[data-fetched-code]').forEach(node=>node.remove());
    for(const node of document.querySelectorAll('pre.code-region,.code-caption,.code-origin,.initial-range-omission,.source-code-reference')){
      if(nativeVisibility.has(node))node.hidden=nativeVisibility.get(node);
    }
  });
  lifetime.on(document,'visibilitychange',()=>{if(!document.hidden)expireBodies();});
  expireBodies();
  return {read:readCitation, cancel, forgetPublication, expire:expireBodies,pointFor(node){
    const metadata=node.closest('.source-metadata'),point=document.getElementById(metadata?.dataset.sourceContext);
    return point&&inspection(point)===node.closest('.citation-inspection')?point:null;
  }};
}
