import { messages } from '../i18n/messages.ts'

export const skirmish = {
  title: 'Play Netrunner against AI',
  intro: 'Practice solo without an account. Select the lightbulb for a suggested move.',
  tips: [
    ['Choose a side', 'As Runner, attack servers to steal agendas. As Corp, protect your agendas until you can score them.'],
    ['Your first match', 'Under Format → Other rules, choose First game and apply the changes. Both System Gateway decks are ready. Play to 6 agenda points.'],
    ['Set the difficulty', 'Start on Easy. On Medium, the AI sets up plays. On Hard, it knows your decklist.'],
  ],
} as const

const [side, decks, skill] = skirmish.tips

export const skirmishLabels = messages({
  [skirmish.intro]: [
    'Practica en solitari sense compte. Selecciona la bombeta per veure una jugada suggerida.',
    'Übe allein ohne Konto. Wähle die Glühbirne, um dir einen Spielzug vorschlagen zu lassen.',
    'Practica en solitario sin crear una cuenta. Selecciona la bombilla para ver una jugada sugerida.',
    'Entraînez-vous en solo sans compte. Sélectionnez l’ampoule pour obtenir une suggestion de coup.',
    'Allenati in solitaria senza un account. Seleziona la lampadina per vedere una mossa consigliata.',
    'アカウントなしで一人で練習できます。電球のアイコンを選ぶと、おすすめの手が表示されます。',
    '계정 없이 혼자 연습할 수 있어요. 전구 아이콘을 누르면 추천 행동을 볼 수 있어요.',
    'Ćwicz solo bez konta. Wybierz ikonę żarówki, aby zobaczyć sugerowany ruch.',
    'Pratique solo sem criar uma conta. Selecione a lâmpada para ver uma sugestão de jogada.',
    'Тренируйтесь в одиночку без учётной записи. Нажмите на лампочку, чтобы увидеть рекомендуемый ход.',
    '无需账号即可单人练习。点击灯泡图标查看建议的行动。',
    '無需帳號即可單人練習。點選燈泡圖示查看建議的行動。',
  ],
  [side[0]]: [
    'Tria un bàndol', 'Wähle eine Seite', 'Elige un bando', 'Choisissez un camp', 'Scegli un ruolo', '陣営を選ぶ',
    '진영 선택', 'Wybierz stronę', 'Escolha um lado', 'Выберите сторону', '选择阵营', '選擇陣營',
  ],
  [side[1]]: [
    'Com a Runner, ataca servidors per furtar plans. Com a Corp, protegeix els teus plans fins que els puguis puntuar.',
    'Als Runner greifst du Server an, um Agenden zu stehlen. Als Konzern schützt du deine Agenden, bis du damit Punkte erzielen kannst.',
    'Como Runner, ataca servidores para robar planes. Como Corp, protege tus planes hasta poder puntuarlos.',
    'Avec le Runner, attaquez les serveurs pour voler des projets. Avec la Corpo, protégez vos projets jusqu’à pouvoir les finaliser.',
    'Come Runner, attacca i server per rubare gli obiettivi. Come Corp, proteggi i tuoi obiettivi finché non puoi riscuoterli.',
    'ランナーはサーバーを攻撃して計画書を盗みます。コーポは計画書を守りながら得点を目指します。',
    '러너는 서버를 공격해 아젠다를 훔쳐요. 기업은 아젠다로 득점할 때까지 아젠다를 지켜요.',
    'Jako Runner atakuj serwery, by kraść projekty. Jako Korpo chroń swoje projekty, aż uda ci się je zrealizować.',
    'Como Runner, ataque servidores para roubar agendas. Como Corp, proteja suas agendas até poder pontuá-las.',
    'За Бегущего атакуйте серверы и крадите проекты. За Корп защищайте проекты, пока не сможете их засчитать.',
    '潜袭者攻击服务器来窃取议案。公司保护自己的议案，直到可以用它们得分。',
    '潛襲者攻擊伺服器來竊取議案。公司保護自己的議案，直到可以用它們得分。',
  ],
  [decks[0]]: [
    'La teva primera partida', 'Deine erste Partie', 'Tu primera partida', 'Votre première partie', 'La tua prima partita', '最初の対戦',
    '첫 대전', 'Twoja pierwsza partia', 'Sua primeira partida', 'Ваша первая партия', '第一局', '第一局',
  ],
  [decks[1]]: [
    'A Format → Altres regles, tria «Primera partida» i aplica els canvis. Les dues baralles de System Gateway ja estan preparades. Juga fins a 6 punts de pla.',
    'Wähle unter Format → Andere Regeln „Erste Partie“ und dann „Übernehmen“. Beide Decks aus System Gateway sind spielbereit. Wer zuerst 6 Agendapunkte hat, gewinnt.',
    'En Formato → Otras reglas, elige «Primera partida» y aplica los cambios. Los dos mazos de System Gateway ya están listos. Juega a 6 puntos de plan.',
    'Dans Format → Autres règles, choisissez « Première partie » puis « Appliquer ». Les deux decks de System Gateway sont prêts. Jouez jusqu’à 6 points de projet.',
    'In Formato → Altre regole, scegli «Prima partita» e applica le modifiche. Entrambi i mazzi di System Gateway sono pronti. Gioca fino a 6 punti obiettivo.',
    '「フォーマット」→「他のルール」で「初めての対戦」を選び、変更を適用します。両陣営のSystem Gatewayデッキが用意され、計画ポイント6点先取で対戦します。',
    '형식 → 다른 규칙에서 ‘첫 게임’을 선택하고 변경 사항을 적용하세요. 두 진영의 System Gateway 덱이 준비돼 있어요. 아젠다 점수 6점을 먼저 얻으면 승리해요.',
    'W menu Format → Inne zasady wybierz „Pierwsza gra”, a potem „Zastosuj”. Obie talie z System Gateway są gotowe. Graj do 6 punktów projektów.',
    'Em Formato → Outras regras, escolha “Primeira partida” e aplique as alterações. Os dois baralhos de System Gateway estão prontos. Jogue até 6 pontos de agenda.',
    'В меню «Формат» → «Другие правила» выберите «Первая партия» и нажмите «Применить». Обе колоды System Gateway готовы. Играйте до 6 очков проектов.',
    '在“赛制”→“其他规则”中选择“首场对局”并应用更改。双方的《核心网关》牌组都已备好，议案分数先达到6分的一方获胜。',
    '在「賽制」→「其他規則」中選擇「首場對局」並套用變更。雙方的《核心網關》牌組都已備好，議案分數先達到6分的一方獲勝。',
  ],
  [skill[0]]: [
    'Tria la dificultat', 'Wähle den Schwierigkeitsgrad', 'Elige la dificultad', 'Réglez la difficulté', 'Scegli la difficoltà', '難易度を選ぶ',
    '난이도 선택', 'Ustaw poziom trudności', 'Escolha a dificuldade', 'Выберите сложность', '设置难度', '設定難度',
  ],
  [skill[1]]: [
    'Comença amb «Fàcil». A «Mitjà», la IA prepara jugades. A «Difícil», coneix la llista de cartes de la teva baralla.',
    'Beginne mit „Leicht“. Auf „Mittel“ bereitet die KI Spielzüge vor. Auf „Schwer“ kennt sie deine Deckliste.',
    'Empieza en «Fácil». En «Medio», la IA prepara jugadas. En «Difícil», conoce la lista de cartas de tu mazo.',
    'Commencez en « Facile ». En « Moyen », l’IA prépare ses coups. En « Difficile », elle connaît la liste des cartes de votre deck.',
    'Inizia da «Facile». A livello «Medio» l’IA prepara le giocate. A livello «Difficile» conosce la lista delle carte del tuo mazzo.',
    'まずは「初級」から。「中級」のAIは次の手に備えます。「上級」のAIはあなたのデッキリストを知っています。',
    '‘쉬움’부터 시작하세요. ‘보통’에서는 AI가 다음 수를 준비해요. ‘어려움’에서는 AI가 내 덱 목록을 알아요.',
    'Zacznij od poziomu „Łatwy”. Na poziomie „Średni” SI przygotowuje zagrania. Na poziomie „Trudny” zna listę kart w twojej talii.',
    'Comece no “Fácil”. No “Médio”, a IA prepara jogadas. No “Difícil”, ela conhece a lista de cartas do seu baralho.',
    'Начните с уровня «Легко». На уровне «Средне» ИИ готовит комбинации. На уровне «Сложно» он знает состав вашей колоды.',
    '先从“简单”开始。在“中等”难度下，电脑会为后续行动做准备。在“困难”难度下，电脑知道你的牌组清单。',
    '先從「簡單」開始。在「中等」難度下，電腦會為後續行動做準備。在「困難」難度下，電腦知道你的牌組清單。',
  ],
})
