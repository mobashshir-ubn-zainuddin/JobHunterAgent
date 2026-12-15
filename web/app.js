'use strict';
const $ = s=>document.querySelector(s);
const svg = (s,view='0 0 24 24')=>`<svg aria-hidden="true" viewBox="${view}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${s}</svg>`;
const paths={
  mail:'M3 5h18v14H3ZM3 6l9 7 9-7',
  inbox:'M4 7V4h16v3M3 10V8h18v2M2 12h6l2 3h4l2-3h6v8H2Z',
  saved:'M6 5q0-2 2-2h8q2 0 2 2v16l-6-4-6 4Z',
  applied:'M21 12a9 9 0 1 1-4-7.5M8 11l4 4L22 4',
  archived:'M3 4h18v5H3zM5 9v11h14V9M10 13h4',
  plug:'m14 3-3 3m10 4-3 3m-8-8 9 9m-8-8L6 11a5 5 0 0 0 7 7l5-5M7 17l-5 5',
  sliders:'M4 7h6m4 0h6M4 17h10m4 0h2M14 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  bell:'M18 9a6 6 0 0 0-12 0c0 5-3 5-3 8h18c0-3-3-3-3-8M10 20q2 3 4 0',
  gear:'M10 3h4l.7 2.1 2 .9 2-.9 2.4 3.5-1.5 1.7v3.4l1.5 1.7-2.4 3.5-2-.9-2 .9L14 21h-4l-.7-2.1-2-.9-2 .9-2.4-3.5 1.5-1.7v-3.4L2.9 8.6l2.4-3.5 2 .9 2-.9ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  search:'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0M16 16l5 5',
  sync:'M4 10a8 8 0 0 1 14-3l2 3M20 5v5h-5M20 14a8 8 0 0 1-14 3l-2-3m0 5v-5h5',
  plus:'M12 5v14M5 12h14',menu:'M3 5h18M3 12h18M3 19h18',down:'m6 9 6 6 6-6',chevron:'m9 6 6 6-6 6',
  filter:'M3 5h18M6 12h12M9 19h6',sort:'M7 4v16m-4-4 4 4 4-4M17 20V4m-4 4 4-4 4 4',
  pin:'M19.5 10c0 5.2-7.5 12-7.5 12S4.5 15.2 4.5 10a7.5 7.5 0 0 1 15 0ZM14.6 10a2.6 2.6 0 1 1-5.2 0 2.6 2.6 0 1 1 5.2 0',
  case:'M5 7h14q2 0 2 2v10q0 1-2 1H5q-2 0-2-1V9q0-2 2-2M8 7V5q0-2 2-2h4q2 0 2 2v2M3 12q9 3 18 0M12 13v2',
  wallet:'M4 6V5l13-2 1 4M3 6h16q2 0 2 2v11q0 2-2 2H5q-2 0-2-2ZM21 11h-5q-4 2.5 0 5h5',
  clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
  upRight:'M5 19 19 5M6 5h13v13',back:'M20 12H4m6-6-6 6 6 6',close:'m6 6 12 12M18 6 6 18',
  stars:'m10 4 2.4 6.6L19 13l-6.6 2.4L10 22l-2.4-6.6L1 13l6.6-2.4zM19 2v6m-3-3h6',
  link:'M10 13a4 4 0 0 0 6 0l4-4a4 4 0 0 0-6-6l-2 2m2 6a4 4 0 0 0-6 0l-4 4a4 4 0 0 0 6 6l2-2',
  check:'m4 12 5 5 11-11',bolt:'m14 2-11 12h8l-1 8 11-12h-8Z'
};
const icon = name=>svg(`<path d="${paths[name]}"/>`);
document.querySelectorAll('[data-icon]').forEach(el=>el.outerHTML=icon(el.dataset.icon));
const esc = x=>String(x??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const logos={
  Linear:`<path fill="white" d="M3.1 9.9 A9.2 9.2 0 0 1 18.7 5.5 A9.2 9.2 0 0 1 14.1 21ZM2.8 12.1 11.9 21.2 8.4 20.5 3.5 15.6Z" transform="rotate(0 12 12)"/><path stroke="#635bdf" stroke-width="1.35" d="M2.7 8 16 21.3M4 5.4 18.6 20"/>`,
  Figma:'<path fill="#f24e1e" d="M12 2H9a3.33 3.33 0 0 0 0 6.66h3z"/><path fill="#ff7262" d="M12 2h3a3.33 3.33 0 0 1 0 6.66h-3z"/><path fill="#a259ff" d="M12 8.66H9a3.34 3.34 0 0 0 0 6.68h3z"/><circle fill="#1abcfe" cx="15.33" cy="12" r="3.33"/><path fill="#0acf83" d="M12 15.34H9a3.33 3.33 0 1 0 3 3.33z"/>',
  Vercel:'<path fill="white" d="M12 4 22 21H2Z"/>',
  Stripe:'<path fill="white" d="M17.7 3.4C16 2.6 14 2 11.6 2 7.7 2 5 4.1 5 7.6c0 5.6 8.2 5.3 8.2 7.7 0 1-.8 1.4-2.1 1.4-1.9 0-4.4-.8-6-1.8v5.2c1.9.9 4 1.5 6.3 1.5 4.2 0 7.2-2 7.2-5.9 0-6-8.3-5.4-8.3-7.8 0-.8.6-1.2 1.9-1.2 1.6 0 3.7.5 5.5 1.5Z"/>',
  Notion:'<path fill="white" stroke="#17171a" stroke-width="1.6" d="M3 4 18 3l3 3v15L6 22l-3-3ZM3 4l3 3 15-1M6 7v15M9 18h2m-1 0v-8l2-.2 5 7V9m-1 0h2"/>',
  Supabase:'<path fill="#40d394" d="M13 1 3 14h8v9l10-13h-8Z"/>',
  Dropbox:'<path fill="white" d="m6.5 3 5.5 3.5L6.5 10 1 6.5Zm11 0L23 6.5 17.5 10 12 6.5Zm-11 7 5.5 3.5L6.5 17 1 13.5Zm11 0 5.5 3.5-5.5 3.5-5.5-3.5ZM12 15l5.5 3.5L12 22l-5.5-3.5Z"/>'
};
function logo(company){
  const known=Object.hasOwn(logos,company);
  return `<span class="logo ${known?company:'generic'}">${known?svg('<g stroke="none">'+logos[company]+'</g>'):esc(company.at(0)?.toUpperCase())}</span>`;
}
function source(name){
  if(name==='LinkedIn')return '<span class="linkedin">in</span>';
  if(name==='Wellfound')return '<span class="wellfound">W<span>:</span></span>';
  return icon('link');
}
const views={inbox:'Job feed',saved:'Saved',applied:'Applied',archived:'Archived'};
let filter={view:'inbox',source:'',q:'',sort:'latest',remote:false,kind:'',threshold:0,offset:0};
let state, statusData, selected=null, sequence=0, toastTimer, typing;
const modal=$('#modal');
const neutral='Something went wrong. Please try again.';
function toast(text){
  $('#toast').textContent=text; $('#toast').hidden=false;
  clearTimeout(toastTimer); toastTimer=setTimeout(()=>$('#toast').hidden=true,3800);
}
async function api(url,body,method='POST'){
  const start=version;
  const r=await request(url,body==null?'GET':method,body==null?undefined:JSON.stringify(body),'application/json');
  const text=await r.text();
  if(start!==version)throw new Error('Account changed.');
  let data;
  try{data=JSON.parse(text)}catch{throw new Error(text.slice(0,180)||neutral)}
  if(!r.ok)throw new Error(data.error||neutral);
  if (data.user && account && !url.startsWith('auth/') && !sameUser(data.user)) return mismatch();
  return data;
}
function ago(seconds){
  const m=Math.floor((Date.now()/1000-seconds)/60);
  return m<=0?'Just now':m<60?m+'m ago':m<1440?Math.floor(m/60)+'h ago':Math.floor(m/1440)+'d ago';
}
function showStatus(data){
  statusData=data;
  const {sync,services}=data;
  $('#agentLabel').textContent=sync.running?'Syncing alerts…':sync.error?'Sync needs attention':services.mailbox?'Inbox connected':'Running locally';
  $('#agent').classList.toggle('problem',!!sync.error);
  $('#sync').disabled=sync.running;
  $('#sync span').textContent=sync.running?'Syncing…':'Sync now';
  $('button[data-action="connect"]').innerHTML=icon('plug')+(services.mailbox?'Inbox settings':'Connect inbox');
}
const refreshStatus=async()=>showStatus(await api('status'));
function renderMenu(){
  const active=filter.view;
  $('#views').innerHTML=Object.entries(views).map(([k,v])=>
    `<button data-view="${k}" class="${active===k?'active':''}">${icon(k)}${v}<span class="counter">${state.counts[k]}</span></button>`).join('');
  $('#sources').innerHTML=['LinkedIn','Wellfound'].map(s=>`<button data-source="${s}" class="${s===filter.source?'active':''}">${source(s)}${s}${s===filter.source?icon('check'):''}</button>`).join('');
  $('h1').textContent=views[active];
  document.title=views[active]+' · JobHunter';
  $('#preview').hidden=!state.preview;
  $('#total').textContent=state.total+' '+(state.total===1?'job':'jobs');
  const n=[filter.kind,filter.remote,filter.threshold,filter.source].filter(Boolean).length;
  $('#activeFilters').textContent=n||'';
  $('#reset').hidden=!(n||filter.q);
  $('#feedNote').textContent=filter.source||'';
}
function match(item){return `<span class="match ${item.fit.score<70?'low':''}">${item.fit.score}% match</span>`;}
function bookmark(item){
  const label=item.saved?'Remove from saved':'Save job';
  return `<button class="icon bookmark ${item.saved?'marked':''}" title="${label}" aria-label="${label}" data-save="${item.id}">${icon('saved')}</button>`;
}
function renderCards(){
  $('#cards').innerHTML=state.items.map(x=>`<div class="card ${x.id===selected?'selected':''}">
    <button class="selectJob" data-id="${x.id}" aria-pressed="${x.id===selected}">
     <span class="topline">${logo(x.job.company)}<span class="cardname"><strong>${esc(x.job.title)}</strong><span>${esc(x.job.company)}</span></span></span>
     <span class="meta">${[x.job.location,x.job.kind].filter(Boolean).map(esc).join(' <b>·</b> ')||'Details on listing'}</span>
     <span class="cardfoot">${match(x)}<span class="via">${source(x.source)}${x.source}</span><b>·</b>${ago(x.added)}</span>
    </button>${bookmark(x)}</div>`).join('')||
    `<div class="empty">${icon('search')}<strong>No jobs here yet</strong><p>${!$('#reset').hidden?'Try changing your filters.':filter.view==='inbox'?'Connect an alert inbox or add a job to start.':'Jobs you move here will appear in this list.'}</p><button class="btn" data-action="${!$('#reset').hidden?'reset':filter.view==='inbox'?'connect':'feed'}">${!$('#reset').hidden?'Clear filters':filter.view==='inbox'?'Connect inbox':'Back to feed'}</button></div>`;
  if(state.total>40)$('#cards').insertAdjacentHTML('beforeend',`<div class="pager"><button class="btn" data-action="prev" ${filter.offset?'':'disabled'}>Previous</button>${filter.offset+1}–${filter.offset+state.items.length}<button class="btn" data-action="next" ${filter.offset+40>=state.total?'disabled':''}>Next</button></div>`);
}
function current(){return state.items.find(x=>x.id===selected);}
function renderDetail(){
  const x=current(), el=$('#detail');
  if(!x){
    document.body.classList.remove('showDetail');
    el.innerHTML=`<div class="empty">${icon('case')}<strong>No job selected</strong><p>Select a listing to see the details.</p></div>`;return;
  }
  const j=x.job, applied=x.state==='applied', archived=x.state==='archived';
  const info=[['pin',j.location],['case',j.kind],['wallet',j.salary]].filter(([,v])=>v);
  const [intro,...bullets]=j.description.split(/\n+•\s/);
  const linkText=state.preview?'Explore on '+x.source:x.source==='Manual'?'Open application':'Apply on '+x.source;
  el.innerHTML=`
    <div class="detailhead"><button class="mobileBack" data-action="back">${icon('back')}Back to list</button>
      <span class="via">${source(x.source)}${x.source}</span><b>·</b>${ago(x.added)}
      <div class="tools">${bookmark(x)}<button class="icon" data-action="archive" aria-label="${archived?'Restore job':'Archive job'}" title="${archived?'Restore job':'Archive job'}">${icon(archived?'back':'archived')}</button></div>
    </div>
    <div class="role">${logo(j.company)}<div><h2>${esc(j.title)}</h2><span>${esc(j.company)}</span></div></div>
    <div class="facts">${info.map(([k,v])=>`<span>${icon(k)}${esc(v)}</span>`).join('')}</div>
    <div class="actionrow">
      <a href="${esc(j.url)}" class="btn primary" target="_blank" rel="noopener noreferrer">${linkText}${icon('upRight')}</a>
      <button class="btn" data-action="${archived?'archive':'apply'}">${icon(archived?'back':'applied')}${archived?'Restore job':applied?'Undo applied':'Mark applied'}</button>
    </div>
    <div class="fit">
      <div class="fithead">${icon('stars')}Match insights${match(x)}</div>
      <p>${esc(x.fit.reason)}</p>
      ${x.fit.skills.length?`<div class="tags">${x.fit.skills.map(s=>`<span>${esc(s)}</span>`).join('')}</div>`:''}
    </div>
    <h4>About the role</h4>
    <p class="description">${esc(intro)||'This alert includes limited details. Open the original posting to check requirements, availability and compensation.'}</p>
    ${bullets.length?`<h4>What you’ll do</h4><ul>${bullets.map(s=>`<li>${esc(s)}</li>`).join('')}</ul>`:''}
    ${x.note?`<h4>Application tip · ${esc(x.provider)}</h4><p>${esc(x.note)}</p>`:''}
    ${state.preview?'<p class="disclaimer">Sample listing for preview. The link opens a job search.</p>':''}
  `;
}
async function refresh(reset=false){
  if(reset){selected=null;filter.offset=0;}
  const request=++sequence;
  const data=await api('jobs?'+new URLSearchParams(filter));
  if(request!==sequence)return;
  if(!data.items.length && filter.offset>0){filter.offset-=40;return refresh();}
  const same=state && JSON.stringify(data)===JSON.stringify(state);
  state=data;
  if(!current())selected=state.items[0]?.id??null;
  renderMenu();
  if(!same||reset){renderCards();renderDetail();}
  if(reset){$('#cards').scrollTop=0;$('#detail').scrollTop=0;}
}

function showDialog(title,body,submit,save){
  modal.innerHTML=`<form>
    <div class="dialoghead"><h2 id="modalTitle">${title}</h2><button type="button" data-action="close" aria-label="Close" class="icon">${icon('close')}</button></div>
    ${body}<div class="error" role="alert"></div>
    <div class="dialogfoot"><button type="button" data-action="close" class="btn">${submit?'Cancel':'Close'}</button>
    ${submit?`<button type="submit" class="btn primary">${submit}</button>`:''}</div>
  </form>`;
  modal.querySelector('form').onsubmit=async e=>{
    e.preventDefault();
    if(!save)return;
    const fields=Object.fromEntries(new FormData(e.target));
    const button=e.target.querySelector('[type=submit]');
    button.disabled=true;
    try{await save(fields);modal.close();}
    catch(err){modal.querySelector('.error').textContent=err.message;}
    finally{button.disabled=false;}
  };
  if(!modal.open)modal.showModal();
}
const field=(key,label,placeholder='',value='',attrs='')=>`<label>${label}<input name="${key}" value="${esc(value)}" placeholder="${esc(placeholder)}" ${attrs}></label>`;
const select=(key,label,choices,current)=>`<label>${label}<select name="${key}">${Object.entries(choices).map(([value,name])=>`<option value="${esc(value)}" ${value==current?'selected':''}>${esc(name)}</option>`).join('')}</select></label>`;
const toggle=(key,text,enabled)=>`<label class="toggle"><input type="checkbox" name="${key}" ${enabled?'checked':''}>${text}</label>`;
const types={'Full-time':'Full-time','Part-time':'Part-time','Internship':'Internship','Contract':'Contract'};
function clearFilters(){
  Object.assign(filter,{source:'',q:'',remote:false,kind:'',threshold:0});
  $('#search').value='';
}
function filters(){
  showDialog('Filter jobs',
    select('source','Source',{'':'All sources',LinkedIn:'LinkedIn',Wellfound:'Wellfound',Manual:'Manual'},filter.source)+
    select('kind','Job type',{'':'All types',...types},filter.kind)+
    field('threshold','Minimum match (%)','',filter.threshold,'type="number" min="0" max="100"')+
    toggle('remote','Remote jobs only',filter.remote)+
    '<button type="button" class="textlink" data-action="reset">Clear all filters</button>','Show jobs',
    async data=>{Object.assign(filter,data,{threshold:Number(data.threshold),remote:!!data.remote});await refresh(true);});
}
function addJob(){
  const warning=state.preview?'Saving your first job will hide the samples. ':'';
  showDialog('Add job',`<p>${warning}New matches can trigger your configured alerts.</p>`+
    field('url','Job URL','https://…','','type="url" required maxlength="1500"')+
    field('title','Role','Backend Engineer','','required maxlength="140"')+
    field('company','Company','Company name','','required maxlength="100"')+
    `<div class="pair">${field('location','Location','City or remote')+select('kind','Job type',{'':'Unspecified',...types},'')}</div>`+
    field('salary','Salary (optional)','Annual or monthly range')+
    '<label>Description (optional)<textarea name="description" rows="4" maxlength="6000" placeholder="Paste the role, requirements and benefits"></textarea></label>',
    'Add job',async data=>{
      const result=await api('jobs',data);
      if(result.duplicate)throw new Error('This job is already in your workspace.');
      clearFilters();filter.view='inbox';filter.sort='latest';$('#sort').value='latest';
      await refresh(true);toast('Job added');
    });
}
function email(){
  showDialog('Import email',`
    <p>Download a LinkedIn or Wellfound job alert as an original email file. You can review the listings before adding them. The server discards the raw email.</p>
    <label>Alert email (.eml, up to 2 MB)<input name="email" type="file" accept=".eml,message/rfc822" required></label>
    <div id="found"></div>`,'Import selected',async fields=>{
      const selected=Object.keys(fields).filter(k=>k.startsWith('listing-'));
      if(!selected.length)throw new Error('Choose at least one job.');
      let count=0;
      for(const k of selected){
        const result=await api('jobs',list[Number(k.slice(8))]);
        if(!result.duplicate)count++;
      }
      clearFilters(); filter.view='inbox';filter.sort='latest';$('#sort').value='latest';
      await refresh(true);toast(count+' imported · '+(selected.length-count)+' already in your workspace');
    });
  let list=[];
  const input=modal.querySelector('input'),submit=modal.querySelector('[type=submit]'),found=$('#found');
  submit.disabled=true;
  input.onchange=async()=>{
    const file=input.files[0];
    submit.disabled=true; found.textContent='';modal.querySelector('.error').textContent='';
    if(!file)return;
    if(file.size>2000000){found.textContent='Choose a file under 2 MB.';return;}
    try{
      const r=await request('email/preview','POST',file,'message/rfc822');
      if(file!==input.files[0])return;
      if(!r.ok)throw new Error('Could not parse this file.');
      list=(await r.json()).jobs;
      if(!list.length){found.textContent='No direct job links found. Try an original alert or add the job manually.';return;}
      found.innerHTML='<p>Confirm the titles and companies. Importing may trigger configured alerts and model calls.</p>'+
        list.map((j,i)=>toggle('listing-'+i,esc(j.title+' · '+j.company+' · '+j.location),true)).join('');
      submit.disabled=false;
    }catch(err){found.textContent=err.message;}
  };
}
function preferences(notifications){
  const {preferences:p,services:s}=statusData;
  const connected=k=>s[k]?'configured':'setup required';
  const note=notifications?`
    <p>Only new jobs at or above this score trigger alerts. Samples never send messages.</p>
    ${field('minimum','Minimum match (%)','',p.minimum,'type="number" min="0" max="100" required')}
    ${toggle('telegram','Telegram bot · '+connected('telegram'),p.telegram)}
    ${toggle('whatsapp','WhatsApp · '+connected('whatsapp'),p.whatsapp)}
    <p>Set the bot token and chat ID or WhatsApp Cloud credentials in <code>.env</code>, then restart. WhatsApp uses free-form replies during an open 24-hour service window. Paid templates are disabled.</p>
    <button type="button" data-action="agent" class="textlink">View delivery activity</button>
  `:`
    <p>Use commas to separate terms. A blank field removes that category from scoring.</p>
    ${['roles','skills','locations'].map((key,i)=>`<label>${['Job titles','Skills','Locations'][i]}<textarea name="${key}" maxlength="500" rows="3">${esc(p[key])}</textarea></label>`).join('')}
    <p>Title matches count for 50 points, location for 20 and skills for 30. Changes rescore existing jobs without sending new alerts.</p>`;
  showDialog(notifications?'Notifications':'Preferences',note,'Save changes',async data=>{
    const next=notifications?{...p,minimum:Number(data.minimum),telegram:!!data.telegram,whatsapp:!!data.whatsapp}:{...p,...data};
    statusData.preferences=await api('preferences',next,'PUT');
    await refresh(true);toast('Changes saved');
  });
}
function agent(){
  const {services:s,sync,tasks}=statusData;
  const activity=tasks.map(t=>`<p><strong>${esc(t.channel)} · ${t.count} ${esc(t.status)}</strong>${t.problem?'<br>'+esc(t.problem):''}</p>`).join('');
  showDialog('Local agent',`
    <h4>Inbox</h4><p>${!s.mailbox?'Inbox setup required.':sync.running?'Sync in progress…':esc(sync.error)||(sync.time?`Checked ${ago(sync.time)} · ${sync.scanned} emails · ${sync.added} new jobs · ${sync.unmatched} without a match`:'Waiting for first sync.')}</p>
    <button class="textlink" data-action="connect" type="button">Inbox setup</button>
    <h4>Application tips</h4><p>${s.models.length?esc(s.models.join(' → ')):'No models configured. Local keyword scoring is active.'}</p>
    <h4>Activity</h4>${activity||'<p>No alerts or model requests yet.</p>'}
    <p>Accepted means the service acknowledged the request. Final message delivery is unconfirmed.</p>`);
}
function connect(){
  showDialog('Connect your inbox',`
    <p>JobHunter reads saved-search emails from your own accounts. You keep your LinkedIn and Wellfound sign-ins private.</p>
    <ol><li>Turn on email alerts for searches on <a target="_blank" rel="noreferrer" href="https://www.linkedin.com/help/linkedin/answer/a508396">LinkedIn</a> and <a target="_blank" rel="noreferrer" href="https://help.wellfound.com/article/782-saved-searches">Wellfound</a>.</li>
    <li>Route these alerts to an IMAP folder named <code>JobHunter</code>. A dedicated mailbox is best.</li>
    <li>Only the computer owner can enable automation. In the existing <code>.env</code>, set <code>JOBHUNTER_OWNER_ID</code> to your verified Account ID from Profile.</li>
    <li>Set <code>IMAP_USER</code> and <code>IMAP_PASSWORD</code> with an app password. Change <code>IMAP_HOST</code> for providers other than Gmail.</li>
    <li>Restart JobHunter. It checks up to 30 emails every ${statusData.services.interval_minutes||15} minutes by default while running.</li></ol>
    <p>See README.md for setup steps and examples.</p>`);
}
async function sync(){
  if(!statusData.services.mailbox)return connect();
  await api('sync',{});toast('Checking your alert inbox…');
  $('#sync').disabled=true;
  for(let i=0;i<60;i++){
    await new Promise(resolve=>setTimeout(resolve,1500));
    await refreshStatus();
    if(!statusData.sync.running){
      toast(statusData.sync.error||`Inbox checked · ${statusData.sync.added||0} jobs added`);
      await refresh();break;
    }
  }
}
function preview(){
  showDialog('Sample data','<p>These fictional examples demonstrate how a feed looks. They never trigger notifications or model calls. Add a job, import an alert or hide the examples to start using the live feed.</p>','Hide samples',async()=>{
    await api('preview/exit',{});clearFilters();filter.view='inbox';await refresh(true);
  });
}
async function change(id,fields){
  await api('jobs/'+id,fields,'PATCH');
  await refresh();
  if(fields.state){document.body.classList.remove('showDetail');$('#detail').scrollTop=0;}
  toast(fields.state?{inbox:'Returned to feed',archived:'Job archived',applied:'Marked as applied'}[fields.state]:fields.saved?'Job saved':'Removed from saved');
}
document.addEventListener('click',async e=>{
  const button=e.target.closest('button');
  if(!button)return;
  const {action,id,view,source,save}=button.dataset;
  if(action==='menu'){document.body.classList.toggle('menuOpen');return;}
  document.body.classList.remove('menuOpen');
  try{
    if(view||source||action==='feed'){
      const src=source===filter.source?'':source||'';
      clearFilters();filter.view=view||'inbox';filter.source=src;
      document.body.classList.remove('showDetail');await refresh(true);return;
    }
    if(id){
      selected=Number(id);renderCards();renderDetail();$('#detail').scrollTop=0;
      document.body.classList.add('showDetail');return;
    }
    if(save){await change(save,{saved:!state.items.find(j=>j.id===Number(save)).saved});return;}
    const actions={
      filters,add:addJob,preview,sync,agent,connect,email,profile:()=>openProfile(false),logout,
      close:()=>modal.close(),
      preferences:()=>preferences(false),notifications:()=>preferences(true),
      back:()=>document.body.classList.remove('showDetail'),
      apply:()=>change(selected,{state:current().state==='applied'?'inbox':'applied'}),
      archive:()=>change(selected,{state:current().state==='archived'?'inbox':'archived'}),
      reset:()=>{modal.close();clearFilters();return refresh(true);},
      next:()=>{filter.offset+=40;$('#cards').scrollTop=0;return refresh();},
      prev:()=>{filter.offset-=40;$('#cards').scrollTop=0;return refresh();}
    };
    if(action)await actions[action]();
  }catch(err){toast(err.message);}
});
$('#search').oninput=e=>{
  filter.q=e.target.value;clearTimeout(typing);
  typing=setTimeout(()=>refresh(true).catch(e=>toast(e.message)),200);
};
$('#sort').onchange=e=>{filter.sort=e.target.value;refresh(true).catch(e=>toast(e.message));};
document.addEventListener('keydown',e=>{
  if(modal.open||document.body.classList.contains('locked'))return;
  if(e.key==='Escape')document.body.classList.remove('menuOpen','showDetail');
  if(e.key==='/'&&document.activeElement!==$('#search')){e.preventDefault();$('#search').focus();}
});
async function load(){
  try{await Promise.all([refreshStatus(),refresh()]);}
  catch(err){$('#agentLabel').textContent='Offline · retrying';$('#agent').classList.add('problem');toast(err.message);}
}
setInterval(()=>{if(account&&!document.hidden&&!modal.open&&!document.body.classList.contains('locked'))load();},30000);
