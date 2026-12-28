import {el, btn, wrap, line, row, grid, card, hint, caption, labeled, selector, form, newKey, tr, setLanguage, language, translations, textContext, native, localized} from './forms.js';

const $=id=>document.getElementById(id);
const dialog=$('dialog');
let data, kind='rooms', index=0, query='', current, clean, timer;
let history=[], future=[], busy=false;
let readerLanguage='ru', manualLanguage='', trialLanguage='';
let text, device;
const preferred=$('language');
function localize() {
    setLanguage(manualLanguage||readerLanguage);
    preferred.replaceChildren(
        new Option(tr('Авто · ','Auto · ','Авто · ')+readerLanguage.toUpperCase(),''),
        new Option('Русский','ru'), new Option('English','en'), new Option('Қазақша','kk'));
    preferred.value=manualLanguage;
    preferred.disabled=false;
    preferred.ariaLabel=tr('Язык интерфейса','Interface language','Интерфейс тілі');
    preferred.title=tr('Авто следует языку FolioInk','Auto follows the language of FolioInk','Авто режимі FolioInk тіліне бағынады');
    document.querySelector('.brand small').textContent=tr('Мастерская','World Builder','Шеберхана');
    $('nav').ariaLabel=tr('Разделы','Sections','Бөлімдер');
    $('list').ariaLabel=tr('Объекты','Entries','Нысандар');
    $('info').ariaLabel=tr('Связи и проверка','Links and checks','Байланыстар мен тексеріс');
    if(data) {
        $('files').replaceChildren();
        render(true);
    }
}
preferred.onchange=()=>{
    manualLanguage=preferred.value;
    try {sessionStorage.setItem('folioink-language',manualLanguage)} catch {}
    localize();
};

// Refresh on return from the simulator. Defer rebuilding the form while a
// field still has focus, so an unfinished edit or a trial cannot be lost.
function applyReaderLanguage() {
    if(!manualLanguage && readerLanguage!==language && !busy && !dialog.open &&
        !document.activeElement?.matches('textarea,input,select')) localize();
}
addEventListener('focus',async()=>{
    if(!data)return;
    try {
        readerLanguage=(await rpc('language')).language;
        applyReaderLanguage();
    } catch {} // An older running workshop may not offer a language yet.
});
dialog.addEventListener('close',applyReaderLanguage);
document.addEventListener('focusout',()=>setTimeout(applyReaderLanguage,0));

