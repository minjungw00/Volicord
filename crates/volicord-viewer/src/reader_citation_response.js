function scopedCitationUrl(href, project, offset) {
  const url = new URL(href, location.href);
  if (url.origin !== location.origin || url.pathname !== '/citation' || url.searchParams.get('project') !== project) throw Error('scope');
  url.searchParams.set('offset', String(offset));
  return url;
}

async function fetchCitationResponse(url, signal) {
  const response = await fetch(url, {credentials:'same-origin', cache:'no-store', redirect:'error', signal});
  const raw = await response.text();
  if (new TextEncoder().encode(raw).length > 32768) throw Error('bound');
  const result = JSON.parse(raw);
  if (!response.ok) {
    const error = Error('unavailable');
    error.reason = result.reason;
    error.publicationReadable = result.publication_readable === true;
    throw error;
  }
  return result;
}

function validateCitationResponse(result, url, binding, offset, startLine) {
  const chunk = result.chunk;
  // Identity at the publication/unit level cannot stand in for the exact
  // Source revision, snapshot, range, claim and use selected on this page.
  const boundCitation = chunk?.citation &&
    Object.keys(chunk.citation).length === Object.keys(binding.citation).length &&
    Object.entries(binding.citation).every(([key,value]) => chunk.citation[key] === value);
  const bytes = typeof chunk?.text === 'string' ? new TextEncoder().encode(chunk.text) : null;
  const textBytes = bytes?.length ?? 0;
  const subjectIdentity = Array.isArray(result.subject?.identity)
    ? result.subject.identity.map(b => Number.isInteger(b) && b >= 0 && b <= 255 ? b.toString(16).padStart(2,'0') : '?').join('')
    : result.subject?.identity;
  if (!boundCitation || result.project_id !== url.searchParams.get('project') || result.publication_id !== binding.publicationId ||
      result.realization_fingerprint !== binding.realization ||
      String(result.unit_index) !== binding.unit || String(result.citation_index) !== binding.index ||
      `${result.subject?.kind}:${subjectIdentity}` !== url.searchParams.get('subject') ||
      result.language !== url.searchParams.get('language') || chunk.citation?.source_id !== binding.sourceId ||
      result.claim !== binding.claim ||
      !textBytes || textBytes > 4096 || chunk.omitted_before_utf8_bytes !== offset ||
      chunk.displayed_start_byte !== chunk.citation.start_byte + offset ||
      chunk.displayed_end_byte !== chunk.displayed_start_byte + textBytes ||
      chunk.displayed_end_byte > chunk.citation.end_byte ||
      chunk.omitted_after_utf8_bytes !== chunk.citation.end_byte - chunk.displayed_end_byte ||
      chunk.next_offset !== (chunk.omitted_after_utf8_bytes === 0 ? null : offset + textBytes) ||
      chunk.displayed_start_line !== startLine) throw Error('binding');
  const breaks = chunk.text.split('\n').length - 1;
  const endLine = startLine + breaks - Number(chunk.text.endsWith('\n'));
  if (!Number.isSafeInteger(endLine) || chunk.displayed_end_line !== endLine ||
      endLine > binding.citation.end_line ||
      (chunk.next_offset === null && endLine !== binding.citation.end_line)) throw Error('line binding');
  return {chunk, bytes, nextLine: startLine + breaks};
}

// The page document binds each continuation before the response is requested.
async function verifyCitationPage(chunk, bytes, offset, control) {
  const expected = offset === 0 && chunk.next_offset === null
    ? chunk.citation.range_sha256
    : JSON.parse(control.dataset.citationPages).find(page => page.offset === offset && page.bytes === bytes.length)?.sha256;
  if (!expected || new TextDecoder('utf-8',{ignoreBOM:true}).decode(bytes) !== chunk.text) throw Error('citation page binding');
  const digest = new Uint8Array(await globalThis.crypto.subtle.digest('SHA-256',bytes));
  const actual = 'sha256:' + [...digest].map(byte=>byte.toString(16).padStart(2,'0')).join('');
  if (expected !== actual) throw Error('citation page integrity');
}
