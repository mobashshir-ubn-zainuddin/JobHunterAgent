'use strict';
let account=null, version=0;
const gate=$('#gate');
const changes=typeof BroadcastChannel==='undefined'?null:new BroadcastChannel('jh-auth');
const sameUser=u=>!!account && u.id===account.id && u.email===account.email;
const appBrand=$('.brand').outerHTML;
const picture=`<section class="welcome">
  <div class="scene" aria-hidden="true">
    <svg viewBox="0 0 500 340" fill="none">
      <defs>
        <linearGradient id="fold" x1=".4" x2=".8" y2="1"><stop stop-color="#fdfdff"/><stop offset="1" stop-color="#c8c5ff"/></linearGradient>
        <linearGradient id="wing" x2=".6" y2="1"><stop stop-color="#fff"/><stop offset="1" stop-color="#f1f1ff"/></linearGradient>
      </defs>
      <circle cx="259" cy="164" r="150" fill="#fff" opacity=".07"/>
      <circle cx="259" cy="164" r="126" stroke="white" opacity=".2"/>
      <path d="M10 269C35 193 213 201 144 288C105 337 59 263 158 239Q194 230 242 190" stroke="#ded9ff" stroke-width="2.6" stroke-linecap="round" stroke-dasharray="5 9"/>
      <path fill="url(#wing)" d="m114 128 285-81-177 120Z"/>
      <path fill="#a29df4" d="M222 167 399 47 250 192 208 242Z"/>
      <path fill="#7b73d6" d="M208 242 250 192 295 209Z"/>
      <path fill="url(#fold)" d="M239 184 399 47l-69 209Z"/>
      <path stroke="white" stroke-width="2" d="m239 184 91 72 69-209"/>
      <path fill="#fff" d="M126 56q1 15 16 16-15 1-16 16-1-15-16-16 15-1 16-16ZM394 191q1 17 17 18-16 1-17 18-1-17-17-18 16-1 17-18ZM288 295q1 9 10 10-9 1-10 10-1-9-10-10 9-1 10-10Z"/>
      <g fill="#fff" opacity=".65"><circle cx="75" cy="170" r="4"/><circle cx="424" cy="146" r="3"/><circle cx="201" cy="40" r="3"/></g>
    </svg>
  </div>
  <h2>Your job search,<br>in one place.</h2>
  <p>Collect job alerts, see what matches and keep track of every application.</p>
</section>`;
function lock(){
  version++;sequence++;clearTimeout(typing);clearTimeout(toastTimer);
  account=null;state=null;statusData=null;selected=null;
  document.body.className='locked';modal.close();modal.replaceChildren();
  for(const s of ['#toast','#views','#sources','#detail','#cards','#total','.avatar','.user strong','#feedNote'])$(s).replaceChildren();
  $('#toast').hidden=true;$('#sort').value='latest';clearFilters();
  filter.view='inbox';filter.sort='latest';filter.offset=0;
  document.title='JobHunter · Sign in';
}
function resetTab(){
  lock();gate.replaceChildren();location.reload();
}
if(changes)changes.onmessage=resetTab;
window.addEventListener('pageshow',e=>{if(e.persisted)resetTab();});
window.addEventListener('pagehide',()=>{document.body.classList.add('locked');gate.replaceChildren();});
async function request(url,method='GET',body,type){
  const start=version;
  const headers={'X-JobHunter':'1'};
  if(type)headers['Content-Type']=type;
  if(account)headers['X-JobHunter-Account']=account.id;
  const r=await fetch('/api/'+url,{method,body,headers,cache:'no-store',credentials:'same-origin'});
  if(start!==version)throw new Error('Account changed.');
  if(!url.startsWith('auth/')){
    if(r.status===401){lock();credentials(false,'Your session ended. Sign in again.');throw new Error('Session ended.');}
    if(r.ok && r.headers.get('x-jobhunter-account')!==account?.id)return mismatch();
  }
  return r;
}
async function logout(){
  lock();gate.innerHTML='<p class="waiting">Signing out…</p>';
  try{
    const r=await request('auth/logout','POST','{}','application/json');
    if(!r.ok)throw new Error();
    changes?.postMessage('logout');credentials(false,'Signed out.');
  }catch{page('Sign-out interrupted','Reconnect and try again to end the session.','', 'Retry sign out',logout);}
}
async function mismatch(){
  await logout();
  throw new Error('Unable to confirm the account identity. Please sign in again.');
}
function page(title,subtitle,content,submit,handler,foot='',wide=false){
  document.body.className='locked';modal.close();document.title=title+' · JobHunter';
  gate.className=wide?'wide':'';
  gate.innerHTML=`<section class="entry">${appBrand}<form method="post" class="accountForm">
    <h1>${title}</h1><p>${subtitle}</p>${content}
    <div class="error" role="alert"></div>
    <button class="btn primary continue" type="submit">${submit} ${icon('upRight')}</button>
    ${foot}
  </form></section>${wide?'':picture}`;
  gate.scrollTop=0;
  const form=gate.querySelector('form');
  form.onsubmit=async e=>{
    e.preventDefault();
    const submit=form.querySelector('.continue');
    const warn=form.querySelector('.error');
    submit.disabled=true;warn.textContent='';
    try{await handler(Object.fromEntries(new FormData(form)));}
    catch(err){warn.textContent=err.message||neutral;}
    finally{submit.disabled=false;}
  };
}
function link(label,id){return `<button type="button" class="textlink" id="${id}">${label}</button>`;}
function credentials(create=false,message='',initial=''){
  const mode=create?'Create account':'Sign in';
  page(create?'Create your account':'Welcome back',create?'Verify your Gmail address, then personalize your job feed.':'Sign in to your JobHunter workspace.',
    (message?`<p class="notice">${esc(message)}</p>`:'')+
    field('email','Gmail address','you@gmail.com',initial,'type="email" autocomplete="username" required')+
    field('password','JobHunter password',create?'At least 10 characters':'Enter your password','','type="password" required autocomplete="'+(create?'new':'current')+'-password"')+
    (create?field('confirm','Confirm password','Enter it again','','type="password" required autocomplete="new-password"')+
        '<small>Choose a separate password for JobHunter. Never enter your Google password here.</small>':''),
    mode,async data=>{
      const email=data.email.trim().toLowerCase();
      if(!/^[a-z0-9.+_-]+@gmail\.com$/.test(email))throw new Error('Enter a valid @gmail.com address.');
      if(create && data.password!==data.confirm)throw new Error('Passwords must match.');
      const reply=await api(create?'auth/signup':'auth/login',{email,password:data.password});
      if(create)return pending(email);
      if(!reply.user || reply.user.email!==email || !reply.user.id)return mismatch();
      account=reply.user;changes?.postMessage('login');
      await startAccount();
    },
    `<div class="swap">${create?'Already registered?':'New to JobHunter?'} ${link(create?'Sign in':'Create an account','swap')}</div>`+
    (create?'':`<div class="swap secondary">${link('Resend verification email','again')}</div>`));
  $('#swap').onclick=()=>credentials(!create);
  if(!create)$('#again').onclick=()=>resendForm(gate.querySelector('[name=email]').value);
}
function resendForm(email){
  page('Resend verification','Enter the Gmail address you registered with.',
    field('email','Gmail address','you@gmail.com',email,'required type="email"'),'Send verification link',async data=>{
      await api('auth/resend',{email:data.email});pending(data.email);
    },link('Back to sign in','signin'));
  $('#signin').onclick=()=>credentials();
}
function pending(email){
  page('Check your inbox',`If your address is eligible, a confirmation link will arrive at <strong>${esc(email)}</strong>. Follow it before signing in.`,
    '<p>Check your spam folder if you don’t see it.</p>','Go to sign in',()=>credentials(false,'',email),link('Resend email','again'));
  $('#again').onclick=()=>resendForm(email);
}
function verification(hash){
  page('Verify your email','Confirm your Gmail address to complete registration.','','Verify email',async()=>{
    await api('auth/verify',{token_hash:hash});credentials(false,'Email verified. You can sign in now.');
  },link('Request another link','again'));
  $('#again').onclick=()=>resendForm('');
}
async function startAccount(){
  try{
    gate.innerHTML='<p class="waiting">Opening your workspace…</p>';
    const info=await api('profile');
    if(!sameUser(info.user)||info.profile&&info.profile.user_id!==account.id)return mismatch();
    if(!info.profile)return edit(info,true);
    await enter(info.profile);
  }catch(e){
    if(!account)return;
    page('Couldn’t load your profile',esc(e.message),'','Try again',startAccount,link('Sign out','end'));
    $('#end').onclick=logout;
  }
}
async function enter(profile){
  if(!account||profile.user_id!==account.id)return mismatch();
  $('.avatar').textContent=profile.full_name.charAt(0).toUpperCase();
  $('.user strong').textContent=profile.full_name;
  gate.replaceChildren();document.body.className='';document.title='Job feed · JobHunter';
  await load();
}
async function openProfile(first){
  const data=await api('profile');
  if(!sameUser(data.user)||data.profile&&data.profile.user_id!==account.id)return mismatch();
  edit(data,first);
}
async function fileAction(method,file){
  const start=version;
  const r=await request('resume',method,file,file?'application/octet-stream':undefined);
  if(!r.ok)throw new Error('Résumé request failed. Check the file and connection, then retry.');
  if(method==='GET'){
    const blob=await r.blob();
    if(start!==version)throw new Error('Account changed.');
    const href=URL.createObjectURL(blob),a=document.createElement('a');
    a.href=href;a.download=r.headers.get('Content-Type')==='application/pdf'?'resume.pdf':'resume.docx';
    a.click();setTimeout(()=>URL.revokeObjectURL(href),15000);
  }
}
function edit(info,first){
  const p=info.profile||{},cv=info.resume;
  const line=(k,title,placeholder,n)=>field(k,title,placeholder,p[k]||'','required maxlength="'+n+'"');
  page(first?'Tell us about yourself':'Your profile',esc(account.email),
    line('full_name','Full name','Your full name',100)+line('college','College or university','Institution name',180)+
    `<div class="pair">${line('degree','Degree','B.Tech',80)}${field('graduation_year','Graduation year','2027',p.graduation_year??'','type="number" required min="1950" max="2100"')}</div>`+
    line('branch','Branch or major','Computer Science',100)+
    `<div class="pair">${line('preferred_role','Preferred role','Backend Engineer',120)}
    ${field('experience_months','Experience (months)','0 for fresher',p.experience_months??'','type="number" min="0" max="960" required')}</div>`+
    `<label>${cv?'Replace résumé':'Upload CV or résumé'} (optional)<input name="resume" type="file" accept=".pdf,.docx"></label>
    <small>Private PDF or DOCX, up to 5 MiB. Your résumé stays out of AI prompts.</small>
    ${cv?`<div class="fileLine">Saved résumé · ${Math.ceil(Number(cv.size)/1024)} KiB ${link('Download','downloadCV')} ${link('Remove','removeCV')}</div>`:''}`,
    first?'Open my job feed':'Save profile',async data=>{
      const file=data.resume;delete data.resume;
      if(file?.size>5242880 || (file?.name && !file.size))throw new Error('Choose a nonempty file up to 5 MiB.');
      data.graduation_year=Number(data.graduation_year);data.experience_months=Number(data.experience_months);
      const result=await api('profile',data,'PUT');
      if(!sameUser(result.user)||result.profile.user_id!==account.id)return mismatch();
      if(file?.name){
        try{await fileAction('PUT',file);}
        catch{throw new Error('Profile saved. The résumé could not be saved. Choose a valid PDF or DOCX and retry, or clear the file field to continue.');}
      }
      await enter(result.profile);toast('Profile saved');
    },`<div class="profileLinks">${!first?link('Back to feed','returnFeed'):''}${link('Sign out','end')}</div>
       <small class="uid">Account ID: ${esc(account.id)}</small>`,true);
  $('#end').onclick=logout;
  if(!first)$('#returnFeed').onclick=()=>enter(p);
  if(cv){
    $('#downloadCV').onclick=()=>fileAction('GET').catch(err=>toast(err.message));
    $('#removeCV').onclick=async()=>{
      if(!confirm('Remove your saved résumé?'))return;
      try{await fileAction('DELETE');$('#gate .fileLine').remove();toast('Résumé removed');}
      catch(err){toast(err.message);}
    };
  }
}
async function boot(){
  const fragment=new URLSearchParams(location.hash.slice(1));
  if(location.hash||location.search)history.replaceState(null,'','/');
  if(fragment.has('confirm'))return verification(fragment.get('confirm'));
  if(fragment.has('error'))return credentials(false,'The verification link is invalid or expired.');
  if(fragment.has('access_token'))return credentials(false,'Confirmation received. Sign in to continue.');
  try{
    const r=await request('auth/session');
    if(r.status===401)return credentials();
    if(!r.ok)throw new Error();
    const data=await r.json();
    if(!data.user?.id || data.user.id!==r.headers.get('x-jobhunter-account'))return mismatch();
    account=data.user;await startAccount();
  }catch{credentials(false,'Could not restore your session. Check your connection and sign in again.');}
}
boot();