const sections=()=>[
    [tr('Кампания','Campaign','Науқан')],['book',tr('Паспорт','Overview','Жоба туралы'),'book'],['roles',tr('Роли','Roles','Рөлдер'),'person'],['rooms',tr('Локации','Locations','Мекендер'),'room'],
    ['npcs',tr('Жители','Residents','Тұрғындар'),'person'],['items',tr('Предметы','Items','Заттар'),'bag'],['enemies',tr('Противники','Enemies','Қарсыластар'),'sword'],
    ['companions',tr('Спутники','Companions','Серіктер'),'person'],[tr('Живой мир','Living world','Жанды әлем')],['decks',tr('Колоды','Decks','Топтамалар'),'deck'],
    ['rules',tr('Правила','Rules','Ережелер'),'rules'],['factions',tr('Фракции','Factions','Топтар'),'flag'],['events',tr('Хронология','Timeline','Хронология'),'clock'],
    [tr('Повествование','Narrative','Баяндау')],['quests',tr('Задания','Quests','Тапсырмалар'),'quest'],['notes',tr('Дневник','Journal','Күнделік'),'notes'],['endings',tr('Финалы','Endings','Соңғы көріністер'),'flag'],
];
const title=k=>sections().find(v=>v[0]===k)[1];
const w=()=>data.book.world;
const hasList=k=>!['book','factions'].includes(k);
function entries(k=kind,create=false) {
    if (!hasList(k)) return [k==='book'?data.book:w().living||{}];
    const key=k==='companions'?'tactics':['rules','decks','notes'].includes(k)?'living':null;
    if (create&&key) w()[key]??={};
    const owner=k==='roles'?data.book:key?w()[key]:w();
    if(create) owner[k]??=[];
    return owner?.[k]||[];
}
const active=()=>entries()[index];
function name(o,i=index,k=kind,display=text.display) {
    if (k==='decks') return tr('Колода ','Deck ','Топтама ')+(i+1);
    if(k==='factions') return title(k);
    return display(o?.title||o?.label||o?.name||o?.text)||o?.id||tr('Без названия','Untitled','Атаусыз');
}
function identifier(o,k=kind) {
    if(k==='decks') return o.slice(0,3).map(c=>c.flags?.[0]).join(' · ');
    if(k==='rules') return ({intent:tr('Намерение','Intent','Ниет'),plan:tr('План','Plan','Жоспар'),success:tr('Успех','Success','Сәтті'),failure:tr('Провал','Failure','Сәтсіз'),chance:tr('Случай','Chance','Кездейсоқ оқиға'),voice:tr('Внутренний голос','Inner voice','Ішкі дауыс')})[o.on];
    if(k==='events') return tr('Ход ','Turn ','Жүріс ')+o.at;
    return o.id||'';
}
function fresh(k,tr=text.source) {
    const id=newKey(entries(k),k+'_'), text=tr('Напишите описание.','Write a description.','Сипаттама жазыңыз.'),room=data.book.start;
    return {
        roles:{id,label:tr('Искатель','Explorer','Іздеуші'),icon:'book',story:tr('За спиной долгая дорога.','You have travelled a long way.','Ұзақ жол жүріп келдің.'),hint:tr('Любит приключения','Enjoys adventure','Шытырманды ұнатады'),values:[3,3,3],hp:12,gold:6},
        rooms:{id,title:tr('Новое место','New location','Жаңа мекен'),text,exits:[room]},
        npcs:{id,name:tr('Незнакомец','Stranger','Бейтаныс'),text,route:[room]},
        items:{id,label:tr('Новая вещь','New item','Жаңа зат'),text,price:1},
        enemies:{id,name:tr('Разбойник','Bandit','Қарақшы'),text,room,style:'quick',hp:9,attack:2,speed:2,dc:7},
        companions:{name:tr('Попутчик','Fellow traveller','Жолаушы'),job:'guard',after:'ally',hp:8,power:2,speed:2},
        quests:{id,title:tr('Поручение','Errand','Өтініш'),text,start:'asked',done:'done'},
        endings:{id,title:tr('Новый финал','New ending','Жаңа аяқталу'),text}, events:{at:1,text},
        notes:{title:tr('Запись','Entry','Жазба'),text},rules:{on:'chance',title:tr('Случайная встреча','Chance encounter','Кездейсоқ кездесу'),text},
        decks:[{flags:['variant_'+(entries(k).length+1)],weight:1}],
    }[k];
}
function template() {
    const book={format:3,revision:1,source_language:language,id:'first-road',title:tr('Первая дорога','The First Road','Алғашқы жол'),author:tr('Автор','Author','Автор'),name:tr('Странник','Wanderer','Жиһанкез'),cover:'book',
        skills:[tr('Сила','Strength','Күш'),tr('Сноровка','Dexterity','Ептілік'),tr('Слово','Eloquence','Шешендік')],items:{},roles:[{id:'walker',label:tr('Странник','Wanderer','Жиһанкез'),icon:'boots',story:tr('Ветер подгоняет тебя в спину.','A breeze pushes you along the road.','Артыңнан жел есіп, алға итермелейді.'),hint:tr('Хорошо знает дорогу','Knows the road well','Жолды жақсы біледі'),hp:12,gold:4,values:[3,4,2]}],
        start:'home',blurb:tr('Дойти до моста прежде, чем стемнеет.','Reach the bridge before dark.','Қараңғы түспей көпірге жету.'),world:{
            limit:36,death:'lost',timeout:'lost',rooms:[
                {id:'home',title:tr('У околицы','Village edge','Ауыл шеті'),text:tr('От пустой караулки к мосту тянется тропа. В пыли виднеется след.','A trail runs from an empty guardhouse to the bridge. You notice a print in the dust.','Бос күзет үйінен көпірге соқпақ созылып жатыр. Шаңнан із көрінеді.'),rest:true,exits:['bridge'],
                    actions:[{id:'read',label:tr('Изучить след','Examine the print','Ізді зерттеу'),success:{text:tr('Свежие отпечатки подков ведут в лес.','Fresh hoofprints lead into the forest.','Тағаның жаңа іздері орманға апарады.'),flags:['noticed'],xp:1}}]},
                {id:'bridge',title:tr('Мост','Bridge','Көпір'),text:tr('С другого берега доносится стук копыт.','Hoofbeats echo from across the river.','Арғы беттен тұяқ дүбірі естіледі.'),exits:['home'],
                    actions:[{id:'finish',label:tr('Перейти мост','Cross the bridge','Көпірден өту'),success:{text:tr('Солнце уже клонится к воде.','The sun is sinking towards the water.','Күн суға қарай еңкейіп барады.'),ending:'safe'}}]}],
            endings:[{id:'safe',title:tr('На том берегу','On the far bank','Арғы бетте'),text:tr('Вдали горят окна. Ты дома.','Lights flicker in distant windows. You are home.','Алыстан терезелер жарқырайды. Үйге келдің.')},{id:'lost',title:tr('В сумерках','At dusk','Ымыртта'),text:tr('Огоньки в окнах погасли.','The lights in the windows have gone out.','Терезелердегі жарық сөнді.')}]}};
    const logo=new Uint8Array(432*164/8);
    for(let x=0;x<432;x++) for(let y=0;y<164;y++) {
        const hill=95+30*Math.sin(x/65)+10*Math.cos(x/17);
        if((y>hill&&(x+y)%4>0)||(x-287)**2+(y-47)**2<24**2) logo[y*54+(x>>3)]|=128>>(x%8);
    }
    return {book,art:{book:btoa('P4\n432 164\n'+String.fromCharCode(...logo))}};
}

