"use strict";
const $ = id => document.getElementById(id);
const paths = {
  moon:'M20 14A9 9 0 0 1 10 3a9 9 0 1 0 10 11Z',
  sun:'M12 2v2m0 16v2M2 12h2m16 0h2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42M4.93 19.07l1.42-1.42m11.3-11.3 1.42-1.42M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0',
  help:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9.3 9a2.8 2.8 0 1 1 4.25 2.45C12.2 12.22 12 12.5 12 14m0 3h.01',
  lock:'M6 10h12a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2Zm1 0V7a5 5 0 1 1 10 0v3m-5 5v2',
  folder:'M4 5h5l2.5 2.5H20a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Zm-1.5 6H21',
  filePlus:'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8ZM14 2v6h6M9 15h6m-3-3v6',
  document:'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8ZM14 2v6h6M8 13h8m-8 4h6',
  right:'m9 6 6 6-6 6',
  clipboard:'M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3M9 2h6v5H9ZM9 12h6m-6 4h5',
  book:'M12 6C9 4 5 4 2 5v14c3-1 7-1 10 1 3-2 7-2 10-1V5c-3-1-7-1-10 1Zm0 0v14',
  trash:'M3 6h18M9 6V3h6v3m-9 0 1 15h10l1-15m-8 4v7m4-7v7',
  plus:'M12 5v14M5 12h14', close:'M6 6l12 12M6 18 18 6',
  undo:'M3 11a9 9 0 1 1 2.3 7M3 4v7h7',
  eye:'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Zm13 0a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  code:'M7 6l-5 6 5 6m10-12 5 6-5 6M14 4l-4 16',
  save:'M12 3v12m-5-5 5 5 5-5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4',
  copy:'M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2ZM15 5V4a1 1 0 0 0-1-1H5a2 2 0 0 0-2 2v9a1 1 0 0 0 1 1h1',
  stack:'m12 3 10 5-10 5L2 8Zm-10 9 10 5 10-5M2 16l10 5 10-5',
  more:'M5 12h.2M12 12h.2M19 12h.2',
};
function icon(name) {
  const box=document.createElement("i");
  box.dataset.icon=name;
  box.setAttribute("aria-hidden","true");
  box.innerHTML='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="'+
      (name==='more'?3.4:1.75)+'" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[name]+'"/></svg>';
  return box;
}
document.querySelectorAll("i[data-icon]").forEach(node=>node.replaceWith(icon(node.dataset.icon)));

