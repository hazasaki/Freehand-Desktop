// swarm-controls-v6 · authenticated Freehand drawer. Rust owns all run state and permissions.
(() => {
  const node = (tag, text, cls = '') => el(tag, cls, text);
  const box = (cls, ...parts) => { const e = node('div', undefined, cls); e.append(...parts); return e; };
  const button = (label, action, cls = '') => {
    const b = node('button', label, cls); b.type = 'button'; b.onclick = action; return b;
  };
  const paths = {
    Board: 'M4 5h16v11H10l-6 4V5ZM8 9h8m-8 3h5',
    Members: 'M2 20c0-7 13-7 13 0M12 8a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0M16 5a3 3 0 0 1 0 6m1 4q5 0 5 5',
    Graph: 'M12 8v4m-7 4v-4h14v4M9 3h6v5H9zM2 16h6v5H2zM16 16h6v5h-6z',
    Settings: 'M4 7h4m4 0h8M4 17h9m4 0h3M8 4h4v6H8zM13 14h4v6h-4z',
    Search: 'M16 10a6 6 0 1 1-12 0 6 6 0 1 1 12 0m-1 5 5 5',
    Send: 'M12 20V4m-7 7 7-7 7 7', Pause: 'M8 5v14M16 5v14', Resume: 'M7 4l12 8-12 8z',
    Stop: 'M6 6h12v12H6z', Replay: 'M4 9a8 8 0 1 1 1 8M4 4v5h5',
  };
  const svg = (tag, attrs) => {
    const e = document.createElementNS('http://www.w3.org/2000/svg', tag);
    Object.entries(attrs).forEach(([k,v]) => e.setAttribute(k, v)); return e;
  };
  function glyph(name) {
    const g = svg('svg', {viewBox:'0 0 24 24',width:17,height:17,'aria-hidden':true,fill:'none',stroke:'currentColor','stroke-width':1.8,'stroke-linejoin':'round','stroke-linecap':'round'});
    g.append(svg('path',{d:paths[name]})); return g;
  }
  function iconButton(name, action, cls) {
    const b = button('', action, cls); b.title = name; b.setAttribute('aria-label', name); b.append(glyph(name)); return b;
  }
  function roleOf(id) {
    if (id === '@coordinator') return 'Lead';
    if (id === '@all') return 'Swarm';
    return id === '@freehand-verifier' ? 'Verifier' : 'Worker';
  }
  const mark = role => `/swarm-${role.toLowerCase()}.svg`;
  function avatar(id) {
    const role = roleOf(id), image = node('img', undefined, 'sw-avatar');
    image.src = mark(role);
    image.title = role;
    image.alt = role === 'Swarm' ? '' : role;
    return image;
  }
  const launch = button('Swarm', () => window.freehandPanels.openPanel('swarm'), 'chip');
  launch.id = 'swarm-open'; launch.prepend(avatar('@all')); $('more').before(launch);
  const short = id => id.replace(/^@freehand-/, '@');
  const time = t => new Date(t*1000).toLocaleTimeString([], {hour:'2-digit',minute:'2-digit'});
  const date = id => new Date(Number(id.split('-')[0])/1e6).toLocaleString([], {month:'short',day:'numeric',hour:'2-digit',minute:'2-digit',second:'2-digit'});
  const duration = n => n < 60 ? `${n}s` : `${Math.floor(n/60)}m ${n%60}s`;
  const fmt = n => n.toLocaleString();
  const money = n => n < .001 ? '<$0.001' : `$${n.toFixed(3)}`;
  const names = ['Board','Members','Graph','Settings'];
  const tone = id => ['var(--violet)','var(--ok)','var(--link)','var(--pink)','var(--amber)','var(--accent)'][id==='@coordinator'?0:1+[...id].reduce((n,c)=>n+c.charCodeAt(0),0)%5];
  const label = (text,control) => { const l=node('label',text); control.setAttribute('aria-label',text); l.append(control); return l; };
  let seq = 0;
  function open() {
    const sid=view.session, key=++seq, root=node('section',undefined,'fh-swarm');
    root.setAttribute('aria-label','Swarm');openDrawer('swarm','Swarm',[],[root]);
    const alive=()=>key===seq && root.isConnected && view.session===sid && view.drawer==='swarm';
    const path=`/api/sessions/${sid}/swarm`;
    let data=null, routes={}, policy={}, tab='Board', query='', selected='', pos=null, play=0, rev=0, poll=0, version='', editTask='';
    const title=node('strong','Swarm'),live=node('span','Connecting','sw-badge'),runs=node('select');
    runs.setAttribute('aria-label','Swarm run');runs.hidden=true;
    const nav=node('nav'), summary=box('sw-summary'), notice=node('p','','sw-notice'), controls=box('sw-controls'),content=box('sw-body'),footer=box('sw-footer');
    notice.setAttribute('role','status'); nav.setAttribute('aria-label','Swarm views');
    const tabs=names.map(name=>{const b=button(name,()=>switchTab(name));b.prepend(glyph(name));b.append(node('small'));return b;});nav.append(...tabs);
    const heading=box('sw-heading',title,live,runs);
    root.append(heading,summary,nav,controls,notice,content,footer);
    if(!sid){root.replaceChildren(empty('Start a conversation','Open a chat to view its swarm.'));return;}
    const members=()=>data?.members||[];
    const active=()=>data?.limits && !data.finished && !data.stale;
    function empty(head,desc){return box('sw-empty',avatar('@all'),node('strong',head),node('span',desc));}
    function stop(){clearInterval(play);play=0;}
    function switchTab(name,task='') {stop();tab=name;editTask=task;content.scrollTop=0;setup();draw();}
    async function save(payload,btn,message){
      if(!alive())return false;
      btn.disabled=true;
      try{await api(path,payload);if(!alive())return false;notice.textContent=message;await refresh();return true;}
      catch(err){if(alive())notice.textContent=err.message;return false;}
      finally{btn.disabled=false;}
    }
    function compose(){
      const form=node('form'), target=node('select'), input=node('input'),send=iconButton('Send',null,'sw-solid');
      target.setAttribute('aria-label','Recipient');target.append(new Option('@all','@all'));
      for(const m of members())if(!['failed','done','blocked'].includes(m.status))target.append(new Option(short(m.id),m.task));
      input.placeholder='Post to the team…';input.required=true;input.maxLength=3000;input.setAttribute('aria-label','Team message');send.type='submit';
      form.append(target,input,send);footer.append(form);
      form.onsubmit=async e=>{e.preventDefault();const text=input.value;
        if(text.trim() && await save({op:'post',run:data.id,task:target.value,body:text},send,'Queued on the shared board.') && text===input.value)input.value='';};
    }
    function setup(){
      controls.replaceChildren();footer.replaceChildren();notice.textContent='';
      tabs.forEach((b,i)=>b.setAttribute('aria-pressed',String(tab===names[i])));
      if(tab==='Board' && data){
        const search=node('input');search.type='search';search.placeholder='Search posts or @agent';search.setAttribute('aria-label','Search swarm posts');search.value=query;
        search.oninput=()=>{query=search.value;draw();};controls.append(box('sw-search',glyph('Search'),search));
        if(active())compose();
      }
      if(tab==='Graph' && data){
        const range=node('input');range.type='range';range.min=0;range.setAttribute('aria-label','Replay posts');
        range.oninput=()=>{stop();pos=Number(range.value);draw();};
        const toggle=button('Play',()=>{if(play){stop();draw();return;}if(pos===null||pos>=data.posts.length)pos=0;
          play=setInterval(()=>{if(!alive()||pos>=data.posts.length)stop();else pos++;draw();},650);draw();});
        controls.append(box('sw-play',iconButton('Replay',()=>{stop();pos=0;draw();}),toggle,range,button('Latest',()=>{stop();pos=null;draw();})));
      }
      if(tab==='Settings')settings();
    }
    function metrics(){
      const all=members(),done=all.filter(m=>m.status==='done').length;
      const failed=all.some(m=>['failed','blocked'].includes(m.status))||data?.verdict?.result==='fail';
      title.textContent=data?.title||'Swarm';
      live.textContent=!data?'Idle':data.stale?'Offline':!data.finished?'Live':failed?'Needs attention':'Finished';
      live.dataset.state=!data?'':data.stale?'paused':!data.finished?'running':failed?'failed':'done';
      tabs[0].lastChild.textContent=data?fmt(data.total):'';tabs[1].lastChild.textContent=data?all.length+1:'';
      summary.replaceChildren(); if(!data)return;
      const progress=box('sw-progress');progress.setAttribute('aria-hidden','true');
      for(const m of all){const seg=node('i');seg.dataset.state=m.status;seg.title=`${m.id} · ${m.status}`;progress.append(seg);}
      const row=box('sw-strip',node('b',`${done}/${all.length} done`));
      const busy=all.filter(m=>['running','paused','sleeping'].includes(m.status)).length;
      if(data.limits && !data.finished)row.append(node('span',`${busy}/${data.limits.jobs} slots`));
      const total=field=>all.reduce((n,m)=>n+(m.usage?.[field]||0),0);
      if(total('tokens'))row.append(node('span',`${all.some(m=>m.ended&&!m.usage?.tokens)?'≥':''}${fmt(total('tokens'))} tokens`));
      if(total('cost'))row.append(node('span',`${all.some(m=>m.ended&&!m.usage?.cost)?'≥':''}${money(total('cost'))}`));
      if(data.limits?.round)row.append(node('b',`Repair ${data.limits.round}`));
      summary.append(progress,row);
      const v=data.verdict;
      if(v && v.result!=='not_requested' && (data.finished||data.stale)){
        const result=node('details',undefined,'sw-result');result.dataset.state=v.result==='pass'?'done':'failed';
        const text=`Verification · ${v.result.toUpperCase().replaceAll('_',' ')}`;
        result.append(node('summary',text),node('p',v.evidence||'No confirmed verdict for this run.'));summary.append(result);
      }
    }
    function board(){
      const posts=data.posts.filter(p=>`${p.from} ${p.to} ${p.body}`.toLowerCase().includes(query.toLowerCase()));
      if(!posts.length) content.append(empty('No matching posts','Try an agent name or clear the search.'));
      if(data.posts.length<data.total)content.append(node('small','Showing the latest 512 posts.'));
      for(const p of posts){
        const from=node('b',short(p.from));from.title=p.from;
        const to=node('span','→ '+short(p.to));to.title=p.to;
        const head=box('sw-row',from,to,node('time',`#${p.number} · ${time(p.at)}`));
        const copy=box('sw-copy',head,node('p',p.body));
        if(p.kind==='assignment')copy.append(node('small','Task assigned','sw-caption'));
        else if(typeof p.read==='boolean')copy.append(node('small',p.read?'✓✓ Read':'Queued','sw-caption'));
        content.append(box('sw-post',avatar(p.from),copy));
      }
    }
    function team(){
      content.append(box('sw-lead',avatar('@coordinator'),node('b','@coordinator'),node('small','Lead · Current chat')));
      for(const m of members()){
        const state=node('span',m.status,'sw-badge');state.dataset.state=m.status;
        const name=node('b',short(m.id));name.title=m.id;
        const card=box('sw-member',box('sw-row',avatar(m.id),name,state));
        const detail=node('p',m.brief);card.append(detail);
        const stats=[m.usage?.model||m.route.model||'Default model',m.route.effort||'Default effort'];
        if(m.inputs?.length) stats.push(m.inputs.join(' + '));
        if(m.dependencies?.length)card.append(node('small','After '+m.dependencies.map(n=>'@'+n).join(' + ')));
        if(m.started&&m.ended)stats.push(duration(Math.max(0,m.ended-m.started)));
        if(m.usage?.tokens)stats.push(`${fmt(m.usage.tokens)} tokens`);
        if(m.usage?.cost)stats.push(money(m.usage.cost));
        if(m.ended&&!m.usage?.tokens)stats.push('Tokens —');
        if(m.ended&&!m.usage?.cost)stats.push('Cost —');
        if(m.reused)stats.push('Reused commit');
        const strip=box('sw-meta',...stats.map(s=>node('span',s)));strip.title=`Requested: ${m.route.model||'default'} · effort ${m.route.effort||'default'}`;card.append(strip);
        if(m.detail)card.append(node('code',m.status==='done'?m.detail.slice(0,12):m.detail,'sw-detail'));
        const actions=box('sw-actions',button('Routing',()=>switchTab('Settings',m.task)));
        if(active() && ['running','paused','sleeping'].includes(m.status)){
          for(const op of [m.status==='running'?'Pause':'Resume','Stop']){
            const b=button(op,()=>{if(op==='Stop'&&!confirm(`Stop ${m.id}? Uncommitted work stays in its worktree. Detached jobs may continue.`))return;
              save({op:op.toLowerCase(),task:m.task,run:data.id},b,`${op} requested for ${short(m.id)}.`);});
            b.prepend(glyph(op));if(op==='Pause')b.title='Pauses Freehand, not independent shell jobs or requests in flight.';if(op==='Stop')b.className='sw-danger';actions.append(b);
          }
        }
        card.append(actions);content.append(card);
      }
      if(data.limits && (data.stale || data.finished && (members().some(m=>m.status!=='done') || ['fail','not_verified'].includes(data.verdict?.result)))){
        const draft=button('Draft recovery request',()=>{
          if(!alive()||!/^\d+-\d+$/.test(data.id))return;
          if($('input').value.trim() || view.sending || $('input').disabled){notice.textContent='Finish your current draft first.';return;}
          closeDrawer();setInput(`Use the swarm skill. Check unfinished worktrees and active workers for run ${data.id}. If no workers are active and it is safe, run freehand-tree retry ${data.id} from the original repository. Preserve existing work and report the new run ID.`);grow();
        });
        content.append(box('sw-group',node('b','Recover committed work'),node('p','Review unfinished trees first. This prepares a chat draft, not a new run.'),node('code',`freehand-tree retry ${data.id}`),draft));
      }
    }
    function settings(){
      content.replaceChildren();
      const form=node('form',undefined,'sw-group'),task=node('input'),ids=node('datalist'),models=node('datalist');
      ids.id='sw-task-list';models.id='sw-model-list';task.setAttribute('list',ids.id);task.placeholder='e.g. api/tests';task.required=true;task.maxLength=512;
      const known=new Set([...Object.keys(routes),...members().map(m=>m.task)]);known.forEach(n=>ids.append(new Option(n,n)));
      new Set([...(view.models||[]),modelNow()].filter(Boolean)).forEach(n=>models.append(new Option(n,n)));
      function routeFields(prefix,r){
        const model=node('input'), effort=node('select');model.placeholder='Freehand default';model.maxLength=160;model.setAttribute('list',models.id);
        function levels(v){const opts=model.value?effortsFor(model.value):['none','low','medium','high','xhigh','max'];
          effort.replaceChildren(new Option('Default',''),...[...new Set([...opts,...(v?[v]:[])])].map(n=>new Option(n,n)));effort.value=v||'';}
        const fill=entry=>{model.value=entry?.model||'';levels(entry?.effort);};fill(r);
        model.oninput=()=>levels(effort.value && effortsFor(model.value).includes(effort.value)?effort.value:'');
        return {row:box('sw-fields',label(prefix+'Model ID',model),label(prefix+'Effort',effort)),fill,value:()=>({model:model.value.trim()||null,effort:effort.value||null})};
      }
      const route=routeFields('');task.value=editTask;task.oninput=()=>route.fill(routes[task.value]);task.oninput();
      const saveRoute=node('button','Save for next run','sw-solid');saveRoute.type='submit';
      form.append(node('strong','Task routing'),node('small','Overrides apply to future runs in this conversation.'),label('Task',task),route.row,ids,models,saveRoute);
      const saved=box('sw-presets');
      function presets(){saved.replaceChildren();for(const [n,r] of Object.entries(routes)){
        saved.append(button(`${n} · ${r.model||'default'} · ${r.effort||'default'}`,()=>{task.value=n;route.fill(r);task.focus();}));}}
      presets();form.append(saved,node('small','Clear both fields and save to remove a preset.'));
      form.onsubmit=async e=>{e.preventDefault();if(await save({task:task.value.trim(),route:route.value()},saveRoute,'Task routing saved.'))presets();};
      const caps=node('form',undefined,'sw-group'),fields={};
      function limit(k,text,max){const n=node('input');n.type='number';n.min=0;n.max=max;n.step=1;n.required=true;n.value=policy[k]||0;fields[k]=n;return label(text,n);}
      const light=routeFields('Light ',policy.light), deep=routeFields('Deep ',policy.deep);
      const pool=structuredClone(policy.models||[]), profiles=box('sw-presets'), pick=node('input');
      pick.setAttribute('list',models.id);pick.placeholder='Select or enter model ID';pick.maxLength=160;
      const hint=node('small','Use the catalog to suggest inputs, then confirm your provider supports them.');
      const modes=['image','audio','video'].map(kind=>{
        const b=button(kind,()=>b.setAttribute('aria-pressed',b.getAttribute('aria-pressed')!=='true'));
        b.setAttribute('aria-pressed',false); return b;
      });
      function listProfiles(){
        profiles.replaceChildren();
        pool.forEach(({model,inputs},i)=>{
          const remove=button('Remove',()=>{pool.splice(i,1);listProfiles();});
          remove.setAttribute('aria-label',`Remove ${model}`);
          const line=box('sw-actions',node('span',`${i+1}. ${model} · ${inputs.join(' + ')}`));
          if(i)line.append(button('Move up',()=>{pool.splice(i-1,0,...pool.splice(i,1));listProfiles();}));
          line.append(remove);profiles.append(line);
        });
      }
      listProfiles();
      const suggest=button('Look up inputs',async()=>{
        const model=pick.value.trim();if(!model)return;
        try{
          const {inputs}=await api('/api/model-inputs',{model});
          if(pick.value.trim()!==model)return;
          modes.forEach(b=>b.setAttribute('aria-pressed',inputs.includes(b.textContent)));
          hint.textContent=inputs.length?`Catalog: ${inputs.join(', ')}. Check your provider before saving.`:'No catalog entry. Select only confirmed inputs.';
        }catch(err){hint.textContent=err.message;}
      });
      pick.oninput=()=>{modes.forEach(b=>b.setAttribute('aria-pressed',false));hint.textContent='Text is required for all workers.';};
      const add=button('Add model',()=>{
        const model=pick.value.trim();
        if(!model||pool.some(p=>p.model===model)||pool.length>=12){hint.textContent='Enter a unique model ID (12 maximum).';return;}
        pool.push({model,inputs:['text',...modes.filter(b=>b.getAttribute('aria-pressed')==='true').map(b=>b.textContent)]});
        pick.value='';pick.oninput();listProfiles();hint.textContent='Save run policy to apply changes.';
      });
      caps.append(node('strong','Smart router'),node('small','First compatible model wins. Compatible role defaults take priority. Incompatible pinned tasks stop. Empty list keeps the default routing.'),
        profiles,label('Approved model',pick),box('sw-modes',node('span','text'),...modes),box('sw-actions',suggest,add),hint,
        node('small','Input paths are local. Routing does not upload files or guarantee native decoding.'));
      const submit=node('button','Save run policy','sw-solid');submit.type='submit';
      caps.append(node('strong','Run limits'),node('small','Zero disables a limit. Paused workers still use a slot and wall time.'),
        box('sw-fields',limit('slots','Slot cap · 16 max',16),limit('seconds','Seconds / worker',86400)),
        box('sw-fields',limit('tokens','Soft token limit',1e9),limit('repairs','Repair rounds · 0–3',3)),
        node('small','Usage is checked between workers. Active calls can exceed the limit. Each repair starts a new fixer and verifier after FAIL.'),
        node('strong','Role defaults'),node('small','Light: docs, lint, smoke, format, summary. Deep: core, architect, review, repair, verifier.'),light.row,deep.row,submit);
      caps.onsubmit=e=>{e.preventDefault();const values=Object.fromEntries(Object.entries(fields).map(([k,n])=>[k,n.valueAsNumber]));
        save({op:'policy',policy:{...values,models:pool,light:light.value(),deep:deep.value()}},submit,'Run policy saved for this chat.');};
      content.append(form,caps);
    }
    function draw(){
      if(!alive())return;metrics(); if(tab==='Settings')return;
      const atBottom=content.scrollHeight-content.scrollTop-content.clientHeight<40;
      const focus=[...content.querySelectorAll('button')].indexOf(document.activeElement);
      content.replaceChildren();
      if(!data){const start=empty('No swarm yet','Ask Freehand to use the swarm skill in this conversation. Tasks and messages will appear here.');
        start.append(button('Configure model routing',()=>switchTab('Settings')));content.append(start);return;}
      if(tab==='Board'){board();if(atBottom && !query)content.scrollTop=content.scrollHeight;}
      if(tab==='Members')team();
      if(tab==='Graph'){
        const n=Math.min(pos??data.posts.length,data.posts.length),range=controls.querySelector('input');range.max=data.posts.length;range.value=n;
        controls.querySelectorAll('button')[1].textContent=play?'Pause':'Play';
        const running=new Set();
        if(pos===null && active()){
          running.add('@coordinator');running.add('@all');
          for(const m of members())if(m.status==='running')running.add(m.id);
        }
        content.append(node('small',`${n} / ${data.posts.length} posts · line weight shows volume`));
        paintGraph(content,data.graph,n,running,!!play);
      }
      if(focus>=0)content.querySelectorAll('button')[focus]?.focus({preventScroll:true});
    }
    async function refresh(){
      clearTimeout(poll);if(!alive())return;const q=++rev;
      try{
        const got=await api(`${path}?run=${encodeURIComponent(selected)}`);if(!alive()||rev!==q)return;
        const v=JSON.stringify(got);if(v===version)return;
        const reset=!version||data?.id!==got.swarm?.id||!!active()!==!!(got.swarm?.limits&&!got.swarm.finished&&!got.swarm.stale);
        version=v;routes=got.routes;policy=got.policy||{};data=got.swarm;
        runs.replaceChildren(new Option('Latest run',''),...got.runs.map(r=>new Option(date(r),r)));runs.value=selected;runs.hidden=got.runs.length<2;
        if(reset){pos=null;stop();if(tab!=='Settings'||!content.childElementCount)setup();}
        draw();
      }catch(err){if(alive()&&rev===q){notice.textContent=err.message;live.textContent='Disconnected';live.dataset.state='failed';version='';}}
      finally{if(alive()&&rev===q)poll=setTimeout(refresh,active()?1400:3500);}
    }
    runs.onchange=()=>{selected=runs.value;stop();refresh();};refresh();
  }
  // Share the exact colour stops of Freehand's Activity trace. An arrow spans
  // one gradient; reflecting and translating it twice gives a seamless loop.
  function flowPaint(g,marker){
    const spectrum=activityGlyph().querySelector('linearGradient');
    spectrum.id='sw-spectrum';
    const motion=spectrum.querySelector('animateTransform');
    motion?.remove();
    const colors=Array.from(spectrum.children,stop=>stop.getAttribute('stop-color')).reverse();
    const tip=marker.cloneNode(true);tip.id='sw-flow-tip';
    tip.firstChild.setAttribute('fill',colors[0]);
    if(motion)tip.firstChild.append(svg('animate',{attributeName:'fill',dur:motion.getAttribute('dur'),
      values:colors.concat(colors.slice(0,-1).reverse()).join(';'),repeatCount:'indefinite'}));
    const defs=svg('defs',{});defs.append(spectrum,tip);g.append(defs);
    let index=0;
    return path=>{
      const a=path.getPointAtLength(0),b=path.getPointAtLength(path.getTotalLength());
      const id=`sw-flow-${index++}`;
      const grad=svg('linearGradient',{id,href:'#sw-spectrum',x1:a.x,y1:a.y,x2:b.x,y2:b.y});
      if(motion){
        const shift=motion.cloneNode();shift.setAttribute('to',`${2*(b.x-a.x)} ${2*(b.y-a.y)}`);
        grad.append(shift);
      }
      defs.append(grad);path.setAttribute('stroke',`url(#${id})`);path.setAttribute('marker-end','url(#sw-flow-tip)');
    };
  }
  function paintGraph(host,scene,step,running,playing){
    if(!scene){host.append(node('p','No graph for this older run.'));return;}
    const g=svg('svg',{viewBox:`0 0 640 ${scene.height}`,role:'img','aria-label':'Directed graph of swarm communications'});
    const marker=svg('marker',{id:'sw-arrow',viewBox:'0 0 10 10',refX:9,refY:5,markerWidth:4,markerHeight:4,orient:'auto-start-reverse'});
    marker.append(svg('path',{d:'M0 0 L10 5 L0 10 Z',fill:'var(--soft)'}));g.append(marker);
    const list=box('sw-links'),active=new Set();
    let flow;
    for(const edge of scene.edges){
      const count=edge.steps.filter(i=>i<=step).length;if(!count)continue;
      active.add(edge.from);active.add(edge.to);
      const last=edge.steps.includes(step),line=box('sw-row',node('b',short(edge.from)),node('span','→ '+short(edge.to)),node('small',String(count)));
      line.style.setProperty('--tone',tone(edge.from));list.append(line);
      const moving=playing ? last : running.has(edge.from) && running.has(edge.to);
      const path=svg('path',{d:edge.path,fill:'none',stroke:tone(edge.from),'stroke-opacity':moving||last?1:.54,
        'stroke-width':(moving?2.4:1.2)+Math.min(6,Math.log2(count+1)),'marker-end':'url(#sw-arrow)'});
      g.append(path);
      if(moving){flow??=flowPaint(g,marker);flow(path);}
    }
    for(const {id,x,y,label} of scene.nodes){
      const color=tone(id),group=svg('g',{opacity:active.has(id)?1:.55});
      group.append(svg('rect',{x:x-76,y:y-17,width:152,height:34,rx:12,fill:'var(--raised)',stroke:color,'stroke-width':1.5}));
      const role=roleOf(id), full=svg('title',{});full.textContent=`${role} · ${id}`;
      const icon=svg('image',{x:x-69,y:y-12,width:24,height:24,href:mark(role)});
      const t=svg('text',{x:x+14,y:y+5,'text-anchor':'middle',fill:'var(--ink)'});
      t.textContent=label.length>13 ? label.slice(0,12)+'…' : label;
      group.append(full,icon,t);g.append(group);
    }
    host.append(box('sw-map',g),list);
    // Keep phase across polling updates and replay frames.
    if(flow)g.setCurrentTime((performance.now()%4000)/1000);
    for (const text of g.querySelectorAll('text')) {
      if (text.getComputedTextLength()>106) {text.setAttribute('lengthAdjust','spacingAndGlyphs');text.setAttribute('textLength','106');}
    }
  }
  window.freehandSwarm={open};
})();
