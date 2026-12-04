// The Source reader admits bytes before handing them to this code window.
function createCitationCodeDisplay(ko) {
  const codeBuffers = new WeakMap();
  const syntaxNames = {javascript:'JavaScript', typescript:'TypeScript', rust:'Rust', python:'Python', shell:'Shell', json:'JSON'};
  const tokenKinds = new Set(['keyword','comment','string','type','function','number','variable']);
  function codeWindow(point,create=false) {
    const id=point.dataset.citedCode;if(!id)return null;
    let code=document.getElementById(id);
    if(code && (code.closest('.appendix')!==point.closest('.appendix')||code.dataset.sourceId!==point.dataset.sourceId||code.dataset.rangeSha256!==point.dataset.rangeSha256||code.dataset.readerPublication!==point.dataset.readerPublication))return null;
    if(code?.matches('span[data-code-placeholder]')&&create){code.remove();code=null;}
    if(code&&!code.matches('.cited-code'))return null;
    if(!code&&create){
      code=document.createElement('details');code.id=id;code.className='cited-code evidence-disclosure';code.open=true;
      code.dataset.sourceId=point.dataset.sourceId;code.dataset.rangeSha256=point.dataset.rangeSha256;code.dataset.readerPublication=point.dataset.readerPublication;code.dataset.defaultPoint=point.id;
      code.dataset.codeKey=point.dataset.codeKey;
      const summary=document.createElement('summary');summary.textContent=ko?'인용된 전체 코드':'Complete cited code';code.append(summary);
      const appendix=point.closest('.appendix');appendix.insertBefore(code,appendix.querySelector(':scope > .source-metadata'));
    }
    return code;
  }
  function validatedHighlight(source, highlight) {
    const tokens = highlight?.tokens, language = highlight?.language;
    if (!Object.hasOwn(syntaxNames, language) || !Array.isArray(tokens) || tokens.length > 1024) return null;
    const boundary = i => i === 0 || i === source.length ||
      !(source[i-1]==='\r'&&source[i]==='\n')&&!(source.charCodeAt(i) >= 0xdc00 && source.charCodeAt(i) <= 0xdfff && source.charCodeAt(i-1) >= 0xd800 && source.charCodeAt(i-1) <= 0xdbff);
    let end = 0;
    const valid = tokens.every(run => {
      if (!Array.isArray(run) || run.length !== 3) return false;
      const [start, stop, kind] = run;
      if (!Number.isInteger(start) || !Number.isInteger(stop) || start < end || stop <= start || stop > source.length ||
          !tokenKinds.has(kind) || !boundary(start) || !boundary(stop)) return false;
      end = stop; return true;
    });
    return valid ? {language,tokens} : null;
  }
  function paintCode(code, source, highlight) {
    // Check again after joining chunks so tokens also respect the final text's
    // CRLF and Unicode boundaries. Decoration never owns access to Source text.
    const decoration = validatedHighlight(source, highlight);
    const language = decoration?.language ?? 'plain';
    const fragment = document.createDocumentFragment();
    let end = 0;
    for (const [start, stop, kind] of decoration?.tokens ?? []) {
      if (start > end) fragment.append(document.createTextNode(source.slice(end,start)));
      const span = document.createElement('span'); span.className = 'syn-' + kind;
      span.textContent = source.slice(start,stop); fragment.append(span); end = stop;
    }
    fragment.append(document.createTextNode(source.slice(end)));
    code.replaceChildren(fragment); code.dataset.syntax = language;
    return syntaxNames[language] || (ko ? '일반 텍스트' : 'Plain text');
  }
  function render(point, codePane, chunk, textBytes, offset, highlight) {
    let region = codePane.querySelector('pre.code-region');
    if (!region) {
      region = document.createElement('pre'); region.className = 'code-region'; region.dataset.fetchedCode='true';
      region.tabIndex = 0; region.setAttribute('role','region');
      const numbers = document.createElement('span'); numbers.className = 'source-line-numbers'; numbers.setAttribute('aria-hidden','true');
      const code = document.createElement('code'); code.lang = '';
      region.append(numbers, code);
      codePane.append(region);
    }
    let caption=codePane.querySelector('.code-caption');
    if(!caption){caption=document.createElement('p');caption.className='code-caption';caption.dataset.fetchedCode='true';region.before(caption);}
    region.hidden = false;
    let buffer=codeBuffers.get(point);
    const decoration = validatedHighlight(chunk.text, highlight);
    if(offset===0)buffer={text:'',tokens:[],startLine:chunk.displayed_start_line,language:decoration?.language ?? 'plain'};
    if(!buffer || new TextEncoder().encode(buffer.text).length!==offset || offset+textBytes>16384)throw Error('contiguous range');
    const previousLength=buffer.text.length;
    buffer.text+=chunk.text;
    if (buffer.language !== 'plain' && highlight != null) {
      if (decoration?.language === buffer.language) {
        for (const [start, stop, kind] of decoration.tokens) buffer.tokens.push([start+previousLength,stop+previousLength,kind]);
      } else {
        buffer.language = 'plain';
        buffer.tokens = [];
      }
    }
    codeBuffers.set(point,buffer);
    const syntaxName = paintCode(region.querySelector('code'), buffer.text, {language:buffer.language,tokens:buffer.tokens});
    caption.textContent = `${syntaxName} · ${ko ? '관측된 인용 범위 · 구문 색상은 읽기 보조 표시' : 'Observed cited range · syntax colors are a reading aid'}`;
    caption.hidden = false;
    let originNote=codePane.querySelector('.code-origin');
    if(chunk.code_origin){
      if(!originNote){originNote=document.createElement('p');originNote.className='source-note code-origin';originNote.dataset.fetchedCode='true';caption.before(originNote);}
      const o=chunk.code_origin;
      originNote.textContent=`${ko?'검증된 코드 원본':'Verified code origin'}: ${o.path}:${o.start_line}–${o.end_line} · ${ko?'리비전':'revision'} ${o.revision} · ${ko?'원본 파일 바이트':'Original file bytes'} ${o.start_byte}–${o.end_byte} · ${ko?'바이트 일치만 확인했습니다. 명령 출력 좌표와 관측 시각은 별개이며, 현재 코드 대응이나 실험 재실행을 뜻하지 않습니다.':'Byte equality only; command coordinates and observation time remain separate. No current-code correspondence or experiment rerun is established.'}`;
      originNote.hidden=false;
    }else originNote?.remove();
    codePane.querySelectorAll('.initial-range-omission').forEach(n=>n.hidden=true);
    const numbers = region.querySelector('.source-line-numbers'); numbers.replaceChildren();
    for (let line = buffer.startLine; line <= chunk.displayed_end_line; line++) {
      const marker = document.createElement('span'); marker.dataset.line = line; numbers.append(marker);
    }
    region.setAttribute('aria-label', `${chunk.citation.locator}:${buffer.startLine}–${chunk.displayed_end_line}`);
    return buffer.startLine;
  }

  return {codeWindow,render,forget:point=>codeBuffers.delete(point)};
}
