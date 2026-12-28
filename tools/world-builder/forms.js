// Localise editor labels and defaults for *new* content only. Never run
// authored text or values from loaded modules through the UI translator.
export let language='ru';
export function setLanguage(code) {
    language=['en','kk'].includes(code)?code:'ru';
    document.documentElement.lang=language;
}
export const localized=(code,ru,en,kk)=>code==='kk'?kk:code==='en'?en:ru;
export const tr=(...words)=>localized(language,...words);

// Render only the fields the author edits. Mutations act on the original
// objects, so untouched fields survive even when the schema grows.
export function el(tag, props = {}, ...children) {
    const node = document.createElement(tag);
    Object.assign(node, props);
    node.append(...children.flat(Infinity).filter(c => c != null && c !== false));
    return node;
}

const icons = {
    book:'M2 4q5-1 10 3q5-4 10-3v15q-5-1-10 2q-5-3-10-2ZM12 7v14',
    room:'M2 11L12 3l10 8M5 10v11h14V10M10 21v-7h4v7',
    person:'M16 8a4 4 0 1 1-8 0a4 4 0 1 1 8 0M4 21a8 6 0 0 1 16 0',
    sword:'M3 3l6 2 12 14-2 2L5 9ZM13 20l7-7M3 21l6-6M5 13l6 6M15 8l6-5-3 7',
    bag:'M5 8h14l2 13H3ZM8 10V6a4 4 0 0 1 8 0v4',
    quest:'M7 2h10v20l-5-4-5 4ZM10 9l2 2 3-4',
    flag:'M5 22V3h15l-3 5 3 5H5',
    clock:'M22 12a10 10 0 1 1-20 0a10 10 0 1 1 20 0M12 6v6l4 2',
    deck:'M6 6h14v16H6ZM3 18V2h13M13 11l-2 3 2 3 2-3Z',
    notes:'M5 2h9l5 5v15H5ZM14 2v6h5M8 12h8M8 16h6',
    rules:'M3 6h6m5 0h7M9 4h5v4H9ZM3 12h11m5 0h2M14 10h5v4h-5ZM3 18h3m5 0h10M6 16h5v4H6Z',
    plus:'M12 5v14M5 12h14', close:'M6 6l12 12M6 18L18 6', up:'M5 15l7-7 7 7',
    down:'M5 9l7 7 7-7', arrow:'M4 12h16m-6-6 6 6-6 6',
    undo:'M3 10h12a5 5 0 0 1 0 10h-4M9 4l-6 6 6 6',
    redo:'M21 10H9a5 5 0 0 0 0 10h4M15 4l6 6-6 6',
    save:'M4 4h13l4 4v13H4ZM8 4v6h8V4M8 21v-7h9v7',
    open:'M3 19V4h7l2 3h8v4M3 19l3-8h16l-3 8H3',
    play:'M6 4l14 8-14 8Z', check:'M3 12l6 6L21 5',
    pack:'M3 7l9-5 9 5v10l-9 5-9-5ZM3 7l9 5 9-5M12 12v10',
    code:'M7 6l-5 6 5 6m10-12 5 6-5 6M14 3l-4 18',
    art:'M3 4h18v16H3ZM3 17l6-6 5 5 3-3 4 4M16 8h1v1h-1Z',
    copy:'M8 8h12v13H8ZM4 16V3h11',
};
export function icon(key) {
    if (!key) return null;
    const ns='http://www.w3.org/2000/svg', svg=document.createElementNS(ns,'svg');
    for (const [k,v] of Object.entries({viewBox:'0 0 24 24',fill:'none',stroke:'currentColor',
        'stroke-width':'1.8','stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true'})) svg.setAttribute(k,v);
    const path=document.createElementNS(ns,'path');
    path.setAttribute('d',icons[key]);
    svg.append(path);
    return svg;
}
export function btn(label, onclick, key, style='', title=label) {
    return el('button',{type:'button',title,ariaLabel:title,onclick,className:style+(label?'':' square')},icon(key),label);
}
export const wrap=(className,...children)=>el('div',{className},children);
export const grid=(...children)=>wrap('grid',children);
export const line=(...children)=>wrap('line',children);
export const row=(...children)=>wrap('row',children);
export const hint=text=>el('div',{className:'hint'},text);
export const caption=text=>el('h3',{},text);
export const card=(title,...children)=>el('section',{},typeof title==='string'?caption(title):title,children);

