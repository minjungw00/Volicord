// Work catalogue routes carry the submitted selection separately from any editor draft.
const catalogueQueryFields = ['q', 'page', 'sort', 'state', 'basis'];

function readCatalogueQuery(params) {
  return {
    q: params.get('q') ?? '',
    page: Number(params.get('page') ?? 0),
    sort: params.get('sort') ?? 'recent',
    state: params.get('state'),
    basis: params.get('basis')
  };
}

function writeCatalogueQuery(params, query) {
  for (const name of catalogueQueryFields) {
    const value = query[name];
    if (value === null) params.delete(name);
    else params.set(name, value);
  }
}

function readerDestination(url, defaults) {
  const param = name => url.searchParams.get(name) ?? defaults?.[name];
  const view = param('view');
  return {
    project: param('project')?.toLowerCase(),
    locale: param('locale'),
    language: param('language'),
    view,
    work: url.searchParams.get('work')?.toLowerCase(),
    from: url.searchParams.get('from'),
    query: view === 'work' ? readCatalogueQuery(url.searchParams) : null
  };
}

function readMatchingScope(href, requested) {
  if (!href) return null;
  const url = new URL(href, location.href);
  if (url.origin !== location.origin || url.pathname !== '/') return null;
  const page = url.searchParams.get('page');
  if (page !== null && parseCatalogueCount(page) === null) return null;
  const delivered = readerDestination(url);
  const scope = ['project', 'locale', 'language', 'view', 'work', 'from'];
  return scope.every(name => delivered[name] === requested[name]) ? delivered : null;
}

function matchesReaderDestination(href, requested) {
  const delivered = readMatchingScope(href, requested);
  return !!delivered && (!requested.query || catalogueQueryFields.every(name => delivered.query[name] === requested.query[name]));
}

// Catalogue controls are independent destinations carried by the accepted page.
function matchesCatalogueControlDestination(href, expected) {
  const url = new URL(href, location.href);
  const keys = [...url.searchParams.keys()];
  const allowed = ['project', 'view', 'locale', 'language', ...(expected.query ? catalogueQueryFields : [])];
  const page = url.searchParams.get('page');
  return !url.hash && !url.username && !url.password && new Set(keys).size === keys.length &&
    keys.every(key => allowed.includes(key)) && (page === null || /^[0-9]+$/.test(page)) &&
    matchesReaderDestination(url.href, expected);
}

function parseCatalogueCount(value) {
  if (typeof value !== 'string' || !/^[0-9]+$/.test(value)) return null;
  const number = Number(value);
  return Number.isSafeInteger(number) ? number : null;
}

function matchesAppliedCatalogue(catalogue, requested) {
  const applied = readMatchingScope(catalogue?.list.dataset.catalogueRoute, requested)?.query;
  if (!applied || !['q','sort','state'].every(name => applied[name] === requested.query[name])) return false;
  const {results, list} = catalogue;
  if (!/^sha256:[0-9a-f]{64}$/.test(applied.basis ?? '') || applied.basis !== list.dataset.catalogueBasis) return false;
  const pageSize = parseCatalogueCount(results.dataset.cataloguePageSize);
  const count = parseCatalogueCount(results.querySelector(':scope > [data-result-count]')?.dataset.resultCount);
  if (!pageSize || count === null) return false;
  const query = requested.query;
  const basisChanged = query.basis !== null && query.basis !== applied.basis;
  const outsideResults = query.page > 0 && query.page >= Math.ceil(count / pageSize);
  const reset = basisChanged || outsideResults;
  return applied.page === (reset ? 0 : query.page) &&
    !!results.querySelector(':scope > [data-catalogue-reset]') === reset;
}

function createReaderRoutes(defaults) {
  const destination = url => readerDestination(url, defaults);

  function requestedLanguageDestination(requested, option) {
    const translated = new URL(requested);
    const selected = destination(translated);
    const language = new URL(option, requested).searchParams;
    for (const name of ['project', 'view']) {
      if (selected[name]) translated.searchParams.set(name, selected[name]);
    }
    for (const name of ['locale', 'language']) translated.searchParams.set(name, language.get(name));
    translated.searchParams.delete('basis');
    translated.hash = '';
    return translated.href;
  }

  function documentReturn(url, trigger) {
    const target = destination(url);
    const fromList = target.work && target.from === 'list';
    const list = fromList && trigger?.dataset.workLink === target.work
      && trigger.closest('[data-catalogue-route]');
    if (list && trigger.id === 'row-' + target.work) {
      const back = new URL(list.dataset.catalogueRoute, url);
      back.hash = trigger.id;
      return back.href;
    }

    // History and external entry can lack a mounted Work link. Serialize the
    // requested scope in the same canonical form as server return links.
    const fields = [['view', target.work ? 'work' : 'overview']];
    if (fromList) {
      fields.push(...catalogueQueryFields.map(name => [name, target.query[name]]));
    }
    fields.push(['project', target.project], ['locale', target.locale], ['language', target.language]);
    const encode = value => encodeURIComponent(value).replace(/[!'()*]/g, char =>
      '%' + char.charCodeAt(0).toString(16).toUpperCase()
    );
    const back = new URL('/', url);
    back.search = fields.filter(([, value]) => value != null)
      .map(([key, value]) => key + '=' + encode(value)).join('&');
    if (fromList) back.hash = 'row-' + target.work;
    return back.href;
  }

  return {destination, documentReturn, requestedLanguageDestination};
}
