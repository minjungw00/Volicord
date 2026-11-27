// Reflect retained publication authority in every surface that uses that edition.
function createReaderPublicationState({ko,returnMemories,forgetCitations,forgetFigures,updateOutline}) {
  const template = document.querySelector('template[data-live-comparison-copy]');
  const comparisonCopy = new Map(Array.from(template?.content.children ?? [], node => [
    node.dataset.comparisonState, {status:node.dataset.status, detail:node.dataset.detail}
  ]));
  const belongsTo = (node, publication) => node?.dataset.readerPublication === publication;

  function withholdPublication(publication, reason) {
    // Return memories can retain detached prose, code and figure nodes.
    forgetCitations(publication);
    for (const memory of returnMemories) {
      for (const [token, prior] of memory) {
        const linked = [prior.trigger, prior.figure, prior.viewport].some(node =>
          belongsTo(node?.closest?.('[data-reader-publication]'), publication)
        );
        if (prior.camera?.publication === publication || linked) memory.delete(token);
      }
    }
    forgetFigures(publication);
    for (const pane of document.querySelectorAll('.appendix')) {
      const regions = pane.querySelectorAll(':scope > [data-reader-publication]');
      if ([...regions].some(region => belongsTo(region, publication))) {
        pane.setAttribute('aria-label', ko ? '근거를 사용할 수 없습니다' : 'Evidence unavailable');
      }
    }
    for (const region of document.querySelectorAll('[data-reader-publication]')) {
      if (!belongsTo(region, publication) || !region.isConnected) continue;
      region.classList.remove('diagram-expanded');
      region.removeAttribute('data-citation-binding');
      const sourcePoint = region.matches('.source-point');
      const back = sourcePoint ? region.querySelector('a.return')?.cloneNode(true) : null;
      const notice = document.createElement('p');
      notice.setAttribute('role', 'status');
      notice.className = 'publication-unavailable';
      notice.textContent = reason + ' ' + (ko ? '현재 문서를 다시 여세요.' : 'Reopen the current document.');
      const placeholders = [...region.querySelectorAll('[id]')].map(node => {
        const placeholder = document.createElement('span');
        placeholder.id = node.id;
        placeholder.tabIndex = -1;
        return placeholder;
      });
      region.replaceChildren(...(back ? [back] : []), notice, ...placeholders);
      for (const attribute of ['aria-label', 'aria-labelledby', 'title']) region.removeAttribute(attribute);
      if (sourcePoint) region.setAttribute('aria-label', ko ? '출판물을 이용할 수 없습니다' : 'Publication unavailable');
      region.dataset.unavailable = 'true';
    }
    for (const preview of document.querySelectorAll('[data-metadata-preview-publication]')) {
      if (preview.dataset.metadataPreviewPublication !== publication) continue;
      preview.replaceChildren();
      preview.hidden = true;
    }
    updateOutline();
  }

  function updateComparisonTime(time, micros) {
    const date = Number.isSafeInteger(micros) ? new Date(Math.floor(micros / 1000)) : null;
    const year = date?.getUTCFullYear();
    if (!(year >= 1 && year <= 9999)) {
      time.textContent = ko ? '날짜 확인 불가' : 'Date unavailable';
      return;
    }
    const iso = date.toISOString();
    const value = document.createElement('time');
    value.dateTime = iso.slice(0, 19) + 'Z';
    value.dataset.recordedAt = String(micros);
    value.textContent = iso.slice(0, 16).replaceAll('-', '.').replace('T', ' ') + ' UTC';
    time.replaceChildren(value);
  }

  function updateComparison(publication, basis) {
    const state = basis?.repository_comparison;
    const copy = comparisonCopy.get(state);
    if (!copy) return;
    for (const point of document.querySelectorAll('.source-point')) {
      if (!belongsTo(point, publication)) continue;
      const note = point.querySelector('[data-evidence-comparison]');
      if (note) note.textContent = copy.detail;
    }
    for (const region of document.querySelectorAll('.applicability')) {
      if (!belongsTo(region, publication)) continue;
      region.dataset.comparisonState = state;
      region.querySelector('[data-comparison-label]').textContent = copy.status;
      const preview = region.closest('.publication-metadata')?.querySelector('[data-preview-comparison]');
      if (preview) preview.textContent = copy.status;
      const metadata = region.closest('.reading-metadata');
      metadata.querySelector('.comparison-detail').textContent = copy.detail;
      const time = metadata.querySelector('[data-comparison-time]');
      if (time) updateComparisonTime(time, basis.checked_at_unix_micros);
    }
  }

  return {withholdPublication,updateComparison};
}