const fieldTitles = () => ({
    id:tr('Код','ID','Код'),name:tr('Имя','Name','Есім'),label:tr('Название','Label','Атауы'),title:tr('Заголовок','Title','Тақырып'),description:tr('Описание','Description','Сипаттама'),hint:tr('Подсказка','Hint','Кеңес'),icon:tr('Значок','Icon','Белгіше'),
    text:tr('Текст','Text','Мәтін'),story:tr('Предыстория','Backstory','Өткен оқиғалар'),blurb:tr('Краткое описание','Summary','Қысқаша сипаттама'),author:tr('Автор','Author','Автор'),revision:tr('Редакция','Revision','Нұсқа'),limit:tr('Предел','Limit','Шек'),
    start:tr('Начало','Start','Басталуы'),done:tr('Завершение','Completion','Аяқталуы'),art:tr('Иллюстрация','Illustration','Сурет'),cover:tr('Обложка','Cover','Мұқаба'),death:tr('При гибели','On death','Қаза тапқанда'),timeout:tr('Время вышло','On timeout','Уақыт бітті'),
    rest:tr('Можно отдыхать','Rest allowed','Демалуға болады'),shuffle:tr('Случайная позиция','Random position','Кездейсоқ орын'),aggressive:tr('Нападает первым','Attacks first','Бірінші шабуылдайды'),period:tr('Период, ч','Interval, h','Мерзім, сағ'),
    speed:tr('Скорость','Speed','Жылдамдық'),attack:tr('Атака','Attack','Шабуыл'),style:tr('Стиль','Style','Мәнер'),price:tr('Цена','Price','Баға'),count:tr('В сумке','In bag','Сөмкеде'),heal:tr('Лечение','Healing','Ем'),weapon:tr('Урон','Damage','Зақым'),armor:tr('Броня','Armour','Сауыт'),
    room:tr('Локация','Location','Мекен'),xp:tr('Опыт','XP','Тәжірибе'),gold:tr('Монеты','Coins','Тиын'),rep:tr('Молва','Reputation','Бедел'),hp:tr('Здоровье','Health','Денсаулық'),threat:tr('Угроза','Threat','Қауіп'),dc:tr('Сложность','Difficulty','Қиындық'),skill:tr('Навык','Skill','Дағды'),
    weight:tr('Вес','Weight','Салмақ'),night:tr('Время суток','Time of day','Тәулік мезгілі'),vigil:tr('Стража раз за ночь','One vigil per night','Түніне бір күзет'),locked:tr('Почему недоступно','Why unavailable','Неге қолжетімсіз'),role:tr('Только для роли','Role required','Тек осы рөлге'),
    ending:tr('Финал','Ending','Аяқталу'),from:tr('С хода','From turn','Бастапқы жүріс'),through:tr('До хода','Through turn','Соңғы жүріс'),flag:tr('Флаг','Flag','Жалауша'),flags:tr('Выдать флаги','Grant flags','Жалауша беру'),requires:tr('Нужны флаги','Required flags','Қажетті жалаушалар'),
    unless:tr('Скрыть при любом флаге','Hide if any flag is set','Кез келген жалаушада жасыру'),at:tr('На ходу','At turn','Жүріс нөмірі'),action:tr('Действие','Action','Әрекет'),on:tr('Срабатывает','Trigger','Іске қосылуы'),cooldown:tr('Перерыв, ч','Cooldown, h','Үзіліс, сағ'),
    with:tr('В присутствии','In the presence of','Қасында болса'),after:tr('После','After','Кейін'),before:tr('До','Before','Дейін'),low_hp:tr('Не более ОЗ','Maximum HP','Ең көп ЖҰ'),min_gold:tr('Минимум монет','Minimum coins','Ең аз тиын'),min_threat:tr('Угроза от','Minimum threat','Қауіп шегі'),
    objective:tr('Показывать целью','Show as objective','Мақсат етіп көрсету'),miss:tr('При провале','On failure','Сәтсіз болса'),goal:tr('Цель','Goal','Мақсат'),trust:tr('Доверие','Trust','Сенім'),nature:tr('Характер','Personality','Мінез'),faction:tr('Фракция','Faction','Топ'),
    favour:tr('Ответ за услугу','Response to favour','Қызмет үшін жауап'),job:tr('Специализация','Specialty','Мамандық'),power:tr('Сила','Strength','Күш'),weak:tr('Уязвимость','Weakness','Әлсіздік'),morale:tr('Мораль','Morale','Жігер'),dread:tr('Страх','Fear','Үрей'),
    ranged:tr('Дальний бой','Ranged attack','Алыстан ұрыс'),negotiate:tr('Возможен договор','Can negotiate','Келісуге болады'),stolen:tr('Кража · флаг','Theft flag','Ұрлық · жалауша'),distract:tr('Отвлечение · действие','Distraction action','Алаңдату · әрекет'),
});
const numbers=new Set('revision limit period speed attack price count heal weapon armor xp gold rep hp threat dc weight from through at cooldown before after low_hp min_gold min_threat trust power morale dread'.split(' '));
const checks=new Set(['rest','aggressive','shuffle','vigil','objective','ranged','negotiate']);
const paragraphs=new Set(['text','story','blurb','favour','goal','miss']);
const fieldOptions=()=>({
    style:[['quick',tr('Ловкач','Skirmisher','Епті')],['brute',tr('Силач','Brute','Балуан')],['guard',tr('Страж','Guard','Күзетші')]],
    on:[['intent',tr('Намерение','Intent','Ниет')],['plan',tr('План','Plan','Жоспар')],['chance',tr('Случай','Chance','Кездейсоқ оқиға')],['voice',tr('Внутренний голос','Inner voice','Ішкі дауыс')],['success',tr('Успех','Success','Сәтті')],['failure',tr('Провал','Failure','Сәтсіз')]],
    job:[['guard',tr('Страж','Guard','Күзетші')],['scout',tr('Разведчик','Scout','Барлаушы')],['cantor',tr('Певчий','Cantor','Әнші')]],
    weak:[['none',tr('Нет','None','Жоқ')],['steel',tr('Сталь','Steel','Болат')],['shot',tr('Выстрел','Shot','Атыс')],['rite',tr('Обряд','Rite','Рәсім')]],
    terrain:[['open',tr('Открыто','Open','Ашық')],['cover',tr('Укрытие','Cover','Таса')],['dark',tr('Тьма','Dark','Қараңғы')],['heights',tr('Высота','High ground','Биік жер')],['swamp',tr('Болото','Swamp','Батпақ')]],
    night:[['true',tr('Ночь','Night','Түн')],['false',tr('День','Day','Күн')]],
});
const refs={art:'art',cover:'art',room:'rooms',role:'roles',death:'endings',timeout:'endings',ending:'endings',with:'npcs',faction:'factions',action:'actions',distract:'actions'};
export function selector(options,value,change,empty='—') {
    const select=el('select',{onchange:e=>change(e.target.value)});
    if(empty!=null) select.append(new Option(empty,''));
    for(const [k,v] of options) select.append(new Option(v,k));
    if(value!=null && value!=='' && !options.some(([k])=>String(k)===String(value))) select.append(new Option('⚠ '+value,value));
    select.value=value??'';
    return select;
}
export const labeled=(label,control)=>el('label',{className:'field'},el('span',{},label),control);
export const details=(name,...children)=>el('details',{className:'details'},el('summary',{},name),children);
export function newKey(list,prefix) {
    const used=new Set(list.map(r=>r.id));
    let n=1;
    while(used.has(prefix+n)) n++;
    return prefix+n;
}