const files=new Map();
let selected=null, showingCode=false, loaded=null, toastTimer;
const send=(cmd,params={})=>window.ipc.postMessage(JSON.stringify({cmd,...params}));
function toast(text){
  clearTimeout(toastTimer);
  $("message").textContent=text;
  $("message").hidden=false;
  toastTimer=setTimeout(()=>$("message").hidden=true,4200);
}
function formatSize(bytes) {
  return bytes<1024 ? bytes+" Б" : bytes<1048576 ? Math.ceil(bytes/1024)+" КБ" :
    (bytes/1048576).toLocaleString('ru-RU',{maximumFractionDigits:1})+" МБ";
}
function formatColor(ext){
  if(ext==="pdf")return "red";
  if(["docx","html","htm","odt","md","markdown","txt"].includes(ext))return "blue";
  if(["xlsx","xlsm","xlsb","xls","ods","csv","tsv"].includes(ext))return "green";
  return "orange";
}
const stage={queued:"В очереди",working:"Обработка…",error:"Ошибка",ready:"Готово"};
const status=f=>f.saved?"Сохранено":f.edited?"Изменён":stage[f.status];
function makeRow(f){
  const row=document.createElement('div');
  row.className='file';
  const select=document.createElement("button");
  select.className="fileEntry";
  select.title=f.source||f.name;
  select.innerHTML='<span class="format" aria-hidden="true"></span><span><span class="filename"></span><small></small></span>';
  select.querySelector(".format").dataset.color=formatColor(f.ext);
  select.querySelector(".format").textContent=f.ext.slice(0,5)||"Файл";
  select.querySelector(".filename").textContent=f.name;
  select.onclick=()=>{
    if(selected===f.id)return;
    selected=f.id;
    loaded=null;
    showTabs(false);
    sync();
    send("select",{id:f.id});
  };
  const remove=document.createElement("button");
  remove.className="icon";remove.title="Убрать из списка";
  remove.setAttribute('aria-label','Убрать '+f.name);
  remove.append(icon("close"));
  remove.onclick=()=>send("remove",{id:f.id});
  row.append(select,remove);
  $("files").append(row);
  return row;
}
function sync(){
  const all=Array.from(files.values());
  const current=files.get(selected);
  document.body.classList.toggle("hasFiles",all.length>0);
  $("welcome").hidden=all.length>0;
  $("work").hidden=!all.length;
  $("count").textContent=all.length;
  let ready=0, failed=0,saved=0;
  for(const f of all){
    if(f.status==="ready")ready++;
    if(f.status==="error")failed++;
    if(f.saved)saved++;
    f.row.classList.toggle("active",f.id===selected);
    f.row.querySelector(".fileEntry").setAttribute("aria-pressed",f.id===selected);
    const sub=f.row.querySelector("small");
    sub.className=f.status==="error"?"error":f.status==="ready"?"ok":"";
    sub.textContent=formatSize(f.size)+" · "+status(f);
  }
  $("bar").style.width=(all.length ? (ready+failed)*100/all.length : 0)+"%";
  $("summary").textContent="Готово "+ready+" из "+all.length+(failed?" · Ошибок: "+failed:"")+(saved?" · Сохранено: "+saved:"");
  $("saveAll").disabled=ready<=saved||ready+failed!==all.length;
  if(!current)return;
  $("docName").textContent=current.name;
  $("docName").title=current.source||current.name;
  $("docInfo").title=current.saved||current.source||"";
  $("docInfo").textContent=current.saved || formatSize(current.size)+" · "+
      (current.chars!==undefined ? current.chars.toLocaleString("ru-RU")+" зн." : status(current))+
      (current.edited?" · Есть правки":"");
  $("reveal").hidden=!current.saved;
  const display=current.status==="ready"&&loaded===current.id;
  $("views").hidden=$("tools").hidden=!display;
  $("placeholder").hidden=display;
  $("waiting").textContent=current.status==="error"?"Не удалось прочитать файл":current.status==="queued"?"В очереди":"Обработка документа…";
  $("details").textContent=current.message||"Можно добавлять другие файлы.";
}
function showTabs(code){
  showingCode=code;
  $("render").hidden=code;
  $("editor").hidden=!code;
  $("view").setAttribute("aria-pressed",!code);
  $("code").setAttribute("aria-pressed",code);
}
function closeDialogs(){document.querySelectorAll("dialog[open]").forEach(d=>d.close());}
function act(action){
  const id=selected;
  switch(action){
    case 'help': case 'paste':
      closeDialogs();
      $(action).showModal();
      if(action==="paste")$("pasted").focus();
      break;
    case 'close':closeDialogs();break;
    case 'insert':
      if($("pasted").value.trim()){
        send("text",{body:$("pasted").value});
        $("pasted").value="";$("insert").disabled=true;
        closeDialogs();
      }
      break;
    case 'theme':send('theme',{dark:!document.documentElement.classList.contains("dark")});break;
    case 'view':
      showTabs(false);
      if(id!==null)send("select",{id});
      break;
    case 'code':showTabs(true);$("editor").focus();break;
    case 'save':case 'saveAs':
      if(id!==null&&loaded===id)send('save',{id,ask:action==="saveAs"});
      break;
    case 'copy':case 'reveal':if(id!==null)send(action,{id});break;
    case 'example':closeDialogs();send('example');break;
    case 'saveAll':case 'clear':case 'pickFiles':case 'pickFolder':case 'pickOutput':case 'resetOutput':
      send(action);break;
  }
}
document.addEventListener("click",event=>{
  const button=event.target.closest('button[data-action]');
  if(button&&!button.disabled)act(button.dataset.action);
});
$("drop").addEventListener("click",event=>{if(!event.target.closest('button'))act('pickFiles');});
$("pasted").addEventListener("input",()=>$("insert").disabled=!$("pasted").value.trim());
$("editor").addEventListener("input",()=>{
  if(loaded!==selected)return;
  const f=files.get(selected);
  if(!f)return;
  f.chars=Array.from($("editor").value).length;
  send("edit",{id:selected,body:$("editor").value});
});
$("meta").addEventListener("change",()=>send("metadata",{enabled:$("meta").checked}));
document.addEventListener("keydown",event=>{
  if(document.querySelector('dialog[open]'))return;
  if(event.key==="F1"){event.preventDefault();act("help");}
  if(!event.ctrlKey||event.altKey)return;
  if(event.code==="KeyO"){event.preventDefault();act("pickFiles");}
  if(event.code==="KeyS"){event.preventDefault();act(event.shiftKey?"saveAs":"save");}
  if(event.code==="KeyV"&&!event.target.closest("textarea,input")){
    act("paste");
  }
});
window.listok=message=>{
  const {id}=message;
  const current=files.get(id);
  switch(message.event){
    case "settings":{
      document.documentElement.classList.toggle("dark",message.dark);
      const label=message.dark?"Включить светлую тему":"Включить тёмную тему";
      $("theme").replaceChildren(icon(message.dark?"sun":"moon"));
      $("theme").title=label;
      $("theme").setAttribute("aria-label",label);
      $("meta").checked=message.metadata;
      $("folder").textContent=message.folder||"Рядом с исходными файлами";
      $("folder").title=$("folder").textContent;
      $("reset").hidden=!message.folder;
      $("support").textContent=message.formats.map(s=>"."+s).join("  ");
      $("version").textContent="Листок "+message.version;
      requestAnimationFrame(()=>requestAnimationFrame(()=>{
        const area=document.querySelector(document.body.classList.contains("hasFiles")?"#work":"#drop");
        if(area.clientWidth>100 && area.clientHeight>70 && $("version").textContent)send("painted");
      }));
      return;
    }
    case "hover":$("hover").hidden=!message.value;return;
    case "toast":toast(message.text);return;
    case "add":{
      closeDialogs();
      const f={...message,status:"queued"};
      f.row=makeRow(f);
      files.set(id,f);
      loaded=null;selected=id;showTabs(false);
      sync();
      f.row.scrollIntoView({block:"nearest"});
      return;
    }
    case "state":
      if(current){current.status=message.status;current.message=message.message;}
      break;
    case "preview":{
      if(selected!==id||!current)return;
      const changed=loaded!==id;
      current.chars=message.chars;
      loaded=id;
      // HTML формирует Rust из ограниченного набора элементов Markdown.
      $("render").innerHTML=message.html;
      $("editor").value=message.body;
      $("editor").readOnly=message.partial;
      if(changed){$("render").scrollTop=0;$("editor").scrollTop=0;}
      const notices=[...message.notices];
      if(message.partial)notices.unshift("Показано только начало. Сохранение и копирование доступны для всего текста. Правка отключена.");
      $("notes").textContent=notices.join(" ");
      $("notes").hidden=!notices.length;
      showTabs(showingCode);break;
    }
    case "edited":if(current){current.saved=null;current.edited=true;}break;
    case "unsaved":files.forEach(f=>f.saved=null);break;
    case "saved":if(current){current.saved=message.path;current.edited=false;}break;
    case "removed":
      if(current)current.row.remove();
      files.delete(id);
      if(selected!==message.selected){loaded=null;showTabs(false);}
      selected=message.selected;
      break;
    case "clear":
      files.clear();selected=null;loaded=null;
      $("files").replaceChildren();$("render").replaceChildren();$("editor").value="";
      break;
  }
  sync();
};
send("ready");
