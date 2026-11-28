// Work catalogue routes carry the submitted selection separately from any editor draft.
const catalogueQueryFields = ['q', 'page', 'sort', 'state', 'basis'];

function readCatalogueQuery(params) {
  return Object.fromEntries(catalogueQueryFields.map(name => [name, params.get(name)]));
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
  const query = view === 'work' ? readCatalogueQuery(url.searchParams) : null;
  if (query) {
    query.q ??= '';
    query.page = Number(query.page ?? 0);
    query.sort ??= 'recent';
  }
  return {
    project: param('project')?.toLowerCase(),
    locale: param('locale'),
    language: param('language'),
    view,
    work: url.searchParams.get('work')?.toLowerCase(),
    from: url.searchParams.get('from'),
    query
  };
}

function matchesReaderDestination(href, requested, {appliedCatalogue = false} = {}) {
  if (!href) return false;
  const url = new URL(href, location.href);
  if (url.origin !== location.origin || url.pathname !== '/') return false;
  const delivered = readerDestination(url);
  const scope = ['project', 'locale', 'language', 'view', 'work', 'from'];
  if (!scope.every(name => delivered[name] === requested[name])) return false;
  if (!requested.query) return true;
  const fields = appliedCatalogue ? ['q', 'sort', 'state'] : catalogueQueryFields;
  return fields.every(name => delivered.query[name] === requested.query[name]);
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
    const fromList = target.work && url.searchParams.get('from') === 'list';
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
      const query = readCatalogueQuery(url.searchParams);
      query.q ??= '';
      query.page = String(Number(query.page ?? 0));
      query.sort ??= 'recent';
      fields.push(...catalogueQueryFields.map(name => [name, query[name]]));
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