function notify(text) {
    $('toast').textContent=text; $('toast').hidden=false;
    clearTimeout(timer); timer=setTimeout(()=>$('toast').hidden=true,3700);
}
function popup(title,...children) {
    dialog.className='';
    dialog.replaceChildren(row(el('h2',{},title),btn('',()=>dialog.close(),'close','flat',tr('Закрыть','Close','Жабу'))),children.flat(Infinity).filter(Boolean).length?wrap('stack',children):'');
    if(!dialog.open) dialog.showModal();
    dialog.scrollTop=0;
}
function failure(error) {
    const reason=el('div',{className:'error'},String(error.message||error));
    if(dialog.open) {
        dialog.querySelector('.error')?.remove();
        dialog.append(reason);
        reason.scrollIntoView({block:'nearest'});
    } else popup(tr('Не получилось','Something went wrong','Болмады'),reason);
}
async function loading(task) {
    if(busy)return;
    busy=true;
    document.body.classList.add('wait');
    try{await task()}catch(error){failure(error)}
    finally{busy=false;document.body.classList.remove('wait')}
}
async function rpc(op,payload={},binary=false) {
    // Older local servers can serve the new UI without restarting. Omit
    // source-only review notes from the compiled game on both platforms.
    if(payload.book?.translation_review && ['pack','check','start','publish'].includes(op)) {
        payload={...payload,book:{...payload.book}};
        delete payload.book.translation_review;
    }
    const body=payload instanceof File?payload:JSON.stringify(payload);
    const response=await fetch(op,{method:'POST',body,headers:{'X-FolioInk-Workshop':'1'}});
    if(!response.ok) throw new Error((await response.json()).error||tr('Ошибка редактора','Editor error','Өңдегіш қатесі'));
    return binary?response.blob():response.json();
}
function allowed() {return clean===current||confirm(tr('Открыть другой проект? Несохранённые правки будут потеряны.','Open another project? Unsaved changes will be lost.','Басқа жоба ашылсын ба? Сақталмаған өзгерістер жойылады.'))}
function load(project,saved=true) {
    const previous={data,index,kind,query,history,future,current,clean,text};
    try {
        data=project;
        text=textContext(data.book,{},notify);
        index=0;kind='rooms';query='';
        history=[];future=[];current=JSON.stringify(data.book);
        clean=saved?current:null;
        render();
        dialog.close();
    } catch(error) {
        ({data,index,kind,query,history,future,current,clean,text}=previous);
        if(data)render();
        throw error;
    }
}
function titleBar() {
    const dirty=clean!==current;
    const label=text.display(data.book.title);
    $('heading').replaceChildren(el('b',{},label),el('small',{},tr('FQST 3   ·   ред. ','FQST 3   ·   rev. ','FQST 3   ·   нұс. ')+data.book.revision+'   ·   '+(dirty?tr('Есть изменения','Unsaved changes','Өзгерістер бар'):tr('Исходник','Source','Түпнұсқа'))));
    document.title=(dirty?'• ':'')+label+' · FolioInk';
    // A change event may fire between mousedown and click. Keep the
    // existing controls connected so the author's first click is handled.
    if($('files').childElementCount) {
        $('files').children[0].disabled=!history.length;
        $('files').children[1].disabled=!future.length;
        return;
    }
    const back=btn('',()=>undo(false),'undo','flat',tr('Отменить','Undo','Болдырмау')),redo=btn('',()=>undo(true),'redo','flat',tr('Повторить','Redo','Қайталау'));
    back.disabled=!history.length; redo.disabled=!future.length;
    if(device) {
        $('files').replaceChildren(back,redo,...device.filesButtons());
        $('tools').replaceChildren(...device.toolsButtons());
        return;
    }
    $('files').replaceChildren(back,redo,btn(tr('Файл','File','Файл'),files,'open','flat'),btn(tr('Сохранить','Save','Сақтау'),save,'save'));
    $('tools').replaceChildren(btn(tr('Проверить','Check','Тексеру'),check,'check','flat'),btn(tr('Собрать','Build','Жинақтау'),pack,'pack'),btn(tr('Играть','Play','Ойнау'),trial,'play','primary'));
}
function changed(repaint=true) {
    const next=JSON.stringify(data.book);
    if(next!==current) {
        history.push(current);future=[];
        while(history.length>1 && (history.length>60 || history.length*current.length>16000000))history.shift();
        current=next;
        text.reindex();
    }
    if(repaint) render(true);
    else {
        titleBar(); info();
        for(const node of $('edit').querySelectorAll('.words,details'))node.refresh?.();
        updateProgress();
        if($('edit').querySelector('h1')) $('edit').querySelector('h1').textContent=name(active());
        const item=$('objects')?.querySelector('.item.active');
        if(item && active()) {
            item.title=name(active());
            item.ariaLabel=name(active());
            item.querySelector('.label').replaceChildren(name(active()),el('small',{},identifier(active())));
        }
    }
}
function undo(redo) {
    const [from,to]=redo?[future,history]:[history,future];
    if(!from.length)return;
    to.push(current);current=from.pop();data.book=JSON.parse(current);
    text=textContext(data.book,text,notify);
    index=Math.max(0,Math.min(index,entries().length-1));
    render(true);
}
function navigate(k,i=0) {
    kind=k; index=i; query='';render();
    $('list').querySelector('.active')?.scrollIntoView({block:'nearest'});
}
function files() {
    popup(tr('Файл','File','Файл'),btn(tr('Новая кампания','New campaign','Жаңа науқан'),()=>{if(allowed())load(template(),false)},'plus'),
        btn(tr('Открыть JSON или ZIP','Open JSON or ZIP','JSON не ZIP ашу'),()=>$('open').click(),'open'),
        btn(tr('Открыть «Вий. Чёрная книга»','Open Viy · The Black Book','«Вий. Қара кітап» ойынын ашу'),()=>{if(allowed())loading(async()=>load(await rpc('sample')))},'book'),
        btn(tr('Иллюстрации PBM','PBM illustrations','PBM суреттері'),artwork,'art'),btn(tr('Редактировать исходник JSON','Edit JSON source','Бастапқы JSON өңдеу'),()=>raw(data.book),'code'),
        hint(tr('Изменения остаются в этой вкладке до сохранения. Подготовьте ZIP для переноса проекта на другой компьютер.','Edits stay in this tab until you save. Download a ZIP to take your project to another computer.','Сақтағанша өзгерістер осы бетте ғана қалады. Жобаны басқа компьютерге көшіру үшін ZIP жасаңыз.')));
}