export function form(ctx, kind, obj) {
    const titles=fieldTitles(), enums=fieldOptions();
    const {book,art,changed,raw,text}=ctx, w=book.world, living=w.living||{};
    const {display,source}=text;
    const options = ref => {
        if (enums[ref]) return enums[ref];
        if (ref==='skill') return book.skills.map((s,i)=>[i,display(s)]);
        if (ref==='art') return Object.keys(art).map(k=>[k,k]);
        if (ref==='factions') return Object.entries(living.factions||{}).map(([k,v])=>[k,display(v)]);
        const list=ref==='roles'?book.roles:ref==='actions'?allActions():w[ref]||[];
        return list.map(v=>[v.id,display(v.title||v.label||v.name||'')+' · '+v.id]);
    };
    function allActions() {return [...w.rooms,...(w.npcs||[])].flatMap(r=>r.actions||[])}
    function set(o,k,v,refresh) {
        if (v===undefined) delete o[k];
        else Object.defineProperty(o,k,{value:v,writable:true,enumerable:true,configurable:true});
        changed(refresh);
    }
    function field(o,k,custom,ref=refs[k]||(enums[k]?k:null)) {
        const title=custom||titles[k]||k;
        if(o===living.factions || o===book.skills || !ref && isProse(book,o,k))return proseField(ctx,o,k,title);
        if (checks.has(k)) {
            return el('label',{className:'check'},el('input',{type:'checkbox',checked:!!o[k],onchange:e=>set(o,k,e.target.checked,false)}),title);
        }
        if (ref) return labeled(title,selector(options(ref),o[k],v=>{
            if(k==='on') {
                if(!['success','failure'].includes(v)) delete o.action;
                if(v!=='voice') delete o.voice;
            }
            set(o,k,v===''?undefined:k==='night'?v==='true':k==='skill'?Number(v):v,k==='on');
        }));
        const multi=['flags','requires','unless'].includes(k), numeric=numbers.has(k);
        const props={value:multi?(o[k]||[]).join(', '):(o[k]??''),onchange:e=>{
            const value=e.target.value.trim();
            set(o,k,multi?value.split(/[,\s]+/).filter(Boolean):!value?undefined:numeric?Number(value):value,false);
        }};
        if (multi) props.placeholder=tr('Через запятую','Comma-separated','Үтір арқылы');
        return labeled(title,paragraphs.has(k)?el('textarea',{...props,rows:k==='text'?3:2}):el('input',{...props,type:numeric?'number':'text'}));
    }
    const fields=(o,keys)=>grid(keys.split(' ').map(k=>field(o,k)));
    const group=(title,...contents)=>wrap('sub',caption(title),contents);
    const remove=(fn,label=tr('Удалить','Delete','Жою'))=>btn('',fn,'close','remove',label);
    function optional(o,key,label,init,render) {
        if (o[key]==null) return btn(label,()=>set(o,key,init(),true),'plus','link');
        return wrap('sub',row(caption(label),remove(()=>set(o,key,undefined,true))),render(o[key]));
    }
    function items(o,key,label,allowGold=false) {
        const pairs=Object.entries(o[key]||{}), available=options('items');
        if (allowGold) available.unshift(['gold',tr('Монеты','Coins','Тиын')]);
        const add=selector(available.filter(([k])=>!Object.hasOwn(o[key]||{},k)),null,v=>{
            if (v) set(o,key,{...o[key],[v]:1},true);
        },tr('+ Выбрать предмет','+ Choose item','+ Зат таңдау'));
        return wrap('sub',caption(label),wrap('stack',pairs.map(([id,qty])=>row(
            el('span',{},available.find(([k])=>k===id)?.[1]||id),
            el('input',{type:'number',min:1,max:99,className:'qty',ariaLabel:tr('Количество ','Quantity ','Саны ')+id,value:qty,onchange:e=>set(o[key],id,Number(e.target.value),false)}),
            remove(()=>set(o[key],id,undefined,true))
        )),add));
    }
    function path(o,key,label,repeat) {
        const ids=o[key]||[];
        return wrap('stack',hint(label),line(ids.map((id,i)=>btn((repeat?(i+1)+'. ':'')+(display(w.rooms.find(r=>r.id===id)?.title)||id)+' ×',()=>{
            ids.splice(i,1);if(!ids.length && kind==='enemies')delete o[key];changed(true);
        },null,'tag'))),selector(options('rooms').filter(([id])=>repeat||!ids.includes(id)),null,v=>{
            if (v) set(o,key,[...ids,v],true);
        },repeat?tr('+ Добавить остановку','+ Add stop','+ Аялдама қосу'):tr('+ Добавить переход','+ Add exit','+ Өткел қосу')));
    }
    function many(o,key,label,init,render,name) {
        const list=o[key]||[];
        return wrap('stack',row(caption(label+' · '+list.length),btn(tr('Добавить','Add','Қосу'),()=>{
            // Preserve identity when editing an array of cards through its wrapper.
            const first=init();
            if(o[key]) {list.unshift(first);changed(true);}
            else set(o,key,[first],true);
            const panel=[...document.querySelectorAll('#edit .stack h3')].find(h=>h.textContent.startsWith(label+' · '));
            const found=panel?.parentElement.parentElement.querySelector('details');
            if(found) {found.open=true;found.scrollIntoView({block:'nearest'});}
        },'plus','flat')),list.map((v,i)=>{
            const move=j=>{
                if (j<0||j>=list.length) return;
                [list[i],list[j]]=[list[j],list[i]];
                changed(true);
            };
            const box=details('');
            box.entry=v;
            box.refresh=()=>box.firstChild.textContent=(i+1)+'. '+name(v);
            box.refresh();
            box.ontoggle=()=>{
                if (!box.open||box.childElementCount>1) return;
                box.append(row(line(btn('',()=>move(i-1),'up','flat',tr('Выше','Move up','Жоғары')),btn('',()=>move(i+1),'down','flat',tr('Ниже','Move down','Төмен'))),
                    line(btn('JSON',()=>raw(v),'code','flat'),btn(tr('Удалить','Delete','Жою'),()=>{list.splice(i,1);changed(true)},'close','remove'))),...render(v));
            };
            return box;
        }));
    }
    function effect(o) {
        return [field(o,'text'),field(o,'flags'),fields(o,'hp xp rep threat'),field(o,'ending'),items(o,'gain',tr('Награда','Reward','Сыйлық'),true)];
    }
    function script(a) {
        const toggle=btn(a.skill==null?tr('Добавить проверку','Add skill check','Тексеріс қосу'):tr('Убрать проверку','Remove skill check','Тексерісті алып тастау'),()=>{
            if(a.skill==null) Object.assign(a,{skill:0,dc:9,failure:{text:source('Попытка не удалась.','The attempt failed.','Әрекет сәтсіз болды.')}});
            else for (const k of ['skill','dc','failure']) delete a[k];
            changed(true);
        },a.skill==null?'plus':'close','link');
        const gate=Object.hasOwn(w.living?.gates||{},a.id)?w.living.gates[a.id]:null;
        const conditions=gate?group(tr('Социальные условия','Social requirements','Әлеуметтік шарттар'),fields(gate,'requires unless room min_threat'),
            tuple(gate,'trust',tr('Порог доверия','Trust threshold','Сенім шегі'),'npcs n'),tuple(gate,'influence',tr('Мнение фракции','Faction standing','Топ пікірі'),'factions n'),
            btn(tr('Снять условие','Remove condition','Шартты алып тастау'),()=>set(w.living.gates,a.id,undefined,true),'close','remove')):
            btn(tr('Социальные условия','Social requirements','Әлеуметтік шарттар'),()=>{
                w.living??={};w.living.gates??={};
                set(w.living.gates,a.id,{},true);
            },'plus','link');
        return [fields(a,'id label'),fields(a,'hint icon'),fields(a,'requires unless'),conditions,
            fields(a,'role rep night vigil'),fields(a,'from through locked'),
            details(tr('Вещи и затраты','Items and costs','Заттар мен шығын'),items(a,'need',tr('Необходимо','Required','Қажет'),true),items(a,'cost',tr('Потратить','Spend','Жұмсау'),true)),
            toggle, ...(a.skill==null?[]:[grid(field(a,'skill',null,'skill'),field(a,'dc'))]),
            group(tr('Успех','Success','Сәтті'),effect(a.success)),...(a.failure?[group(tr('Провал','Failure','Сәтсіз'),effect(a.failure))]:[])];
    }
    function scripts(o,label) {
        return card(many(o,'actions',label,()=>({id:newKey(allActions(),'act'),label:source('Новое действие','New action','Жаңа әрекет'),success:{text:source('Дело сделано.','It is done.','Іс бітті.')}}),script,a=>display(a.label)));
    }
    function condition(c) {
        return grid(field(c,'requires'),field(c,'unless'),field(c,'room'),field(c,'with'),field(c,'night'),field(c,'before'),field(c,'after'),field(c,'min_gold'),field(c,'low_hp'),field(c,'min_threat'));
    }
    function tuple(o,key,label,types) {
        const parts=types.split(' ');
        return optional(o,key,label,()=>parts.map(t=>t==='n'?1:options(t)[0]?.[0]||''),v=>grid(parts.map((t,i)=>t==='n'?
            el('input',{type:'number',value:v[i],onchange:e=>set(v,i,Number(e.target.value),false)}):
            selector(options(t),v[i],value=>set(v,i,value,false)))));
    }
    function conditionFields(c) {
        return [condition(c),tuple(c,'trust',tr('Порог доверия','Trust threshold','Сенім шегі'),'npcs n'),tuple(c,'influence',tr('Мнение фракции','Faction standing','Топ пікірі'),'factions n')];
    }
    function extra(owner,key,label,init,render) {
        const entries=w[owner]?.[key]||{};
        const existing=Object.hasOwn(entries,obj.id)?entries[obj.id]:null;
        if (existing==null) return card(label,btn(tr('Настроить','Configure','Баптау'),()=>{
            w[owner]??={}; w[owner][key]??={};
            set(w[owner][key],obj.id,init(),true);
        },'plus'));
        return card(row(caption(label),remove(()=>set(w[owner][key],obj.id,undefined,true))),render(existing));
    }
    const base=(label,...tail)=>card(label,fields(obj,'id '+(obj.title!=null?'title':obj.name!=null?'name':'label')),field(obj,'text'),tail);
    switch(kind) {
        case 'book':
            return [card(tr('Паспорт модуля','Module overview','Модуль туралы'),fields(book,'title author'),
                ctx.device?hint(tr('Picco найдёт рисунки по коду и редакции исходной игры. Копия получит новый код и редакцию 1.',
                    'Picco uses the original game ID and revision to find its artwork. The copy gets a new ID and revision 1.','Picco суреттерді бастапқы ойынның коды мен нұсқасынан табады. Көшірмеге жаңа код пен 1-нұсқа беріледі.')):fields(book,'id revision'),
                field(book,'blurb'),fields(book,'name cover')),
                card(tr('Правила мира','World rules','Әлем ережелері'),field(book,'start',tr('Начальная локация','Starting location','Бастапқы мекен'),'rooms'),fields(w,'limit death timeout')),
                card(tr('Базовые навыки','Base skills','Негізгі дағдылар'),grid(book.skills.map((_,i)=>field(book.skills,i,tr('Навык ','Skill ','Дағды ')+(i+1)))))];
        case 'rooms':
            return [base(tr('Локация','Location','Мекен'),fields(obj,'art rest'),fields(obj,'requires locked')),
                card(tr('Переходы','Exits','Өткелдер'),path(obj,'exits',tr('Связи односторонние. Нажмите на переход, чтобы его убрать.','Exits are one-way. Select an exit to remove it.','Жолдар бір бағытты. Өткелді жою үшін оны басыңыз.'),false)),
                scripts(obj,tr('Действия','Actions','Әрекеттер')),
                card(many(obj,'variants',tr('Изменения описания','Alternative descriptions','Сипаттама нұсқалары'),()=>({text:source('Наступила ночь.','Night has fallen.','Түн түсті.'),night:true}),
                    v=>[field(v,'text'),fields(v,'requires night')],v=>display(v.text||'').slice(0,44))),
                extra('tactics','terrain',tr('Местность для боя','Battlefield','Ұрыс өтетін жер'),()=>'open',()=>field(w.tactics.terrain,obj.id,tr('Тип местности','Terrain','Жер түрі'),'terrain'))];
        case 'npcs':
            return [base(tr('Житель','Resident','Тұрғын'),fields(obj,'period shuffle')),
                card(tr('Распорядок','Schedule','Күн тәртібі'),path(obj,'route',tr('Добавляйте места в порядке посещения. Повторы разрешены.','Add locations in visiting order. You can use the same location more than once.','Мекендерді бару ретімен қосыңыз. Қайталауға болады.'),true)),
                scripts(obj,tr('Реплики','Dialogue','Сөздер')),card(items(obj,'stock',tr('Прилавок','Shop','Сөре'))),
                extra('living','people',tr('Характер и мотивация','Personality and motivation','Мінезі мен мақсаты'),()=>({faction:Object.keys(living.factions||{})[0]||'',goal:source('Найти родных','Find family','Туыстарды табу'),nature:source('Осторожный','Cautious','Сақ')}),
                    v=>[fields(v,'nature faction trust'),field(v,'goal'),field(v,'favour')])];
        case 'items':return [base(tr('Предмет','Item','Зат'),fields(obj,'price count'),fields(obj,'heal weapon armor'),hint(tr('Нулевая цена запрещает продажу. Выберите не больше одного бонуса.','A price of zero prevents sale. Choose at most one bonus.','Бағасы нөл болса, сатуға болмайды. Ең көбі бір бонус таңдаңыз.')))];
        case 'enemies':
            return [base(tr('Противник','Enemy','Қарсылас'),fields(obj,'room style aggressive'),fields(obj,'hp attack dc speed')),
                card(tr('Патруль','Patrol','Шолғын'),path(obj,'route',tr('Если маршрут пуст, противник ждёт на месте.','Enemies with no route wait in place.','Бағыт бос болса, қарсылас орнында күтеді.'),true),fields(obj,'shuffle period')),
                extra('living','pacify',tr('Примирение','Reconciliation','Татуласу'),()=>'peace',()=>field(w.living.pacify,obj.id,tr('Флаг примирения','Truce flag','Татуласу жалаушасы'),null)),
                card(tr('За победу','On victory','Жеңіс үшін'),fields(obj,'xp gold flag'),items(obj,'loot',tr('Добыча','Loot','Олжа'))),
                extra('tactics','opponents',tr('Тактика','Tactics','Тактика'),()=>({weak:'none',morale:4}),v=>[fields(v,'weak morale dread'),fields(v,'ranged negotiate'),fields(v,'stolen distract')])];
        case 'roles':
            return [card(tr('Роль','Role','Рөл'),fields(obj,'id label'),fields(obj,'hp gold icon'),field(obj,'story'),field(obj,'hint')),
                card(tr('Начальные навыки','Starting skills','Бастапқы дағдылар'),grid(obj.values.map((v,i)=>labeled(display(book.skills[i]),el('input',{type:'number',min:0,max:6,value:v,onchange:e=>set(obj.values,i,Number(e.target.value),false)})))),
                    w.gear?items(w.gear,obj.id,tr('Снаряжение','Equipment','Жабдық')):btn(tr('Добавить снаряжение','Add equipment','Жабдық қосу'),()=>set(w,'gear',{},true),'plus'))];
        case 'quests':return [base(tr('Задание','Quest','Тапсырма'),grid(field(obj,'start',tr('Флаг начала','Starting flag','Басталу жалаушасы')),field(obj,'done',tr('Флаг завершения','Completion flag','Аяқталу жалаушасы'))))];
        case 'endings':return [base(tr('Финал','Ending','Аяқталу'),field(obj,'art'))];
        case 'events':return [card(tr('Событие по часам','Timed event','Сағат бойынша оқиға'),fields(obj,'at threat flag'),field(obj,'text'))];
        case 'decks':return [card(tr('Колода','Deck','Топтама'),hint(tr('При старте выбирается одна карта. Условия могут ссылаться на более ранние колоды. Оставьте хотя бы одну карту без условий.','One card is drawn at the start. Conditions may refer to earlier decks. Leave at least one card without conditions.','Басында бір карта таңдалады. Шарттар алдыңғы топтамаларға сілтей алады. Кемінде бір картаны шартсыз қалдырыңыз.')),
            many({cards:obj},'cards',tr('Карты','Cards','Карталар'),()=>({weight:1,flags:['new_flag']}),v=>[fields(v,'weight requires flags')],v=>v.flags.join(', ')))];
        case 'notes':return [card(tr('Запись в дневнике','Journal entry','Күнделік жазбасы'),fields(obj,'title objective'),field(obj,'text'),
            optional(obj,'when',tr('Когда показывать','When to show','Қашан көрсету'),()=>({}),conditionFields))];
        case 'rules':
            return [card(tr('Событие живого мира','World event','Жанды әлем оқиғасы'),fields(obj,'on title'),field(obj,'text'),fields(obj,'weight limit cooldown'),
                ...(['success','failure'].includes(obj.on)?[field(obj,'action')]:[]),
                obj.on==='voice'?optional(obj,'voice',tr('Внутренний голос','Inner voice','Ішкі дауыс'),()=>({skill:0,name:source('Совесть','Conscience','Ар-ұят'),dc:8}),v=>[grid(field(v,'name'),field(v,'skill',null,'skill'),field(v,'dc')),field(v,'miss')]):null,
                optional(obj,'when',tr('Условия','Conditions','Шарттар'),()=>({}),conditionFields)),
                card(tr('Последствия','Effects','Салдары'),fields(obj,'flags threat'),wrap('stack',tuple(obj,'observer',tr('Свидетель и доверие','Witness and trust','Куәгер мен сенім'),'npcs n'),
                    tuple(obj,'standing',tr('Репутация фракции','Faction standing','Топ беделі'),'factions n'),tuple(obj,'send',tr('Переместить жителя','Move resident','Тұрғынды көшіру'),'npcs rooms'),
                    tuple(obj,'supply',tr('Изменить запасы','Adjust stock','Қорды өзгерту'),'npcs items n'),tuple(obj,'transfer',tr('Передать вещь','Transfer item','Зат беру'),'npcs npcs items'),
                    tuple(obj,'market',tr('Изменить цену','Adjust price','Бағаны өзгерту'),'items n')))];
        case 'companions':return [card(tr('Спутник','Companion','Серік'),fields(obj,'name job after'),fields(obj,'hp speed power'))];
        case 'factions': {
            const fs=living.factions||{};
            const code=el('input',{placeholder:tr('Код','ID','Код')}), name=el('input',{placeholder:tr('Имя фракции','Faction name','Топ атауы')});
            return [card(tr('Фракции','Factions','Топтар'),wrap('stack',Object.keys(fs).map(k=>row(field(fs,k,k,null),remove(()=>set(fs,k,undefined,true))))),
                grid(code,name),btn(tr('Создать фракцию','Create faction','Топ құру'),()=>{
                    if(!/^[a-z0-9_-]{1,32}$/.test(code.value)||Object.hasOwn(fs,code.value)||!name.value.trim()) return ctx.notice(tr('Укажите уникальный код и название','Enter a unique ID and a name','Бірегей код пен атау көрсетіңіз'));
                    w.living??={}; w.living.factions??={};set(w.living.factions,code.value,name.value.trim(),true);
                },'plus','link'))];
        }
    }
}

