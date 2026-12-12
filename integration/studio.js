// Artifacts are local session files, not provider attachments.
window.freehandStudio = () => {
  const sid = view.session, root = el('section','fh-studio'), list = el('div','studio-list');
  openDrawer('studio','Artifacts Studio',[],[root]);
  if (!sid) { root.append(el('p','lede','Open a conversation first.')); return; }
  const header = el('div','studio-row'), controls = el('div','studio-row');
  const reload = el('button','btn','Refresh'), search = el('input'), filter = el('select'), status = el('p','lede');
  status.setAttribute('role','status');
  search.type='search'; search.placeholder='Find an artifact'; search.setAttribute('aria-label', search.placeholder);
  filter.setAttribute('aria-label','Artifact type');
  for(const kind of ['All','Video','Audio','Image','Document','Code']) filter.append(new Option(kind,kind));
  header.append(el('strong','','Artifacts Studio'),reload); controls.append(search,filter); root.append(header,controls,status,list);
  const kindOf = path => {
    const ext = path.split('.').pop().toLowerCase();
    if (/^(mp4|mov|mkv|webm|avi|m4v|3gp|ogv)$/.test(ext)) return 'Video';
    if (/^(mp3|wav|aac|opus|ogg|oga|flac|m4a|weba)$/.test(ext)) return 'Audio';
    if (isImagePath(path)) return 'Image';
    if (/^(pdf|md|txt|csv|html?|rtf|docx?)$/.test(ext)) return 'Document';
    return 'Code';
  };
  let files=[];
  const active=()=>root.isConnected && sid===view.session;
  function draw(){
    const results=files.filter(f=>(filter.value==='All'||filter.value===kindOf(f.path)) && f.path.toLowerCase().includes(search.value.toLowerCase()));
    status.textContent=files.length ? `${results.length} of ${files.length} · Latest changes and session uploads` : 'No changed files or media uploads yet.';
    list.replaceChildren();
    for(const f of results){
      const kind=kindOf(f.path), item=el('div','studio-row'), open=el('button','studio-open'), menu=el('button','btn','•••');
      menu.setAttribute('aria-label',`Actions for ${f.path}`);
      open.append(el('b','',baseName(f.path)),el('small','',`${kind} · ${f.note} · ${f.path}`));
      open.onclick=()=>{if(active()) previewFile(sid,f.path);};
      menu.onclick=()=>{if(active()) fileMenu(menu,sid,f.path);};
      item.append(el('code','',kind.slice(0,3).toUpperCase()),open,menu); list.append(item);
    }
  }
  async function load(){
    reload.disabled=true;status.textContent='Loading artifacts…';
    try {
      const [changes,uploads]=await Promise.all(['changes','artifacts'].map(k=>api(`/api/sessions/${sid}/${k}`)));
      if(!active()) return;
      files=[...changes.files.filter(f=>f.status!=='D').map(f=>({path:f.path,note:f.status==='A'?'Created':'Updated'})),
             ...uploads.files.map(f=>({path:f.path,note:`Uploaded · ${(f.bytes/1048576).toFixed(2)} MB`}))];
      draw();
    } catch(e){if(active())status.textContent=e.message;}
    finally{reload.disabled=false;}
  }
  search.oninput=filter.onchange=draw; reload.onclick=load; load();
};