function editTranslations() {
    text.openAt=openAt;
    popup(tr('Переводы','Translations','Аудармалар'),translations(data.book,()=>changed(false),text));
    dialog.addEventListener('close',()=>render(true),{once:true});
    dialog.className='wide';
}
function download(file,ext) {
    const a=el('a',{href:URL.createObjectURL(file),download:(data.book.id||'world')+'.'+ext});
    a.click();setTimeout(()=>URL.revokeObjectURL(a.href),60000);
}
function save() {
    popup(tr('Сохранить проект','Save project','Жобаны сақтау'),btn(tr('Проект с иллюстрациями · ZIP','Project with artwork · ZIP','Суреттері бар жоба · ZIP'),()=>loading(async()=>{
        download(await rpc('save',data,true),'zip');clean=current;titleBar();dialog.close();
    }),'save','primary'),btn(tr('Только исходник · JSON','Source only · JSON','Тек түпнұсқа · JSON'),()=>{
        download(new Blob([JSON.stringify(data.book,null,2)+'\n'],{type:'application/json'}),'json');
        clean=current;titleBar();dialog.close();
    },'code'),hint(tr('Новая копия попадёт в загрузки браузера. В архиве находятся world.json и каталог art с иллюстрациями.','A copy will go to your browser downloads. The archive includes world.json and an art folder with illustrations.','Жаңа көшірме браузердің жүктемелеріне сақталады. Архивте world.json мен суреттер бар art қалтасы болады.')));
}
$('open').onchange=e=>{
    const f=e.target.files[0];e.target.value='';
    if(!f||!allowed())return;
    loading(async()=>{
        const project=await rpc('open',f);
        if(f.name.endsWith('.json')) {
            project.art={};
            const refs=new Set([project.book.cover,...project.book.world.rooms.map(r=>r.art),...project.book.world.endings.map(r=>r.art)]);
            for(const k of refs) if(k&&Object.hasOwn(data.art,k)) project.art={...project.art,[k]:data.art[k]};
        }
        load(project);
    });
};
function picture(key) {
    if(device)return device.picture(key);
    if(!key||!Object.hasOwn(data.art,key))return null;
    return renderPicture(data.art[key]);
}
function renderPicture(base64) {
    const raw=atob(base64), body=raw.length-8856;
    const canvas=el('canvas',{width:432,height:164}),cx=canvas.getContext('2d');
    cx.fillStyle='#f2eddd';cx.fillRect(0,0,432,164);cx.fillStyle='#1d3831';
    for(let i=0;i<8856;i++){
        const cell=raw.charCodeAt(i+body);
        for(let b=0;b<8;b++)if(cell&(128>>b))cx.fillRect((i%54)*8+b,Math.floor(i/54),1,1);
    }
    return canvas;
}
function artwork() {
    popup(tr('Иллюстрации','Artwork','Суреттер'),hint(tr('Монохромный P4, 432 × 164. Код иллюстрации совпадает с именем файла без .pbm.','Monochrome P4, 432 × 164. The illustration ID is the filename without .pbm.','Ақ-қара P4, 432 × 164. Сурет коды файлдың .pbm жалғауынсыз атауымен бірдей.')),
        btn(tr('Добавить или заменить','Add or replace','Қосу не ауыстыру'),()=>$('art').click(),'plus'),
        wrap('file-grid',Object.keys(data.art).map(k=>wrap('stack',picture(k),row(el('b',{},k),btn('',()=>{
            if(confirm(tr('Убрать ','Remove ','Жою: ')+k+tr(' из проекта?',' from the project?',' жобадан жойылсын ба?'))) {
                delete data.art[k];clean=null;render(true);artwork();
            }
        },'close','remove',tr('Убрать ','Remove ','Жою: ')+k))))));
}
$('art').onchange=async e=>{
    const files=Array.from(e.target.files);e.target.value='';
    try {
        const values={};
        for(const file of files) {
            if(!/^[a-z0-9_-]{1,32}\.pbm$/.test(file.name)||file.size>12288) throw Error(tr('Проверьте имя и размер ','Check the filename and size of ','Атауы мен өлшемін тексеріңіз: ')+file.name);
            const raw=String.fromCharCode(...new Uint8Array(await file.arrayBuffer()));
            if(!/^P4\s+432\s+164(?:\r\n|\s)$/.test(raw.slice(0,-8856)))throw Error(tr('Ожидается P4 размером 432 × 164','Expected a 432 × 164 P4 bitmap','Өлшемі 432 × 164 P4 қажет'));
            Object.defineProperty(values,file.name.slice(0,-4),{enumerable:true,value:btoa(raw)});
        }
        data.art={...data.art,...values};clean=null;render(true);artwork();
    }catch(error){failure(error)}
};
function raw(value) {
    const code=el('textarea',{className:'code',value:JSON.stringify(value,null,2),spellcheck:false,ariaLabel:tr('Исходник JSON','JSON source','Бастапқы JSON')});
    const locked=device&&value===data.book;
    const rule=tr('Сохраните исходные id и revision. По ним Picco находит рисунки игры.',
        'Keep the original id and revision. Picco uses them to find the game artwork.','Бастапқы id мен revision мәндерін сақтаңыз. Picco олар арқылы ойынның суреттерін табады.');
    popup(tr('Редактор JSON','JSON editor','JSON өңдегіші'),locked?hint(rule):null,code,btn(tr('Применить','Apply','Қолдану'),()=>{
        try {
            const v=JSON.parse(code.value);
            if(!v||typeof v!=='object'||Array.isArray(v)!==Array.isArray(value))throw Error(tr('Сохраните тип объекта','Keep the same object type','Нысан түрін сақтаңыз'));
            if(value===data.book && (v.format!==3||!Array.isArray(v.world?.rooms)||!Array.isArray(v.roles))) throw Error(tr('Нужен исходник FQST 3','FQST 3 source required','FQST 3 түпнұсқасы қажет'));
            if(locked&&(v.id!==value.id||v.revision!==value.revision))throw Error(rule);
            const old=current;
            try {
                if(Array.isArray(value))value.splice(0,value.length,...v);
                else {for(const k of Object.keys(value))delete value[k];Object.defineProperties(value,Object.getOwnPropertyDescriptors(v));}
                text=textContext(data.book,text,notify);
                index=Math.max(0,Math.min(index,entries().length-1));changed(true);
            } catch(error){data.book=JSON.parse(old);text=textContext(data.book,text,notify);current=old;render();throw error;}
            dialog.close();
        } catch(error){failure(error)}
    },'check','primary'));
    dialog.className='wide';
}

