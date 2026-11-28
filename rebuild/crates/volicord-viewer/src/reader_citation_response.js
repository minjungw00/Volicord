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

function validateCitationResponse(result, url, binding, offset) {
  const chunk = result.chunk;
  // Identity at the publication/unit level cannot stand in for the exact
  // Source revision, snapshot, range, claim and use selected on this page.
  const boundCitation = chunk?.citation &&
    Object.keys(chunk.citation).length === Object.keys(binding.citation).length &&
    Object.entries(binding.citation).every(([key,value]) => chunk.citation[key] === value);
  const textBytes = typeof chunk?.text === 'string' ? new TextEncoder().encode(chunk.text).length : 0;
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
      !Number.isSafeInteger(chunk.displayed_start_line) || chunk.displayed_start_line < 1 ||
      chunk.displayed_end_line - chunk.displayed_start_line + 1 !== chunk.text.split('\n').length - Number(chunk.text.endsWith('\n'))) throw Error('binding');
  return {chunk, textBytes};
}
