// One enhancement lifetime and one modal authority over server-owned native HTML.
// Factories are local to the CSP-pinned bundle; they expose no browser globals.
function isUnmodifiedPrimaryInput(event) {
  return event.button === 0 && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey;
}

function createReaderLifetime() {
  const controller = new AbortController(), cleanups = new Set(), frames = new Set();
  let disposed = false;
  return {
    get disposed() { return disposed; },
    on(target, type, listener, options = {}) {
      target.addEventListener(type, listener, {...options, signal:controller.signal});
    },
    cleanup(fn) { cleanups.add(fn); return () => cleanups.delete(fn); },
    observe(target, callback) {
      if (disposed) return () => {};
      const observer = new ResizeObserver(() => { if (!disposed && target.isConnected) callback(); });
      observer.observe(target);
      const disconnect = () => { observer.disconnect(); cleanups.delete(disconnect); };
      cleanups.add(disconnect); return disconnect;
    },
    frame(callback) {
      if (disposed) return;
      const id = requestAnimationFrame(() => { frames.delete(id); if (!disposed) callback(); });
      frames.add(id); return id;
    },
    dispose() {
      if (disposed) return;
      disposed = true; controller.abort();
      for (const id of frames) cancelAnimationFrame(id);
      frames.clear();
      for (const cleanup of [...cleanups]) cleanup();
      cleanups.clear();
    }
  };
}

function createReaderModal(lifetime) {
  const owners = new Map(), siblings = new Map();
  const priority = ['evidence','figure','drawer'];
  let current = null;
  let originalAttributes = null;
  function blockedSiblings(root) {
    const blocked = new Set();
    for (let child=root; child?.parentElement; child=child.parentElement) {
      for (const sibling of child.parentElement.children) {
        if (sibling===child || sibling.matches('script,.evidence-backdrop,.nav-backdrop')) continue;
        blocked.add(sibling);
      }
      if (child.parentElement===document.body) break;
    }
    return blocked;
  }
  function sync() {
    const next = priority.map(owner=>owners.get(owner)).find(entry=>entry?.root.isConnected);
    if (current?.root!==next?.root) {
      if (current) {
        for (const [attribute,value] of originalAttributes) {
          if (value===null) current.root.removeAttribute(attribute);
          else current.root.setAttribute(attribute,value);
        }
      }
      if (next) {
        const root=next.root;
        originalAttributes=['role','aria-modal'].map(attribute=>[attribute,root.getAttribute(attribute)]);
        root.setAttribute('role','dialog');root.setAttribute('aria-modal','true');
      } else originalAttributes=null;
    }
    current=next;
    const blocked=blockedSiblings(current?.root);
    for (const [node,inert] of siblings) {
      if (blocked.has(node)) continue;
      node.inert=inert;
      siblings.delete(node);
    }
    for (const node of blocked) {
      if (!siblings.has(node)) siblings.set(node,node.inert);
      if (!node.inert) node.inert=true;
    }
  }
  const modal = {
    set(owner, root, dismiss) {
      if (!root&&!owners.has(owner)) return;
      if (root) owners.set(owner,{root,dismiss}); else owners.delete(owner);
      sync();
    },
    clear() { owners.clear();sync(); }
  };
  lifetime.on(document,'keydown',event=>{
    if (!current || event.defaultPrevented) return;
    if (event.key==='Escape') { event.preventDefault(); current.dismiss?.(); return; }
    if (event.key!=='Tab') return;
    const root=current.root;
    const controls=[...root.querySelectorAll('a[href],button:not(:disabled),summary,input,select,[tabindex="0"]')]
      .filter(n=>n.getClientRects().length && !n.closest('details:not([open]) :not(summary)'));
    const first=controls[0],last=controls.at(-1),active=document.activeElement;
    if (!first) { event.preventDefault(); root.focus({preventScroll:true}); }
    else if (event.shiftKey && (!root.contains(active) || active===first || active===root)) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && (!root.contains(active) || active===last || active===root)) { event.preventDefault(); first.focus(); }
  });
  lifetime.cleanup(modal.clear);
  return modal;
}