function issues() {
    const issues=[], book=data.book, world=w(), rooms=entries('rooms'), people=entries('npcs');
    const labels=new Set(rooms.map(r=>r.id)), items=new Set(entries('items').map(x=>x.id)), ends=new Set(entries('endings').map(x=>x.id));
    const flags=new Set(), scripts=new Set();
    const problem=(k,i,msg)=>issues.push({k,i,msg:name(entries(k)[i],i,k)+' · '+msg});
    const collect=v=>{
        if(!v||typeof v!=='object') return;
        if(Array.isArray(v.flags)) for(const f of v.flags)flags.add(f);
        if(v.flag)flags.add(v.flag);
        for(const child of Object.values(v))collect(child);
    };
    collect(world);
    for(const [k] of sections().filter(r=>r.length>1&&hasList(r[0]))) {
        const seen=new Set();
        entries(k).forEach((v,i)=>{
            if(v.id) {
                if(seen.has(v.id))problem(k,i,tr('повтор кода ','duplicate ID ','қайталанған код ')+v.id);
                seen.add(v.id);
            }
            for(const to of [...(v.exits||[]),...(v.route||[]),...(v.room?[v.room]:[])])if(!labels.has(to))problem(k,i,tr('нет места ','missing location ','мекен жоқ: ')+to);
            for(const art of [v.art,v.cover]) if(art&&!Object.hasOwn(data.art,art))problem(k,i,tr('нет ','missing ','жоқ: ')+art+'.pbm');
            for(const a of v.actions||[]) {
                if(scripts.has(a.id))problem(k,i,tr('повтор действия ','duplicate action ','әрекет қайталанады: ')+a.id);
                scripts.add(a.id);
                for(const fx of [a.success,a.failure]) {
                    if(fx?.ending&&!ends.has(fx.ending))problem(k,i,tr('нет финала ','missing ending ','аяқталуы жоқ: ')+fx.ending);
                }
                for(const dict of [a.need,a.cost,a.success?.gain,a.failure?.gain])for(const id of Object.keys(dict||{})) if(id!=='gold'&&!items.has(id))problem(k,i,tr('нет предмета ','missing item ','зат жоқ: ')+id);
            }
            for(const id of [...Object.keys(v.stock||{}),...Object.keys(v.loot||{})])if(!items.has(id))problem(k,i,tr('нет предмета ','missing item ','зат жоқ: ')+id);
            const refs=[v,v.when,...(v.actions||[]),...(v.variants||[]),...(Array.isArray(v)?v:[])];
            for(const src of refs)if(src)for(const flag of [...(src.requires||[]),...(src.unless||[])])if(!flags.has(flag))problem(k,i,tr('не объявлен флаг ','undefined flag ','жалауша белгіленбеген: ')+flag);
            if(k==='quests')for(const f of [v.start,v.done])if(!flags.has(f))problem(k,i,tr('нет флага ','missing flag ','жалауша жоқ: ')+f);
        });
    }
    if(!Object.hasOwn(data.art,book.cover))problem('book',0,tr('нужна обложка ','missing cover ','мұқаба керек: ')+book.cover+'.pbm');
    if(!labels.has(book.start))problem('book',0,tr('нет начальной локации ','missing starting location ','бастапқы мекен жоқ: ')+book.start);
    if(!ends.has(world.death)||!ends.has(world.timeout))problem('book',0,tr('проверьте финалы гибели и срока','check death and timeout endings','қаза мен уақыт шегінің аяқталуын тексеріңіз'));
    const graph=new Map(rooms.map(r=>[r.id,r.exits||[]])),seen=new Set([book.start]);
    for(const id of seen)for(const next of graph.get(id)||[])seen.add(next);
    rooms.forEach((r,i)=>{if(!seen.has(r.id))problem('rooms',i,tr('нет пути от старта','unreachable from the start','бастапқы мекеннен жол жоқ'))});
    const peopleIds=new Set(people.map(p=>p.id));
    entries('rules').forEach((r,i)=>{
        if(r.action&&!scripts.has(r.action))problem('rules',i,tr('нет действия ','missing action ','әрекет жоқ: ')+r.action);
        if(r.send?.[1]&&!labels.has(r.send[1]))problem('rules',i,tr('нет места ','missing location ','мекен жоқ: ')+r.send[1]);
        if(r.observer&&!peopleIds.has(r.observer[0]))problem('rules',i,tr('нет жителя ','missing resident ','тұрғын жоқ: ')+r.observer[0]);
    });
    return issues;
}

function stats(entries) {
    return wrap('stats',entries.map(([n,k])=>el('div',{},el('b',{},String(n)),el('small',{},k))));
}
function check() {
    if(device)return device.check();
    const found=issues();
    if(found.length) {
        popup(tr('Проверьте связи · ','Check links · ','Байланыстарды тексеріңіз · ')+found.length,found.slice(0,60).map(v=>btn(v.msg,()=>{dialog.close();navigate(v.k,v.i)},'arrow','link')));
        return;
    }
    const seed=el('input',{type:'number',min:0,max:4294967295,value:42});
    const runs=selector([[100,tr('100 партий','100 runs','100 ойын')],[1000,tr('1 000 партий','1,000 runs','1 000 ойын')]],100,()=>{},null);
    const result=wrap('stack'),message=hint(tr('Движок проверяет все страницы и иллюстрации…','The engine is checking all pages and illustrations…','Қозғалтқыш барлық беттер мен суреттерді тексеріп жатыр…'));
    const walk=btn(tr('Запустить','Run','Бастау'),()=>run(Number(runs.value)),'play','primary');
    function run(walks) {
        loading(async()=>{
            result.replaceChildren(hint(walks?tr('Идёт симуляция…','Simulation in progress…','Сынақ жүріп жатыр…'):''));
            const r=await rpc('check',{...data,seed:Number(seed.value),walks,language});
            message.textContent=tr('Все страницы и иллюстрации проверены. Модуль ','All pages and illustrations checked. Module size ','Барлық бет пен сурет тексерілді. Модуль ')+Math.round(r.size/1024)+tr(' КиБ.',' KiB.',' КиБ.');
            message.className='success';
            result.replaceChildren(walks?stats([[r.reached+'/'+r.rooms,tr('Посещено мест','Places visited','Барған мекен')],[r.turns,tr('Игровых часов','Game hours','Ойын уақыты, сағ')],[Object.keys(r.endings).length,tr('Финалов','Endings','Аяқталу')]]):
                stats([[r.rooms,tr('Локаций','Locations','Мекен')],[r.actors,tr('Жителей','Residents','Тұрғын')],[r.actions,tr('Действий','Actions','Әрекет')],[r.flags,tr('Флагов','Flags','Жалауша')]]));
            if(walks) {
                let n=0;
                for(const [id,count] of Object.entries(r.endings)) {
                    n+=count;result.append(row(el('span',{},w().endings.find(e=>e.id===id)?.title||id),el('b',{},String(count))));
                }
                result.append(row(tr('Не завершено за 96 команд','Unfinished after 96 commands','96 пәрменде аяқталмады'),el('b',{},String(walks-n))));
            }
        });
    }
    popup(tr('Проверка мира','World check','Әлемді тексеру'),message,result,caption(tr('Пробные прохождения','Test runs','Сынақ ойындары')),grid(labeled(tr('Начальное зерно','Starting seed','Бастапқы сан'),seed),labeled(tr('Объём','Runs','Көлемі'),runs)),walk,
        hint(tr('Автоматический игрок выбирает действия и исследует мир разными ролями. Прогон выявляет ошибки, но не доказывает достижимость каждой развязки.','An automated player explores the world as different characters. These runs can reveal errors but cannot prove every ending is reachable.','Автоматты ойыншы түрлі рөлде әлемді зерттеп, әрекет таңдайды. Сынақ қателерді табады. Әр аяқталуға жетуге болатынын бөлек тексеріңіз.')));
    run(0);
}
function pack() {
    loading(async()=>{
        const f=await rpc('pack',{...data,seed:1,language},true);
        download(f,'fquest');
        notify(tr('Готово · ','Ready · ','Дайын · ')+Math.round(f.size/1024)+tr(' КиБ',' KiB',' КиБ'));
    });
}