// The runtime dictionary is keyed by exact authored text. Index the fields
// that use each sentence so we can safely change just one occurrence.
const proseKeys = new Set('title author blurb name label hint story text locked nature goal favour miss'.split(' '));
const isProse=(book,o,key)=>proseKeys.has(key) || o===book.skills || o===book.world?.living?.factions;
function occurrences(book) {
    const result=new Map();
    function visit(owner,path) {
        for(const [key,value] of Object.entries(owner)) {
            if(owner===book && ['translations','translation_review'].includes(key))continue;
            const next=path.concat(key);
            if(typeof value==='string' && value.trim() && isProse(book,owner,key)) {
                if(!result.has(value))result.set(value,[]);
                result.get(value).push({owner,key,path:next});
            } else if(value && typeof value==='object')visit(value,next);
        }
    }
    visit(book,[]);
    return result;
}
export function phrases(book) {
    return new Set(occurrences(book).keys());
}

const cleanText=value=>value.replace(/[\x00-\x1f\x7f-\x9f]+/g,' ').trim();
export const native=code=>localized(code,'Русский','English','Қазақша');

export function textContext(book,prior={},notice) {
    const dictionaries=Object.keys(book.translations||{});
    const script=/[ӘҒҚҢӨҰҮҺІ]/i.test(book.title)?'kk':/[а-яё]/i.test(book.title)?'ru':'en';
    const original=book.source_language||[script,'ru','en','kk'].find(code=>!dictionaries.includes(code));
    const targets=['en','ru','kk'].filter(code=>code!==original);
    const initial=[prior.target,language,...dictionaries].find(code=>targets.includes(code))||targets[0];
    const previous=new Map(), review=new Set();
    // Legacy projects have a flat map. Keep pending reviews distinct even
    // when an author edits the same source twice in different languages.
    const saved=book.translation_review||{}, pending={};
    for(const code of targets) {
        const pairs=book.translations?.[code]||{};
        const notes=typeof saved[code]==='object'?saved[code]:Object.fromEntries(
            Object.entries(saved).filter(([key,value])=>typeof value==='string'&&Object.hasOwn(pairs,key)));
        if(Object.keys(notes).length) pending[code]=notes;
    }
    function saveReview() {
        if(previous.size)pending[context.target]=Object.fromEntries(previous);
        else delete pending[context.target];
        if(Object.keys(pending).length)book.translation_review=pending;
        else delete book.translation_review;
    }
    const context={
        original, targets:targets.map(code=>[code,native(code)]),
        target:initial, mode:prior.mode||'source', occurrences:occurrences(book),
        source:(...words)=>localized(original,...words),
        previous,review, setTarget(code){
            if(!targets.includes(code))return;
            context.target=code;
            previous.clear(); review.clear();
            for(const [key,value] of Object.entries(pending[code]||{})) {
                previous.set(key,value); review.add(key);
            }
        },
        lookup(key) {
            const dictionary=book.translations?.[context.target];
            return dictionary && Object.hasOwn(dictionary,key)?dictionary[key]:'';
        },
        display(key) {
            return context.mode==='source'?key:context.lookup(key)||key;
        },
        accept(key) {
            previous.delete(key); review.delete(key);
            saveReview();
        },
        flag(key,old) {
            if(key===old)return context.accept(key);
            previous.set(key,old); review.add(key);
            saveReview();
        },
        write(key,value) {
            const lang=context.target;
            if(value) {
                book.translations??={};
                book.translations[lang]??=Object.create(null);
                Object.defineProperty(book.translations[lang],key,{value,enumerable:true,writable:true,configurable:true});
            } else if(book.translations?.[lang]) {
                delete book.translations[lang][key];
                if(!Object.keys(book.translations[lang]).length) delete book.translations[lang];
                if(!Object.keys(book.translations).length) delete book.translations;
            }
            context.accept(key);
        },
        rename(owner,key,value) {
            const old=owner[key]||'';
            if(old===value)return;
            if(value)owner[key]=value;
            else if(Array.isArray(owner))owner[key]='';
            else delete owner[key];
            // An empty source leaves its translation recoverable in Unused.
            // On collision use the destination's own wording, never overwrite
            // it or its earlier translation with an unrelated one.
            if(!value)return;
            const selected=context.target;
            for(const code of targets) {
                context.setTarget(code);
                context.renameTranslation(old,value);
            }
            context.setTarget(selected);
        },
        renameTranslation(old,value) {
            const translation=context.lookup(old), first=previous.get(old)||old;
            if(!translation)return;
            if(context.lookup(value)) {
                notice(tr('У этой фразы уже есть перевод. Оба перевода сохранены в словаре.',
                    'This phrase already has a translation. Both translations were kept in the dictionary.','Бұл сөйлемнің аудармасы бар. Екі аударма да сөздікте сақталды.'));
                return;
            }
            if(context.occurrences.get(value)?.length) {
                notice(tr('Эта фраза есть в других полях. Старый перевод остался в словаре.',
                    'Other fields use this phrase. The old translation is still in the dictionary.','Бұл сөйлем басқа өрістерде бар. Бұрынғы аударма сөздікте қалды.'));
                return;
            }
            context.write(value,translation);
            context.flag(value,first);
            if(context.occurrences.get(old)?.length===1)context.write(old,'');
        },
        reindex(){context.occurrences=occurrences(book)},
    };
    context.setTarget(initial);
    return context;
}

