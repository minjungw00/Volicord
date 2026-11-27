// Decode the authoritative document before handing any of it to the live reader.
const observationHead='meta[name="volicord-observation"],meta[name="volicord-observation-unavailable"]';
const readerHead='style,'+observationHead;

function readPageOutcome(main,head,status,requested){
  if(status>=200&&status<300)return {kind:'loaded'};
  if(status===404&&requested.work){
    const missing=main.querySelector('[data-unavailable-work]');
    const marker=head?.querySelector('meta[name="volicord-observation-unavailable"]');
    if(missing?.dataset.unavailableWork===requested.work&&marker?.content==='work-not-found'){
      return {kind:'work-unavailable',message:missing.querySelector('h1')?.textContent};
    }
  }
  if(status===400&&!requested.work){
    const searchError=main.querySelector('#works[data-catalogue-route] [data-catalogue-search-error]:not([hidden])');
    if(searchError)return {kind:'search-rejected',message:searchError.textContent};
  }
  return null;
}

function readPageDocument(html,response,requested,bundle){
  const parsed=new DOMParser().parseFromString(html,'text/html');
  const script=parsed.querySelector('script[data-viewer-reading]');
  // The server may have changed builds. Let a native load install that bundle.
  if(script&&script.textContent!==bundle)return null;
  const list=parsed.querySelector('#works[data-catalogue-route]');
  const results=list?.querySelector(':scope > [data-catalogue-results]');
  const catalogue=results?{list,results}:null;
  const project=parsed.body.dataset.projectId;
  const main=parsed.querySelector('main#viewer-content');
  if(!main||parsed.body.dataset.viewerMode!=='live'||!script||
      !/^[0-9a-f]{32}$/.test(project||'')||(requested.project!==undefined&&project!==requested.project)){
    throw Error('unavailable reader response');
  }
  const outcome=readPageOutcome(main,parsed.head,response.status,requested);
  if(!outcome)throw Error('unavailable reader response');
  parsed.querySelectorAll('script').forEach(node=>node.remove());
  return {parsed,catalogue,outcome};
}

function replaceReaderHead(selector,nodes){
  document.head.querySelectorAll(selector).forEach(node=>node.remove());
  document.head.append(...nodes);
}

function attachReaderBody(bundleNode,attach){
  attach();
  // Keep the already executed bundle as the witness for subsequent reads.
  document.body.append(bundleNode);
}

function attachPageDocument(parsed,bundleNode,applyCatalogue){
  const head=Array.from(parsed.head.querySelectorAll(readerHead),node=>document.importNode(node,true));
  document.documentElement.lang=parsed.documentElement.lang;
  document.title=parsed.title;
  replaceReaderHead(readerHead,head);
  attachReaderBody(bundleNode,()=>{
    if(applyCatalogue){
      applyCatalogue();
      delete document.body.dataset.pageLoading;
    }else document.body.replaceWith(document.adoptNode(parsed.body));
  });
}

function attachInitialDocument(bundleNode,requested){
  const body=document.body;
  const payload=body.querySelector(':scope > [data-initial-content]');
  const marker=body.querySelector(':scope > [data-initial-ready]');
  const status=Number(marker?.dataset.initialStatus);
  const main=payload?.querySelector('main#viewer-content');
  const head=payload?.querySelector('template[data-initial-head]');
  const recovery=main?.querySelector('[data-navigation-error]');
  const outcome=main&&(recovery&&status>=400&&status<600
    ?{kind:'failed',message:recovery.querySelector('h1')?.textContent}
    :readPageOutcome(main,head?.content,status,requested));
  if(!outcome){
    payload?.remove();
    return null;
  }
  if(head){
    replaceReaderHead(observationHead,head.content.childNodes);
    head.remove();
  }
  // The existing live region can announce the result across the swap.
  const live=body.querySelector(':scope > #page-navigation-status');
  attachReaderBody(bundleNode,()=>{
    for(const child of [...body.childNodes])if(child!==live)child.remove();
    if(live)live.before(...payload.childNodes);
    else body.append(...payload.childNodes);
  });
  return outcome;
}
