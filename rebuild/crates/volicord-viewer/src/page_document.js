// Decode the authoritative document before handing any of it to the live reader.
const observationHead='meta[name="volicord-observation"],meta[name="volicord-observation-unavailable"]';
const readerHead='style,'+observationHead;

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
  const missing=main.querySelector('[data-unavailable-work]');
  const missingMarker=parsed.head.querySelector('meta[name="volicord-observation-unavailable"]');
  const searchError=catalogue?.list.querySelector('[data-catalogue-search-error]:not([hidden])');
  let outcome;
  if(response.ok)outcome={kind:'loaded'};
  else if(response.status===404&&requested.work&&missing?.dataset.unavailableWork===requested.work&&
      missingMarker?.content==='work-not-found'){
    outcome={kind:'work-unavailable',message:missing.querySelector('h1')?.textContent};
  }else if(response.status===400&&!requested.work&&searchError){
    outcome={kind:'search-rejected',message:searchError.textContent};
  }else throw Error('unavailable reader response');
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

function attachInitialDocument(bundleNode){
  const payload=document.querySelector('body > [data-initial-content]');
  if(!payload||!document.querySelector('body > [data-initial-ready]')){
    payload?.remove();
    return false;
  }
  const head=payload.querySelector('template[data-initial-head]');
  if(head){
    replaceReaderHead(observationHead,head.content.childNodes);
    head.remove();
  }
  attachReaderBody(bundleNode,()=>document.body.replaceChildren(...payload.childNodes));
  return true;
}