function proseField(ctx,owner,key,title) {
    const {text,changed}=ctx, target=native(text.target);
    const pair=text.mode==='both', translated=text.mode!=='source';
    const multiline=paragraphs.has(key);
    const source=()=>owner[key]||'';
    const input=props=>multiline?el('textarea',{...props,rows:key==='text'?3:2}):el('input',{type:'text',...props});
    const original=input({ariaLabel:title,value:source(),
        oninput:e=>ctx.preview(owner,key,cleanText(e.target.value),false),
        onchange:e=>{
            const value=cleanText(e.target.value);
            e.target.value=value;
            text.rename(owner,key,value);
            changed(false);
        }});
    const alternate=input({ariaLabel:title+' · '+target,lang:text.target,maxLength:512,
        oninput:e=>ctx.preview(owner,key,cleanText(e.target.value),true),
        onchange:e=>{
            const value=cleanText(e.target.value), from=source(), count=text.occurrences.get(from)?.length;
            if(!from)return;
            if(count>1 && value!==text.lookup(from) && !confirm(
                tr('Изменить общий перевод во всех полях? Вхождений — ','Change the shared translation in all fields? Occurrences — ','Ортақ аударманы барлық өрісте өзгерту керек пе? Қолданылуы — ')+count)) {
                sync(); ctx.preview(owner,key,text.lookup(from),true); return;
            }
            text.write(from,value);
            changed(false);
        }});
    const from=wrap('original',pair?el('small',{},tr('Оригинал','Original','Түпнұсқа')):null,original);
    const to=wrap('alternate',pair?el('small',{},target):null,alternate);
    const status=el('span',{className:'phrase-state'});
    const accept=btn(tr('Проверено','Approve','Тексерілді'),()=>{text.accept(source());changed(false)},'check','approve');
    const note=wrap('review-note',el('span'),accept);
    const controls=wrap('word-controls',from,translated?to:null);
    const holder=wrap('field words',row(el('span',{className:'caption'},title),status),controls,note);
    holder.owner=owner;
    holder.key=String(key);
    function sync() {
        const originalText=source(), value=text.lookup(originalText), count=text.occurrences.get(originalText)?.length||0;
        const pending=text.review.has(originalText);
        // Starting a new phrase always requires an original. No dictionary
        // entry can be created for an empty or omitted optional field.
        from.hidden=text.mode==='target' && !!originalText;
        to.hidden=!originalText;
        controls.classList.toggle('parallel',pair && !!originalText);
        holder.classList.toggle('paired',pair && !!originalText);
        alternate.value=value;
        alternate.placeholder=pair?tr('Введите перевод','Add a translation','Аударманы енгізіңіз'):originalText;
        let label=pending?tr('На проверку','Review','Тексеруге'):value?tr('Переведено','Translated','Аударылды'):tr('Без перевода','Missing','Аудармасы жоқ');
        if(count>1)label+=tr(' · Общий ×',' · Shared ×',' · Ортақ ×')+count;
        status.textContent=label;
        status.classList.toggle('pending',pending||!value);
        status.hidden=(!translated&&!pending)||!originalText;
        note.hidden=!pending||!translated;
        note.firstChild.textContent=tr('Было · ','Previously · ','Бұрын · ')+(text.previous.get(originalText)||'');
        if(text.mode==='target'&&!originalText)original.placeholder=tr('Сначала впишите оригинал','Enter the original first','Алдымен түпнұсқаны енгізіңіз');
    }
    holder.refresh=sync;
    sync();
    return holder;
}