function trial() {
    const seed=el('input',{type:'number',min:0,max:4294967295,value:crypto.getRandomValues(new Uint32Array(1))[0]});
    const role=selector(data.book.roles.map((r,i)=>[i,r.label]),0,()=>{},null);
    const roleLabels=()=>{
        const phrases=data.book.translations?.[trialLanguage||language];
        data.book.roles.forEach((r,i)=>{
            role.options[i].text=phrases && Object.hasOwn(phrases,r.label)?phrases[r.label]:r.label;
        });
    };
    const languages=selector([['ru','Русский'],['en','English'],['kk','Қазақша']],trialLanguage,value=>{
        trialLanguage=value;
        roleLabels();
    },tr('Как в Мастерской','Follow World Builder','Шеберхана тілі'));
    roleLabels();
    popup(tr('Пробная партия','Test game','Сынақ ойыны'),hint(tr('У игры свои временные сохранения. Основная библиотека останется без изменений.','This game uses temporary saves. Your main library stays unchanged.','Ойын барысы уақытша сақталады. Негізгі кітапхана өзгермейді.')),
        labeled(tr('Язык игры','Game language','Ойын тілі'),languages),
        grid(labeled(tr('Роль','Role','Рөл'),role),labeled(tr('Зерно партии','Game seed','Ойынның бастапқы саны'),seed)),btn(tr('Начать','Start','Бастау'),()=>loading(async()=>{
            const result=await rpc('start',{...data,role:Number(role.value),seed:Number(seed.value),language:trialLanguage||language});
            play(result.key,result.game,seed.value);
        }),'play','primary'));
}
function play(key,v,seed) {
    const tr=(...words)=>localized(trialLanguage||language,...words);
    const send=(op,args={})=>loading(async()=>play(key,await rpc('step',{key,input:{op,...args}}),seed));
    const buttons=v.choices.map((c,i)=>{
        const button=btn(c.label+(c.chance!=null?' · '+c.chance+'%':''),()=>send('choose',{index:i}),null,'choice');
        if(c.hint)button.append(el('small',{},c.hint));
        button.disabled=!c.enabled;return button;
    });
    const menus=[['room',tr('Здесь','Here','Осында')],['travel',tr('Путь','Travel','Жол')],['map',tr('Карта','Map','Карта')],['talk',tr('Разговоры','Talk','Әңгімелер')],['trade',tr('Торг','Trade','Сауда')],['bag',tr('Сумка','Bag','Сөмке')],['journal',tr('Дневник','Journal','Күнделік')]];
    const roll=v.roll;
    popup(v.title,
        row(el('b',{},v.phase),hint(v.hp+'/'+v.max+tr(' ОЗ  ·  ',' HP  ·  ',' ЖҰ  ·  ')+v.gold+tr(' мон.  ·  Угроза ',' coins  ·  Threat ',' тиын  ·  Қауіп ')+v.threat+'/'+v.limit)),
        el('p',{className:'prose'},v.text),v.battle&&caption(v.battle),
        (roll||v.message)&&!v.ending?wrap('callout',roll?(roll.skill+' · '+roll.dice.join(' + ')+' + '+roll.bonus+' = '+roll.total+' / '+roll.dc+' · '+roll.text):v.message):null,
        v.voice&&wrap('callout voice',caption(v.voice.name+' · '+v.voice.score+' / '+v.voice.dc),v.voice.text),
        v.condition&&hint([v.condition,...(v.party||[])].join(' · ')),
        ...(roll?[btn(tr('Дальше','Continue','Әрі қарай'),()=>send('advance'),'arrow','primary')]:v.ending?[btn(tr('Новая партия','New game','Жаңа ойын'),trial,'play')]:[
            line(btn(tr('Назад','Back','Артқа'),()=>send('back'),'undo'),menus.filter(([k])=>!v.battle||['room','bag'].includes(k)).map(([key,label])=>btn(label,()=>send('menu',{key}),null,'flat'))),
            ...buttons, ...(v.points?[line(v.skills.map((s,i)=>btn(s+' '+v.values[i],()=>send('raise',{index:i}),'plus')))]:[]),
            v.objective&&hint(v.objective)]),
        row(hint(tr('Зерно ','Seed ','Бастапқы сан ')+seed+' · '+v.scene),btn(tr('Загрузить ход','Reload turn','Жүрісті жүктеу'),()=>send('resume'),'undo','link')));
}

