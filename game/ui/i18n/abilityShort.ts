import { messages } from './messages.ts'

// Whole translations for structured buttons. Other surfaces, including
// older recordings, keep the full wording. Keep the same argument slots.
export const shortClauses = new Map([
  ['Trashed after the last power counter', 'Trashed when empty'],
  ['Place 3 advancement counters on 1 installed piece of ice', 'Place 3 advancements on ice'],
  ['Remove this operation from the game.', 'Remove from game'],
  ['Spend {0} advancement counters', '{0} advancement'],
])
export const abilityShort = messages({
  'Program or hardware': [
    'Programa o maquinari', 'Programm oder Hardware', 'Programa o hardware', 'Programme ou matériel',
    'Programma o hardware', 'プログラムかハードウェア', '프로그램 또는 하드웨어', 'Program lub sprzęt',
    'Programa ou hardware', 'Программа или устройство', '程序或硬件', '程式或硬體',
  ],
})

function short(full: string, key: string, row: typeof abilityShort[string]) {
  shortClauses.set(full, key)
  abilityShort[key] = row
}

// ca, de, es, fr, it, ja, ko, pl, pt, ru, zh-Hans, zh-Hant
short('Trash a card from the grip', 'Trash 1 from grip', [
  'Destrueix 1 de l’empunyadura', '1 aus dem Griff zerstören', 'Destruye 1 de la empuñadura', 'Effacer 1 carte de la main',
  'Elimina 1 dal grip', 'グリップから1枚トラッシュ', '그립에서 1장 폐기', 'Skasuj 1 z garści',
  'Exclua 1 da mão', 'Снести 1 с руки', '销毁操控器中1张牌', '銷毀操作器中1張牌',
])
short('Spend and regain {0}', '{0} (refunded)', [
  '{0} (reemborsat)', '{0} (zurückerstattet)', '{0} (reembolsado)', '{0} (remboursé)',
  '{0} (rimborsato)', '{0}消費後に回復', '{0} 사용 후 회복', '{0} ze zwrotem',
  '{0} (reembolsado)', '{0} с возвратом', '{0}用后返还', '{0}用後返還',
])
short('Choose a program or hardware from your grip.', 'Program or hardware from grip', [
  'Programa o maquinari de l’empunyadura', 'Programm oder Hardware aus dem Griff', 'Programa o hardware de la empuñadura',
  'Programme ou matériel de la main', 'Programma o hardware dal grip', 'グリップのプログラムかハードウェア',
  '그립의 프로그램 또는 하드웨어', 'Program lub sprzęt z garści', 'Programa ou hardware da mão',
  'Программа или устройство с руки', '操控器中的程序或硬件', '操作器中的程式或硬體',
])
short('Choose any number from your grip. They stay uninstalled.', 'Any number from grip · Uninstalled', [
  'Tants com vulguis de l’empunyadura · Sense instal·lar', 'Beliebig viele aus dem Griff · Nicht installiert',
  'Cualquier cantidad de la empuñadura · Sin instalar', 'Autant que voulu de la main · Non installés',
  'Quanti vuoi dal grip · Non installati', 'グリップから任意枚数・未インストール',
  '그립에서 원하는 만큼 · 미설치', 'Dowolna liczba z garści · Bez instalacji',
  'Quantos quiser da mão · Sem instalar', 'Сколько угодно с руки · Без установки', '操控器中任意张·不安装', '操作器中任意張·不安裝',
])
short('If it’s a program or hardware, you may pay to install it.', 'May pay to install if program or hardware', [
  'Programa o maquinari? Pots pagar per instal·lar-lo', 'Programm oder Hardware? Installation gegen Zahlung möglich',
  '¿Programa o hardware? Puedes pagar para instalarlo', 'Programme ou matériel ? Installation payante possible',
  'Programma o hardware? Puoi pagare per installarlo', 'プログラムかハードウェアなら有料でインストール可',
  '프로그램이나 하드웨어면 비용 지불 후 설치 가능', 'Program lub sprzęt? Możesz zapłacić za instalację',
  'Programa ou hardware? Pode pagar para instalar', 'Программу или устройство можно установить за плату',
  '若为程序或硬件，可付费安装', '若為程式或硬體，可付費安裝',
])
short('If this run succeeds, you may shuffle a copy from your heap into your stack when it ends.',
  'After a successful run, may shuffle a copy from heap into stack', [
  'Al final d’una incursió reeixida pots barrejar una còpia de la pila dins el muntó',
  'Nach erfolgreichem Run darfst du eine Kopie aus der Ablage in den Stapel mischen',
  'Al acabar una incursión exitosa puedes barajar una copia de la pila en el montón',
  'En fin de piratage réussi, vous pouvez mélanger une copie du tas à la pile',
  'A fine incursione riuscita puoi rimescolare una copia dall’heap nello stack',
  'ラン成功後、終了時にヒープの同名1枚をスタックに混ぜてもよい',
  '성공한 런 종료 시 힙의 사본 1장을 스택에 섞어 넣을 수 있음',
  'Po udanym włamie możesz wtasować kopię ze sterty do stosu',
  'No fim de um corre bem-sucedido, pode embaralhar uma cópia da lixeira na pilha',
  'В конце успешного забега можно замешать копию из сброса в стек',
  '成功潜袭结束时，可将堆阵中1张同名牌洗入存储栈', '成功潛襲結束時，可將堆陣中1張同名牌洗入儲存棧',
])
short('When your turn begins, take 1[credit] from this resource.', 'Take 1₡ here at your turn start', [
  'Agafa 1₡ d’aquí en començar el teu torn', 'Zu deinem Zugbeginn 1₡ von hier nehmen',
  'Toma 1₡ de aquí al empezar tu turno', 'Prenez 1₡ ici en début de votre tour',
  'Prendi 1₡ da qui a inizio turno', '自分のターン開始時にここから1₡取る',
  '내 차례 시작 시 여기서 1₡ 가져오기', 'Na początku swojej tury weź stąd 1₡',
  'Pegue 1₡ daqui no início do seu turno', 'В начале своего хода возьмите отсюда 1₡',
  '自己回合开始时从此拿取1₡', '自己回合開始時從此拿取1₡',
])
short('Set aside stack cards faceup until {0} match. You may install 1 of them for free. Shuffle the rest back.',
  'Set aside faceup from stack until {0} match. May install 1 free. Shuffle the rest back.', [
  'Aparta cartes del muntó de cara enlaire fins a trobar-ne {0}. Pots instal·lar-ne 1 gratis. Barreja la resta al muntó.',
  'Vom Stapel offen beiseitelegen bis zu {0} Treffern. Optional 1 gratis installieren. Rest zurückmischen.',
  'Aparta cartas del montón boca arriba hasta hallar {0}. Puedes instalar 1 gratis. Baraja el resto en el montón.',
  'Écartez face visible de la pile jusqu’à {0} du type choisi. Installation gratuite de 1 possible. Remélangez le reste.',
  'Metti da parte carte scoperte dallo stack fino a {0} corrispondenze. Puoi installarne 1 gratis. Rimescola le altre.',
  'スタックから指定タイプが{0}枚出るまで表向きで脇に置く。1枚無料でインストール可。残りは混ぜて戻す。',
  '일치하는 {0}장이 나올 때까지 스택에서 앞면으로 따로 두기. 1장 무료 설치 가능. 나머지는 다시 섞기.',
  'Odkładaj odkryte karty ze stosu, aż {0} pasują. Możesz zainstalować 1 za darmo. Wtasuj resztę.',
  'Separe cartas da pilha viradas para cima até achar {0}. Pode instalar 1 grátis. Embaralhe o resto de volta.',
  'Откладывайте из стека в открытую до {0} совпадений. Можно установить 1 бесплатно. Замешайте остальные обратно.',
  '从存储栈正面移出放在一旁，直到有{0}张符合类型。可免费安装1张，其余洗回。', '從儲存棧正面移出放在一旁，直到有{0}張符合類型。可免費安裝1張，其餘洗回。',
])
short('You may install 1 program or virtual resource for {0}₡ less. Shuffle {1} back. Remove the rest from the game.',
  'May install 1 program or virtual resource (−{0}₡). Shuffle {1} back. Remove the rest from game.', [
  'Pots instal·lar 1 programa o recurs virtual (−{0}₡). Barreja’n {1} al muntó. Retira la resta de la partida.',
  'Optional 1 Programm oder virtuelle Ressource installieren (−{0}₡). {1} zurückmischen. Rest aus dem Spiel entfernen.',
  'Puedes instalar 1 programa o recurso virtual (−{0}₡). Baraja {1} en el montón. Retira el resto de la partida.',
  'Installation possible de 1 programme ou ressource virtuelle (−{0}₡). Remélangez {1} cartes. Retirez le reste de la partie.',
  'Puoi installare 1 programma o risorsa virtuale (−{0}₡). Rimescola {1} carte. Rimuovi il resto dal gioco.',
  'プログラムか仮想リソース1枚をインストール可（−{0}₡）。{1}枚を混ぜて戻し、残りはゲームから除外。',
  '프로그램 또는 가상체 리소스 1장 설치 가능(−{0}₡). {1}장은 다시 섞고 나머지는 게임에서 제거.',
  'Możesz zainstalować 1 program lub wirtualny zasób (−{0}₡). Wtasuj {1} karty. Resztę usuń z gry.',
  'Pode instalar 1 programa ou recurso virtual (−{0}₡). Embaralhe {1} de volta. Remova o resto do jogo.',
  'Можно установить 1 программу или виртуальный ресурс (−{0}₡). Замешайте {1} обратно. Остальные удалите из игры.',
  '可安装1个程序或虚拟资源（−{0}₡）。洗回{1}张，其余移出游戏。', '可安裝1個程式或虛擬資源（−{0}₡）。洗回{1}張，其餘移出遊戲。',
])
short('Trash 1 rezzed bioroid card in the root of or protecting the attacked server',
  'Trash 1 rezzed bioroid at attacked server (root or ice)', [
  'Destrueix 1 bioroid executat al servidor atacat (arrel o gel)', 'Am angegriffenen System 1 geladenen Bioroid zerstören (Wurzel oder ICE)',
  'Destruye 1 bioroide ejecutado del servidor atacado (raíz o hielo)', 'Effacez 1 bioroïde activé du serveur attaqué (racine ou glace)',
  'Elimina 1 bioroide materializzato del server attaccato (root o ICE)', '攻撃先のレゾ済みバイオロイド1枚をトラッシュ（ルートかアイス）',
  '공격 서버의 레즈된 바이오로이드 1장 폐기 (루트 또는 아이스)', 'Skasuj na atakowanym serwerze 1 aktywowanego bioroida (katalog główny lub lód)',
  'Exclua 1 bioroide acionado no servidor atacado (raiz ou gelo)', 'Снести 1 развёрнутого биороида у атакуемого сервера (корень или лёд)',
  '销毁被攻击服务器1张已激活的生化人（根目录或防火墙）', '銷毀受攻擊伺服器1張已啟動的生化人（根目錄或防火牆）',
])
short('Swap 1 card from HQ with 1 card in the root of or protecting the attacked server',
  'Swap 1 from HQ with 1 at attacked server (root or ice)', [
  'Intercanvia 1 de la SC per 1 del servidor atacat (arrel o gel)', '1 aus dem HQ mit 1 am angegriffenen System tauschen (Wurzel oder ICE)',
  'Cambia 1 de la SC por 1 del servidor atacado (raíz o hielo)', 'Échangez 1 carte du QG et 1 du serveur attaqué (racine ou glace)',
  'Scambia 1 carta del QG con 1 del server attaccato (root o ICE)', 'HQの1枚と攻撃先の1枚を交換（ルートかアイス）',
  'HQ 1장과 공격 서버 1장 교환 (루트 또는 아이스)', 'Zamień 1 kartę z KG z 1 na atakowanym serwerze (katalog główny lub lód)',
  'Troque 1 do QG por 1 do servidor atacado (raiz ou gelo)', 'Обменять 1 карту из HQ на 1 у атакуемого сервера (корень или лёд)',
  '总部与被攻击服务器各选1张互换（根目录或防火墙）', '總部與受攻擊伺服器各選1張互換（根目錄或防火牆）',
])
short('Host 1 installed trojan program on a piece of ice protecting the attacked server',
  'Host 1 installed trojan on ice at attacked server', [
  'Allotja 1 troià instal·lat sobre un gel del servidor atacat', '1 installierten Trojaner auf eine ICE des angegriffenen Systems legen',
  'Aloja 1 troyano instalado en un hielo del servidor atacado', 'Hébergez 1 trojan installé sur une glace du serveur attaqué',
  'Ospita 1 trojan installato su un ICE del server attaccato', '攻撃先のアイスにインストール済みトロイ1枚を搭載',
  '공격 서버 아이스에 설치된 트로이 목마 1장 호스트', 'Umieść 1 zainstalowanego trojana na lodzie atakowanego serwera',
  'Hospede 1 trojan instalado num gelo do servidor atacado', 'Разместить 1 установленного трояна на льду у атакуемого сервера',
  '将1个已安装木马附载到被攻击服务器的防火墙上', '將1個已安裝木馬附載到受攻擊伺服器的防火牆上',
])
short('Choose another card you can advance in this server’s root.', 'Another advanceable card in this root', [
  'Una altra carta que puguis avançar en aquesta arrel', 'Andere entwickelbare Karte in dieser Wurzel',
  'Otra carta que puedas avanzar en esta raíz', 'Autre carte avançable à cette racine',
  'Un’altra carta che può progredire in questa root', 'このルートの他のアドバンス可能なカード',
  '이 루트의 발전 가능한 다른 카드', 'Inna rozwijalna karta w tym katalogu głównym',
  'Outra carta que possa avançar nesta raiz', 'Другая продвигаемая карта в этом корне',
  '此根目录中另一张可推进的牌', '此根目錄中另一張可推進的牌',
])
short('Choose a card in this server’s root or protecting it.', 'This server’s root or ice', [
  'Arrel o gel d’aquest servidor', 'Wurzel oder ICE dieses Systems', 'Raíz o hielo de este servidor',
  'Racine ou glace de ce serveur', 'Root o ICE di questo server', 'このサーバーのルートかアイス',
  '이 서버의 루트 또는 아이스', 'Katalog główny lub lód tego serwera', 'Raiz ou gelo deste servidor',
  'Корень или лёд этого сервера', '本服务器的根目录或防火墙', '本伺服器的根目錄或防火牆',
])
short('Reveal 1 card from the grip at random or the top card of the stack', 'Reveal 1 random card from grip or top of stack', [
  'Revela 1 a l’atzar de l’empunyadura o la primera del muntó', '1 zufällige Karte aus dem Griff oder oberste des Stapels aufdecken',
  'Revela 1 al azar de la empuñadura o la primera del montón', 'Révélez 1 carte au hasard de la main ou la première de la pile',
  'Rivela 1 carta a caso dal grip o la prima dello stack', 'グリップから無作為に1枚かスタックの一番上を公開',
  '그립에서 무작위 1장 또는 스택 맨 위 공개', 'Ujawnij losową kartę z garści lub wierzch stosu',
  'Revele 1 aleatória da mão ou a do topo da pilha', 'Показать случайную карту с руки или верхнюю из стека',
  '展示操控器中随机1张牌或存储栈顶牌', '展示操作器中隨機1張牌或儲存棧頂牌',
])
short('Install and rez 1 card from HQ, paying a total of 5₡ less', 'Install and rez 1 from HQ (−5₡ total)', [
  'Instal·la i executa 1 de la SC (−5₡ en total)', '1 aus dem HQ installieren und laden (insgesamt −5₡)',
  'Instala y ejecuta 1 de la SC (−5₡ en total)', 'Installez et activez 1 carte du QG (−5₡ au total)',
  'Installa e materializza 1 dal QG (−5₡ in totale)', 'HQから1枚インストールしレゾ（合計−5₡）',
  'HQ에서 1장 설치 후 레즈 (총 −5₡)', 'Zainstaluj i aktywuj 1 z KG (łącznie −5₡)',
  'Instale e acione 1 do QG (−5₡ no total)', 'Установить и развернуть 1 карту из HQ (всего −5₡)',
  '从总部安装并激活1张牌（共减5₡）', '從總部安裝並啟動1張牌（共減5₡）',
])
short('Place 2 advancement counters on 1 installed card that you can advance',
  'Place 2 advancements on 1 advanceable installed card', [
  'Posa 2 avançaments en 1 carta instal·lada que puguis avançar', '2 Entwicklungen auf 1 installierte entwickelbare Karte legen',
  'Pon 2 avances en 1 carta instalada que puedas avanzar', 'Placez 2 avancements sur 1 carte installée avançable',
  'Metti 2 progressi su 1 carta installata che può progredire', 'インストール済みのアドバンス可能な1枚にアドバンス2個配置',
  '발전 가능한 설치 카드 1장에 발전 2개 놓기', 'Połóż 2 znaczniki rozwoju na 1 rozwijalnej zainstalowanej karcie',
  'Coloque 2 avanços em 1 carta instalada que possa avançar', 'Положить 2 продвижения на 1 продвигаемую установленную карту',
  '在1张已安装且可推进的牌上放2枚推进', '在1張已安裝且可推進的牌上放2枚推進',
])
short('The Runner can’t steal or trash copies of this card for the rest of the run.',
  'Runner can’t steal or trash its copies this run', [
  'El Runner no pot robar ni destruir còpies en aquesta incursió', 'Runner kann in diesem Run keine Kopie stehlen oder zerstören',
  'El Runner no puede robar ni destruir copias en esta incursión', 'Le Runner ne peut voler ni effacer de copie durant ce piratage',
  'Il Runner non può rubare o eliminare copie in questa incursione', 'このラン中ランナーは同名カードを盗めずトラッシュも不可',
  '이번 런에 러너는 사본 훔치기나 폐기 불가', 'Runner nie może ukraść ani skasować kopii w tym włamie',
  'Runner não pode roubar nem excluir cópias neste corre', 'Бегущий не может украсть или снести копии в этом забеге',
  '本次潜袭中潜袭者不能窃取或销毁同名牌', '本次潛襲中潛襲者不能竊取或銷毀同名牌',
])
short('Reveal and shuffle up to {0} facedown cards from Archives into R&D. You may place 1 advancement counter per agenda.',
  'Reveal up to {0} facedown in Archives. Shuffle into R&D. May place 1 advancement per agenda.', [
  'Revela fins a {0} de cara avall als Arxius. Barreja-les a R+D. Pots posar 1 avançament per pla.',
  'Bis zu {0} verdeckte Karten im Archiv aufdecken und in F&E mischen. Optional 1 Entwicklung je Agenda platzieren.',
  'Revela hasta {0} boca abajo en Archivos. Barájalas en I+D. Puedes poner 1 avance por plan.',
  'Révélez jusqu’à {0} cartes cachées des Archives. Mélangez-les à R&D. Placement de 1 avancement par projet possible.',
  'Rivela fino a {0} coperte negli Archivi. Mescolale nella R&S. Puoi mettere 1 progresso per obiettivo.',
  'アーカイブの裏向き最大{0}枚を公開しR&Dに混ぜる。計画書1枚につきアドバンス1個配置可。',
  '기록보관소의 뒷면 최대 {0}장 공개 후 R&D에 섞기. 아젠다당 발전 1개 놓기 가능.',
  'Ujawnij do {0} zakrytych kart w Archiwum. Wtasuj do DBR. Możesz położyć 1 znacznik rozwoju za projekt.',
  'Revele até {0} viradas para baixo nos Arquivos. Embaralhe em P&D. Pode colocar 1 avanço por agenda.',
  'Показать до {0} закрытых карт из Архивов и замешать в R&D. Можно положить 1 продвижение за проект.',
  '展示档案库中至多{0}张背面牌并洗入研发中心。每张议案可放1枚推进。',
  '展示檔案庫中至多{0}張背面牌並洗入研發中心。每張議案可放1枚推進。',
])
short('Search R&D for up to 1 barrier and up to 1 sentry and reveal them',
  'Find and reveal from R&D · 0–1 barrier, 0–1 sentry', [
  'Busca i revela de R+D · 0–1 barrera, 0–1 sentinella', 'In F&E suchen und aufdecken · 0–1 Barriere, 0–1 Wächter',
  'Busca y revela de I+D · 0–1 barrera, 0–1 centinela', 'Cherchez et révélez de R&D · 0–1 barrière, 0–1 sentinelle',
  'Cerca e rivela dalla R&S · 0–1 barrier, 0–1 sentry', 'R&Dからバリアとセントリー各最大1枚を探して公開',
  'R&D에서 방벽과 파수를 각 최대 1장 찾아 공개', 'Wyszukaj i ujawnij z DBR · 0–1 bariery, 0–1 strażnika',
  'Busque e revele de P&D · 0–1 barreira, 0–1 sentinela', 'Найти и показать из R&D · 0–1 барьер, 0–1 страж',
  '从研发中心搜寻并展示屏障、警报各至多1张', '從研發中心搜尋並展示屏障、警報各至多1張',
])
short('Install up to {0} cards from HQ. You may then play 1 operation from HQ.',
  'Install up to {0} from HQ, then may play 1 operation from HQ', [
  'De la SC, instal·la’n fins a {0} i després pots jugar 1 operació',
  'Aus dem HQ bis zu {0} installieren, dann optional 1 Operation spielen',
  'De la SC, instala hasta {0} y luego puedes jugar 1 operación',
  'Du QG, installez jusqu’à {0} cartes, puis vous pouvez jouer 1 opération',
  'Dal QG installa fino a {0} carte, poi puoi giocare 1 operazione',
  'HQから最大{0}枚インストール後、HQの任務1枚をプレイ可',
  'HQ에서 최대 {0}장 설치 후 HQ의 운영 1장 플레이 가능',
  'Z KG zainstaluj do {0} kart, potem możesz zagrać 1 operację',
  'Do QG, instale até {0} cartas, depois pode jogar 1 operação',
  'Из HQ установите до {0} карт, затем можно сыграть 1 операцию из HQ',
  '从总部安装至多{0}张，然后可从总部打出1个事务', '從總部安裝至多{0}張，然後可從總部打出1個指令',
])
short('{0}₡ to use the ability + {1}₡ to install.', '{0}₡ ability + {1}₡ install', [
  '{0}₡ habilitat + {1}₡ instal·lació', '{0}₡ Fähigkeit + {1}₡ Installation',
  '{0}₡ capacidad + {1}₡ instalación', '{0}₡ capacité + {1}₡ installation',
  '{0}₡ abilità + {1}₡ installazione', '能力{0}₡＋インストール{1}₡',
  '능력 {0}₡ + 설치 {1}₡', '{0}₡ zdolność + {1}₡ instalacja',
  '{0}₡ habilidade + {1}₡ instalação', '{0}₡ способность + {1}₡ установка',
  '能力{0}₡＋安装{1}₡', '能力{0}₡＋安裝{1}₡',
])