export function translations(book,commit,context=textContext(book)) {
    const {occurrences,review,previous,lookup}=context, size=8;
    const labels={
        all:tr('Все фразы','All phrases','Барлық сөйлем'), missing:tr('Без перевода','Missing','Аудармасы жоқ'),review:tr('На проверку','Review','Тексеруге'),
        ready:tr('Переведено','Translated','Аударылды'),extra:tr('Вне текста','Unused','Мәтіннен тыс'),
    };
    const names={
        rooms:tr('Локация','Location','Мекен'),npcs:tr('Житель','Resident','Тұрғын'),items:tr('Предмет','Item','Зат'),
        enemies:tr('Противник','Enemy','Қарсылас'),roles:tr('Роль','Role','Рөл'),events:tr('Событие','Event','Оқиға'),
        rules:tr('Правило','Rule','Ереже'),companions:tr('Спутник','Companion','Серік'),notes:tr('Дневник','Journal','Күнделік'),
        quests:tr('Задание','Quest','Тапсырма'),endings:tr('Финал','Ending','Аяқталу'),decks:tr('Колода','Deck','Топтама'),
    };
    const fields=fieldTitles();
    function describe({path,key}) {
        if(path[2]==='factions')return fields.faction;
        if(path[2]==='people') {
            const npc=book.world.npcs?.find(entry=>entry.id===path[3]);
            return [names.npcs,npc?.name,fields[key]].filter(Boolean).join(' · ');
        }
        if(path[0]==='skills')return tr('Паспорт · Навык ','Overview · Skill ','Жоба · Дағды ')+(Number(key)+1);
        const route=[tr('Паспорт','Overview','Жоба туралы')];
        let node=book;
        for(const [index,step] of path.entries()) {
            node=node[step];
            const n=Number(path[index+1]);
            if(Object.hasOwn(names,step)&&Number.isInteger(n)) {
                const entry=node[n];
                route[0]=names[step]+' · '+(entry.name||entry.title||entry.label||String(n+1));
            }
            if(step==='actions')route.push(node[n]?.label||fields.action+' '+(n+1));
            if(step==='variants')route.push(tr('Вариант ','Variant ','Нұсқа ')+(n+1));
            if(step==='success')route.push(tr('Успех','Success','Сәтті'));
            if(step==='failure')route.push(tr('Провал','Failure','Сәтсіз'));
        }
        if(route.length===1 || key!=='text')route.push(fields[key]||fields.text);
        return route.join(' · ');
    }
    const fold=s=>s.toLowerCase().replaceAll('ё','е');
    // Reopened FQST files store fields in key order. Present the overview
    // first, then locations and characters, just like the editor's sidebar.
    const sections='title author blurb name skills roles rooms npcs people items enemies companions decks rules factions events quests notes endings'.split(' ');
    const rank=([,refs])=>{
        const path=refs[0].path;
        const index=sections.indexOf(path.find(part=>sections.includes(part)));
        return index<0?sections.length:index;
    };
    const contexts=new Map([...occurrences].sort((a,b)=>rank(a)-rank(b)).map(([key,refs])=>[key,refs.map(describe)]));
    const status=key=>!occurrences.has(key)?'extra':!lookup(key)?'missing':review.has(key)?'review':'ready';
    const keys=()=>[...new Set([...contexts.keys(),...Object.keys(book.translations?.[context.target]||{})])];
    const target=selector(context.targets,context.target,code=>{
        context.setTarget(code); draw(0);
    },null);
    target.ariaLabel=tr('Язык перевода','Target language','Аударма тілі');
    const source=el('strong'), summary=hint(''), count=el('strong'), bar=el('progress',{max:occurrences.size});
    const filter=selector(Object.entries(labels),'all',()=>draw(0),null);
    filter.ariaLabel=tr('Показать','Show','Көрсету');
    const search=el('input',{type:'search',placeholder:tr('Поиск по обоим языкам','Search both languages','Екі тілде іздеу'),oninput:()=>draw(0)});
    search.ariaLabel=tr('Поиск по оригиналу, переводу и месту действия','Search source, translation and context','Түпнұсқа, аударма мен мекен бойынша іздеу');
    const roll=wrap('phrases'), jump=btn(tr('Следующая без перевода','Next missing','Келесі аударылмаған сөйлем'),advance,'down','primary');
    jump.title+=' · Ctrl + Enter';
    let page=0, active, nextKey;
    const prev=btn(tr('Назад','Previous','Артқа'),()=>draw(page-1));
    // Completed rows may disappear from a filtered list on redraw. Follow
    // the next phrase so that finishing a page never skips a second page.
    const next=btn(tr('Дальше','Next','Әрі қарай'),()=>draw(page+1,nextKey));
    function stats() {
        const totals={all:0,ready:0,review:0,extra:0,missing:0};
        for(const key of keys()) {totals[status(key)]++;totals.all++}
        for(const option of filter.options)option.textContent=labels[option.value]+' · '+totals[option.value];
        count.textContent=labels.ready+' '+totals.ready+' / '+occurrences.size;
        bar.value=totals.ready;
        bar.ariaLabel=count.textContent;
        jump.disabled=!totals.missing;
        source.textContent=native(context.original)+' →';
    }
    function matches(key,q) {
        return !q||[key,lookup(key),previous.get(key)||'',...(contexts.get(key)||[])].some(s=>fold(s).includes(q));
    }
    function advance() {
        // Complete a filtered batch first. A second pass can leave the filter.
        const all=[...contexts.keys()], offset=all.indexOf(active)+1;
        const ordered=all.slice(offset).concat(all.slice(0,offset)).filter(key=>!lookup(key));
        if(!ordered.length)return;
        const q=fold(search.value.trim());
        const key=ordered.find(k=>matches(k,q))||ordered[0];
        if(!matches(key,q))search.value='';
        if(!['all','missing'].includes(filter.value))filter.value='missing';
        draw(0,key);
    }
    function places(key) {
        const refs=occurrences.get(key);
        if(!refs)return hint(tr('Оригинал удалён или изменён','Source removed or edited','Түпнұсқа жойылған не өзгерген'));
        const link=i=>{
            const label=contexts.get(key)[i];
            if(!context.openAt)return hint(label);
            const b=btn(label,()=>context.openAt(refs[i].path),'arrow','link',tr('Открыть · ','Open · ','Ашу · ')+label);
            b.replaceChild(el('span',{},label),b.lastChild);
            return b;
        };
        if(refs.length===1)return link(0);
        return details(tr('Общий перевод · ','Shared translation · ','Ортақ аударма · ')+refs.length,refs.map((_,i)=>link(i)));
    }
    function recover(key) {
        const holder=wrap('lex-recover');
        const reassign=btn(tr('Привязать к фразе','Reassign','Сөйлемге тіркеу'),()=>{
            const list=wrap('lex-choices');
            const query=el('input',{type:'search',placeholder:tr('Найти новый оригинал','Find new source','Жаңа түпнұсқаны табу'),oninput:choices});
            function choices() {
                const q=fold(query.value.trim());
                const missing=[...occurrences.keys()].filter(k=>!lookup(k)&&matches(k,q));
                list.replaceChildren(...missing.map(k=>btn(k,()=>{
                    // Only offer empty destinations. Preserve the original as
                    // context for the author's final check before publishing.
                    if(lookup(k)||!lookup(key))return choices();
                    context.write(k,lookup(key));context.flag(k,key);context.write(key,'');
                    commit();filter.value='review';search.value='';draw(0,k);
                },'arrow','link')));
                if(!missing.length)list.append(hint(tr('Нет подходящих фраз без перевода','No matching untranslated phrases','Аударылмаған тиісті сөйлем жоқ')));
            }
            holder.replaceChildren(query,list); choices();query.focus();
        },'arrow','link');
        const discard=btn(tr('Удалить','Delete','Жою'),()=>{
            if(confirm(tr('Удалить неиспользуемый перевод?','Delete this unused translation?','Қолданылмайтын аударма жойылсын ба?'))) {
                context.write(key,'');commit();draw(page);
            }
        },'close','flat');
        holder.append(line(reassign,discard));
        return holder;
    }
    function entry(key) {
        const state=el('span'),tools=wrap('lex-status',state);
        const original=wrap('lex-original',key);
        const place=wrap('lex-place',places(key));
        const approve=btn(tr('Проверено','Approve','Тексерілді'),()=>{
            context.accept(key);commit();refresh();stats();
        },'check','flat');
        const before=hint(tr('Было · ','Previously · ','Бұрын · ')+(previous.get(key)||''));
        function refresh() {
            const mode=status(key);
            state.textContent=labels[mode];state.className=mode;
            before.hidden=approve.hidden=mode!=='review';
        }
        tools.append(approve);refresh();
        if(!occurrences.has(key))return wrap('lex-row',place,tools,original,wrap('lex-original',lookup(key),recover(key)));
        const input=el('textarea',{rows:1,maxLength:512,value:lookup(key),lang:target.value,
            ariaLabel:tr('Перевод · ','Translation · ','Аударма · ')+key,placeholder:tr('Введите перевод','Add a translation','Аударманы енгізіңіз'),
            onfocus:()=>{active=key},
            onchange:()=>{
                input.value=cleanText(input.value);
                if(input.value===lookup(key))return;
                context.write(key,input.value);commit();refresh();stats();
            },
            onkeydown:e=>{
                if((e.ctrlKey||e.metaKey)&&e.key==='Enter'&&!e.isComposing) {
                    e.preventDefault();input.blur();advance();
                }
            }});
        return wrap('lex-row',place,tools,wrap('lex-source',original,before),input);
    }
    function draw(n,focus) {
        const q=fold(search.value.trim());
        const shown=keys().filter(key=>(filter.value==='all'||filter.value===status(key))&&matches(key,q));
        if(q) {
            // A location name may also occur in dozens of context links.
            // Prefer exact source/target matches, then mentions in the text.
            const relevance=key=>{
                const words=[fold(key),fold(lookup(key))];
                return words.includes(q)?0:words.some(s=>s.includes(q))?1:2;
            };
            shown.sort((a,b)=>relevance(a)-relevance(b));
        }
        const pages=Math.max(1,Math.ceil(shown.length/size));
        const index=shown.indexOf(focus);
        page=index<0?Math.min(Math.max(0,n),pages-1):Math.floor(index/size);
        prev.disabled=page===0;next.disabled=page+1===pages;
        const start=page*size;
        nextKey=shown[start+size];
        summary.textContent=shown.length?(start+1)+'–'+Math.min(shown.length,start+size)+' / '+shown.length:'0';
        roll.replaceChildren(...shown.slice(start,start+size).map(entry));
        if(!shown.length)roll.append(hint(tr('Подходящих фраз нет','No matching phrases','Тиісті сөйлем жоқ')));
        roll.scrollTop=0;active=undefined;
        stats();
        if(index>=0) {
            const item=roll.children[index-start];
            item.querySelector('textarea')?.focus({preventScroll:true});
            item.scrollIntoView({block:'nearest'});
        }
    }
    draw(0);
    return wrap('lex',
        wrap('lex-head',line(source,target),wrap('lex-meter',count,bar)),
        wrap('lex-search',search,filter,jump),roll,
        wrap('lex-foot',hint(tr('Ctrl + Enter — к следующей фразе без перевода','Ctrl + Enter to jump to the next missing translation','Ctrl + Enter — келесі аударылмаған сөйлемге')),
            line(prev,summary,next)));
}
