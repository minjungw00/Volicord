// Decode the authoritative document before handing any of it to the live reader.
const observationHead='meta[name="volicord-observation"],meta[name="volicord-observation-unavailable"]';
const readerHead='style,'+observationHead;

function readPageDocument(html,response,url,bundle){
  const parsed=new DOMParser().parseFromString(html,'text/html');
  const script=parsed.querySelector('script[data-viewer-reading]');
  // The server may have changed builds. Let a native load install that bundle.
  if(script&&script.textContent!==bundle)return null;
  const list=parsed.querySelector('#works[data-catalogue-route]');
  const results=list?.querySelector(':scope > [data-catalogue-results]');
  const catalogue=results?{list,results}:null;
  const project=parsed.body.dataset.projectId;
  const requestedProject=url.searchParams.get('project');
  const rejectedSearch=response.status===400&&catalogue?.list.querySelector('[data-catalogue-search-error]:not([hidden])');
  if(!parsed.querySelector('main#viewer-content')||parsed.body.dataset.viewerMode!=='live'||!script||
      !/^[0-9a-f]{32}$/.test(project||'')||(requestedProject!==null&&project!==requestedProject.toLowerCase())||
      (!response.ok&&response.status!==404&&!rejectedSearch))throw Error('unavailable reader response');
  parsed.querySelectorAll('script').forEach(node=>node.remove());
  return {parsed,catalogue};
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
