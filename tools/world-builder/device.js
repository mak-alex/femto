// Loaded only by the reader's hotspot. The editable model and undo history
// stay in this tab. All file decisions remain on the reader.
import {el,btn,wrap,line,row,hint,caption,language,tr} from './forms.js';

export function session({rpc,popup,dialog,load,loading,allowed,issues,project,saved,navigate,picture:renderPicture}) {
    let initialShelf;
    const initial=async()=>{
        initialShelf=await rpc('list');
        return rpc('new',{language});
    };
    const images=new Map();
    let queue=Promise.resolve();
    function picture(id) {
        const {sourceKey,art}=project();
        if(!id||!Object.hasOwn(art,id))return null;
        const key=JSON.stringify([sourceKey,id]);
        const holder=hint(tr('Загрузка иллюстрации…','Loading artwork…','Сурет жүктелуде…'));
        if(!images.has(key)) {
            // Coalesce repeated renders while editing. Fetch one bitmap at a
            // time, and skip queued work if the user switches projects.
            const task=queue.then(async()=>{
                if(sourceKey!==project().sourceKey)throw Error();
                const blob=await rpc('art',{sourceKey,id},true);
                if(blob.size!==8856)throw Error('PBM');
                return btoa(String.fromCharCode(...new Uint8Array(await blob.arrayBuffer())));
            });
            images.set(key,task);
            queue=task.catch(()=>images.delete(key));
        }
        images.get(key).then(b64=>holder.replaceChildren(renderPicture(b64)),()=>{
            holder.textContent=tr('Иллюстрация недоступна','Artwork unavailable','Сурет қолжетімсіз');
        });
        return holder;
    }

    // JSON export works without Wi-Fi, including after the session expires.
    function save() {
        const body=JSON.stringify(project().book,null,2)+'\n';
        const href=URL.createObjectURL(new Blob([body],{type:'application/json'}));
        el('a',{href,download:'folioink-world.json'}).click();
        setTimeout(()=>URL.revokeObjectURL(href),60000);
    }
    const download=()=>btn(tr('Скачать JSON','Download JSON','JSON жүктеу'),save,'save');
    const gameName=(title,number)=>title+(number?tr(' · Копия ',' · Copy ',' · Көшірме ')+number:'');
    function restore() {
        const input=el('input',{type:'file',accept:'.json,application/json'});
        input.onchange=()=>loading(async()=>{
            const file=input.files[0];
            if(!file||!allowed())return;
            if(file.size>2*1024*1024)throw Error('JSON > 2 MiB');
            const book=JSON.parse(await file.text());
            if(book?.format!==3||!Array.isArray(book.world?.rooms)||!Array.isArray(book.roles))
                throw Error(tr('Нужен исходник FQST 3','FQST 3 source required','FQST 3 түпнұсқасы қажет'));
            // Recover against the module ID and revision. Titles are editable
            // and two published copies can have identical prose and artwork.
            let original=project();
            if(original.book.id!==book.id||original.book.revision!==book.revision) {
                const {games}=await rpc('list');
                const match=games.find(g=>g.id===book.id&&g.revision===book.revision);
                if(match)original=await rpc('open',{sourceKey:match.sourceKey});
                else if(book.id==='story')original=await rpc('new',{language});
                else throw Error(tr('На карте нет исходной игры этой версии. Верните её на карту и откройте JSON снова.',
                    'The original game version is missing. Restore it to the card and reopen the JSON file.','Картада ойынның осы нұсқасы жоқ. Оны картаға қайтарып, JSON файлын қайта ашыңыз.'));
            }
            const {sourceKey,art}=original;
            load({book,sourceKey,art},false);
        });
        input.click();
    }
    function files() {
        const shelf=wrap('stack',hint(tr('Читаю карту…','Reading card…','Карта оқылуда…')));
        const create=btn(tr('Новая игра','New game','Жаңа ойын'),()=>{
            if(allowed())loading(async()=>load(await rpc('new',{language}),false));
        },'plus','primary');
        popup(tr('Игры на Picco','Games on Picco','Picco ойындары'),line(create,btn(tr('Открыть JSON','Open JSON','JSON ашу'),restore,'open')),
            hint(tr('В JSON хранятся тексты и правила. Иллюстрации подгружаются из исходной игры на карте.',
                'JSON contains text and rules. Artwork comes from the original game on the card.','JSON ішінде мәтіндер мен ережелер сақталады. Суреттер картадағы бастапқы ойыннан алынады.')),
            caption(tr('Модули FQST 3','FQST 3 modules','FQST 3 модульдері')),shelf);
        function render({games}) {
            shelf.replaceChildren(...games.map(g=>{
                const label=gameName(g.title,g.copy);
                const b=btn('',()=>{
                    if(allowed())loading(async()=>load(await rpc('open',{sourceKey:g.sourceKey})));
                },'book','item',label);
                b.classList.remove('square');
                b.append(el('span',{},label,el('small',{},g.author+' · '+tr('ред. ','rev. ','нұс. ')+g.revision)));
                b.classList.toggle('active',project().sourceKey===g.sourceKey);
                return b;
            }));
            if(!games.length)shelf.append(hint(tr('На карте нет доступных модулей. Создайте первую игру.',
                'No editable modules on the card yet. Create your first game.','Картада өңделетін модуль жоқ. Алғашқы ойынды жасаңыз.')));
        }
        if(initialShelf) {render(initialShelf);initialShelf=null}
        else loading(async()=>render(await rpc('list')));
    }
    function run(publish) {
        const found=issues();
        if(found.length) {
            popup(tr('Проверьте связи · ','Check links · ','Байланыстарды тексеріңіз · ')+found.length,
                found.slice(0,60).map(v=>btn(v.msg,()=>{dialog.close();navigate(v.k,v.i)},'arrow','link')));
            return;
        }
        const {sourceKey,book}=project();
        const submitted=publish?JSON.stringify(book):null;
        const action=publish?tr('Публикация','Publish','Жариялау'):tr('Проверка','Check','Тексеру');
        const message=hint(tr('Читалка проверяет мир и иллюстрации…','Checking world and artwork on the reader…','Құрылғы әлем мен суреттерді тексеріп жатыр…'));
        const controls=line(download());
        const name=caption(book.title);
        popup(action,name,message,controls);
        loading(async()=>{
            try {
                const result=await rpc(publish?'publish':'check',{sourceKey,book});
                if(publish) {
                    name.textContent=gameName(book.title,result.copy);
                    if(JSON.stringify(project().book)===submitted)saved();
                }
                message.className='success';
                message.textContent=publish?
                    tr('Новая игра на полке. Завершите сеанс Wi-Fi на Picco, чтобы сыграть.','The new game is on your shelf. End the Wi-Fi session on Picco to play.','Жаңа ойын сөреде. Ойнау үшін Picco құрылғысындағы Wi-Fi сеансын аяқтаңыз.') :
                    tr('Проверка пройдена · ','Checks passed · ','Тексерілді · ')+Math.ceil(result.size/1024)+tr(' КиБ',' KiB',' КиБ');
                if(!publish)controls.prepend(publishButton());
            } catch(error) {
                message.className='error';
                const rejected=tr('Проверьте проект. ','Check your project. ','Жобаны тексеріңіз. ');
                const lost=tr('Нет подтверждения от Picco. Скачайте JSON, чтобы сохранить правки. ',
                    'No confirmation from Picco. Download JSON to keep your changes. ','Picco растаған жоқ. Өзгерістерді сақтау үшін JSON жүктеңіз. ');
                const details=new Map([
                    ['128',tr('На полке уже 128 игр. Освободите место на карте.','The shelf already has 128 games. Free up space on the card.','Сөреде 128 ойын бар. Картадан орын босатыңыз.')],
                    ['sourceKey',tr('Исходная игра изменилась. Скачайте JSON и снова откройте игру.','The source game changed. Download JSON and reopen the game.','Бастапқы ойын өзгерді. JSON жүктеп, ойынды қайта ашыңыз.')],
                    ['translation',tr('Проверьте длину переводов. Максимум 512 символов на фразу.','Check translation length. Use up to 512 characters per phrase.','Аударма ұзындығын тексеріңіз. Бір сөйлемге ең көбі 512 таңба.')],
                ]);
                message.textContent=details.get(error.message)||((error instanceof TypeError?lost:rejected)+error.message);
            }
        });
    }
    function publishButton() {
        return btn(tr('На полку','Publish','Сөреге'),()=>{
            const info=tr('Ваша игра появится на карте с отдельными сохранениями. Исходная игра и прогресс сохранятся.',
                'This creates a game with separate saves. The original game and its progress stay intact.','Ойын жеке сақтауларымен картаға жазылады. Бастапқы ойын мен барысы сақталады.');
            const review=Object.values(project().book.translation_review||{}).reduce((n,v)=>n+(typeof v==='string'?1:Object.keys(v).length),0);
            popup(tr('Создать копию на Picco?','Create a copy on Picco?','Picco-да көшірме жасалсын ба?'),caption(project().book.title),
                el('p',{},info),
                review?hint(tr('Переводов на проверке · ','Translations awaiting review · ','Тексерілетін аудармалар · ')+review):null,
                row(download(),btn(tr('Создать копию','Create copy','Көшірме жасау'),()=>run(true),'check','primary')));
        },'pack','primary');
    }
    return {
        initial,files,picture,save,check:()=>run(false),
        filesButtons:()=>[btn(tr('Игры','Games','Ойындар'),files,'book','flat'),download()],
        toolsButtons:()=>[btn(tr('Проверить','Check','Тексеру'),()=>run(false),'check','flat'),publishButton()],
    };
}