function listItems() {
    const target=$('objects');if(!target)return;
    const q=query.toLowerCase();
    const output=[];
    entries().forEach((o,i)=>{
        const label=name(o,i),id=identifier(o);
        const source=name(o,i,kind,value=>value);
        if(!(source+' '+text.lookup(source)+' '+id).toLowerCase().includes(q))return;
        const b=btn('',()=>{
            index=i;listItems();editor();info();
        },null,'item'+(index===i?' active':''),label);
        b.classList.remove('square');
        b.append(el('span',{className:'idx'},String(i+1).padStart(2,'0')),el('span',{className:'label'},label.length>54?label.slice(0,50)+'…':label,id?el('small',{},id):null));
        output.push(b);
    });
    target.replaceChildren(...(output.length?output:[hint(tr('Здесь пока ничего нет.','Nothing here yet.','Мұнда әзірге ештеңе жоқ.'))]));
}
function add(clone=false) {
    if(kind==='roles'&&entries().length>=3) {
        notify(tr('В одном модуле доступно до трёх ролей.','Each module supports up to three roles.','Бір модульге үш рөлге дейін қосуға болады.'));
        return;
    }
    const list=entries(kind,true);
    const value=clone?structuredClone(active()):fresh(kind);
    if(clone&&value.id) {
        value.id=newKey(list,kind+'_');
        const acts=[...w().rooms,...entries('npcs')].flatMap(x=>x.actions||[]);
        for(const a of value.actions||[]) {a.id=newKey(acts,'act');acts.push(a);}
    }
    if(kind==='rooms'&&!clone&&active()) {
        value.exits=[active().id];
        active().exits.push(value.id);
    }
    index=list.push(value)-1;query='';changed();$('edit').scrollTop=0;
    $('list').querySelector('.active')?.scrollIntoView({block:'nearest'});
}
function reorder(offset) {
    const a=entries(),next=index+offset;
    if(next<0||next>=a.length)return;
    [a[next],a[index]]=[a[index],a[next]];index=next;changed();
}
function list() {
    if(!hasList(kind)) {
        $('list').replaceChildren(caption(tr('Проект','Project','Жоба')),stats([[entries('rooms').length,tr('Мест','Places','Мекен')],[entries('npcs').length,tr('Жителей','Residents','Тұрғын')]]),
            picture(data.book.cover)||'',device?'':btn(tr('Иллюстрации','Artwork','Суреттер'),artwork,'art','link'),btn(tr('Весь исходник','View source','Толық түпнұсқа'),()=>raw(data.book),'code','link'));
        return;
    }
    const search=el('input',{className:'search',placeholder:tr('Название или код','Name or ID','Атауы немесе коды'),type:'search',value:query,
        oninput:e=>{query=e.target.value;listItems()}});
    $('list').replaceChildren(row(caption(title(kind)),btn('',()=>add(),'plus','primary',tr('Добавить объект','Add entry','Нысан қосу'))),search,el('div',{id:'objects'}));
    listItems();
}
// Keep the editor's language, the authored language and the trial language
// independent. Selecting a view never changes the campaign or undo stack.
function textToolbar() {
    const choices=[['source',tr('Оригинал','Original','Түпнұсқа')],['target',native(text.target)],['both',tr('Рядом','Side by side','Қатар')]];
    const modes=wrap('modes',choices.map(([mode,label])=>{
        const choice=btn(label,()=>{
            if(text.mode===mode)return;
            text.mode=mode;
            const scroll=$('list').scrollTop;
            render(true);
            $('list').scrollTop=scroll;
        });
        choice.ariaPressed=String(mode===text.mode);
        choice.dataset.mode=mode;
        return choice;
    }));
    const summary=btn('',editTranslations,'notes','progress',tr('Все переводы','All translations','Барлық аударма'));
    summary.id='translated';
    summary.append(el('span'));
    const destinations=text.targets.map(([code])=>[code,text.original.toUpperCase()+' → '+code.toUpperCase()]);
    const target=selector(destinations,text.target,code=>{text.setTarget(code);render(true)},null);
    target.ariaLabel=tr('Язык перевода','Target language','Аударма тілі');
    target.title=native(text.original)+' → '+native(text.target);
    return wrap('word-bar',modes,target,summary);
}
function updateProgress() {
    const summary=$('translated');
    if(!summary)return;
    let done=0, review=0;
    for(const key of text.occurrences.keys()) {
        if(text.review.has(key))review++;
        else if(text.lookup(key))done++;
    }
    summary.classList.toggle('attention',review>0);
    summary.lastChild.textContent=done+' / '+text.occurrences.size+(review?' · '+review+' !':'');
    summary.title=tr('Все переводы · ','All translations · ','Барлық аударма · ')+native(text.target)+' · '+review+tr(' на проверку',' to review',' тексеруге');
}

// Live preview never changes the source object. A single change event commits
// the source and translation together when the field loses focus.
function preview(owner,key,value,isTarget) {
    const obj=active();
    if(!obj)return;
    const shown=isTarget?value||owner[key]:value;
    const main=$('info').firstChild;
    if(owner===obj && ['title','label','name'].includes(key)) {
        main.querySelector('h3').textContent=shown;
    } else if(owner===obj && ['story','text','blurb'].includes(key)) {
        main.querySelector('p').textContent=shown;
    } else {
        let draft=main.querySelector('.editing');
        if(!draft) {draft=wrap('editing');main.append(draft)}
        draft.textContent=shown;
    }
}
function openAt(path) {
    // Map the exact object path, including action effects and side tables,
    // back to a panel. A phrase may occur in more than one panel.
    let part='book', item=0;
    const offset=path[0]!=='world'?0:['living','tactics'].includes(path[1])?2:1;
    const [k,i]=path.slice(offset);
    if(k==='people') {
        part='npcs'; item=entries(part).findIndex(v=>v.id===i);
    } else if(k==='factions')part=k;
    else if(sections().some(([key,label])=>label&&key===k) && /^\d+$/.test(i)) {
        part=k;item=Number(i);
    }
    const owner=path.slice(0,-1).reduce((o,p)=>o[p],data.book);
    dialog.addEventListener('close',()=>{
        text.mode='both';
        navigate(part,Math.max(0,item));
        const entry=path.slice(0,offset+4).reduce((o,p)=>o?.[p],data.book);
        for(const box of $('edit').querySelectorAll('details')) {
            if(box.entry && (box.entry===owner || box.entry===entry)) {
                box.open=true;
                box.ontoggle?.();
            }
        }
        const target=[...$('edit').querySelectorAll('.words')].find(f=>f.owner===owner && f.key===path.at(-1));
        if(target) {
            target.scrollIntoView({block:'center'});
            target.querySelector('.alternate :is(input,textarea)')?.focus({preventScroll:true});
        }
    },{once:true});
    dialog.close();
}
function editor(preserve=false) {
    const container=$('edit'), top=preserve?container.scrollTop:0, obj=active();
    if(!obj) {
        container.replaceChildren(card(tr('Создайте первый объект','Create your first entry','Бірінші нысанды жасаңыз'),btn(tr('Добавить','Add','Қосу'),()=>add(),'plus','primary')));return;
    }
    const expanded=preserve?[...container.querySelectorAll('details')].map(node=>node.open):[];
    const ops=hasList(kind)?[btn('',()=>reorder(-1),'up','flat',tr('Выше','Move up','Жоғары')),btn('',()=>reorder(1),'down','flat',tr('Ниже','Move down','Төмен')),
        btn('',()=>add(true),'copy','flat',tr('Дублировать','Duplicate','Көшірме жасау')),btn('',()=>{
            if(confirm(tr('Удалить «','Delete “','Жою «')+name(obj)+tr('»?','”?'))) {entries().splice(index,1);index=Math.max(0,index-1);changed()}
        },'close','remove',tr('Удалить объект','Delete entry','Нысанды жою'))]:[];
    container.replaceChildren(textToolbar(),wrap('kicker',title(kind)+(obj.id?'    /    '+obj.id:'')),
        row(el('h1',{},name(obj)),line(ops,btn('',()=>raw(kind==='factions'?data.book:obj),'code','flat',tr('Редактировать JSON','Edit JSON','JSON өңдеу')))),
        ...form({...data,device:!!device,text,raw,changed,notice:notify,preview},kind,obj));
    updateProgress();
    [...container.querySelectorAll('details')].forEach((box,i)=>{
        if(expanded[i]) {box.open=true;box.ontoggle?.()}
    });
    container.scrollTop=top;
}
function info() {
    const obj=active(), out=$('info'), world=w();
    if(!obj){out.replaceChildren();return}
    const block=(name,...body)=>wrap('block',wrap('kicker',name),body);
    const preview=block(tr('В игре','In game','Ойында')+'  ·  '+(text.mode==='source'?tr('Оригинал','Original','Түпнұсқа'):text.target.toUpperCase()),
        caption(name(obj)),picture(obj.art||data.book.cover),el('p',{},text.display(obj.text||obj.story||data.book.blurb)));
    const links=[];
    if(kind==='rooms') {
        const goTo=(k,i,label)=>btn(label,()=>navigate(k,i),null,'node');
        const nodes=obj.exits.map(key=>{
            const i=world.rooms.findIndex(r=>r.id===key);
            return i<0?hint(tr('Не найдено · ','Missing · ','Табылмады · ')+key):goTo('rooms',i,name(world.rooms[i],i,'rooms'));
        });
        links.push(block(tr('Переходы · ','Exits · ','Өткелдер · ')+nodes.length,wrap('stack',wrap('origin',name(obj)),nodes)));
        const people=entries('npcs').flatMap((n,i)=>n.route.includes(obj.id)?[btn(name(n,i,'npcs'),()=>navigate('npcs',i),'person','link')]:[]);
        if(people.length)links.push(block(tr('Сюда заходят','Visitors','Мұнда келетіндер'),wrap('stack',people)));
    }
    const failed=issues();
    links.push(block(tr('Проверка связей','Link check','Байланыстарды тексеру'),failed.length?btn(tr('Проблемы · ','Issues · ','Мәселелер · ')+failed.length,check,'flag','tag warn'):line(btn(tr('Ссылки в порядке','All links valid','Сілтемелер дұрыс'),check,'check','tag'))));
    out.replaceChildren(preview,...links);
}
function render(preserve=false) {
    titleBar();
    $('nav').replaceChildren(...sections().map(([k,label,key])=>{
        if(!label)return wrap('kicker',k);
        const b=btn(label,()=>navigate(k),key,k===kind?'active':'');
        if(hasList(k))b.append(el('small',{},String(entries(k).length)));
        return b;
    }));
    $('nav').append(btn(tr('Переводы','Translations','Аудармалар'),editTranslations,'notes'));
    if(matchMedia('(max-width:920px)').matches) {
        const nav=$('nav'), selected=nav.querySelector('.active');
        if(selected)nav.scrollLeft=selected.offsetLeft-(nav.clientWidth-selected.offsetWidth)/2;
    }
    list();editor(preserve);info();
}
addEventListener('beforeunload',event=>{
    if(data&&clean!==current){event.preventDefault();event.returnValue='';}
});
addEventListener('keydown',event=>{
    if(dialog.open||!(event.metaKey||event.ctrlKey))return;
    if(event.key.toLowerCase()==='s'){event.preventDefault();document.activeElement.blur();if(device)device.save();else save();}
    if(event.key.toLowerCase()==='z'&&!event.target.matches('input,textarea')){
        event.preventDefault();undo(event.shiftKey);
    }
});
loading(async()=>{
    const prefs=await rpc('language').catch(()=>({language:'ru'}));
    readerLanguage=prefs.language;
    try {
        const previous=sessionStorage.getItem('folioink-language');
        if(['en','ru','kk'].includes(previous)) manualLanguage=previous;
    } catch {}
    localize();
    if(prefs.device) {
        device=(await import('./device.js')).session({rpc,popup,dialog,load,loading,allowed,issues,navigate,project:()=>data,
            saved:()=>{clean=current;titleBar()},raw,editTranslations,picture:renderPicture});
        load(await device.initial());
        await device.files();
        // The access point expires on idle, not while an author is typing.
        // Don't run a heartbeat timer on an unattended tab.
        let last=Date.now();
        const touch=()=>{
            if(Date.now()-last<60000)return;
            last=Date.now();
            rpc('language').catch(()=>notify(tr('Проверьте точку доступа. Сохраните JSON на компьютере.',
                'Check the hotspot. Save the JSON on this computer.','Кіру нүктесін тексеріңіз. JSON файлын компьютерге сақтаңыз.')));
        };
        for(const event of ['pointerdown','input','keydown'])document.addEventListener(event,touch);
    } else load(await rpc('initial'));
});
