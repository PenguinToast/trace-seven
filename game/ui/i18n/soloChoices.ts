import { messages } from './messages.ts'

// ca, de, es, fr, it, ja, ko, pl, pt, ru, zh-Hans, zh-Hant
export const soloChoices = messages({
  'Fix move #{n} first.': [
    'Corregeix primer la jugada {n}.', 'Korrigiere zuerst Zug Nr. {n}.', 'Corrige primero la jugada {n}.',
    'Corrigez d’abord le coup n° {n}.', 'Correggi prima la mossa n. {n}.', '先に手順 #{n} を修正してください。',
    '먼저 {n}번째 수를 수정하세요.', 'Najpierw popraw ruch nr {n}.', 'Corrija primeiro a jogada {n}.',
    'Сначала исправьте ход № {n}.', '请先修正第 {n} 步。', '請先修正第 {n} 步。',
  ],
  'Copy limit reached for {card} ({n})': [
    'Límit de còpies de {card} assolit ({n})', 'Maximale Anzahl von {card} erreicht ({n})', 'Límite de copias de {card} alcanzado ({n})',
    'Limite d’exemplaires de {card} atteinte ({n})', 'Raggiunto il limite di copie di {card} ({n})', '{card}の上限（{n}枚）に達しました',
    '{card} 카드 수 한도({n}장)에 도달했습니다', 'Osiągnięto limit kopii {card} ({n})', 'Limite de cópias de {card} atingido ({n})',
    'Достигнут лимит копий {card} ({n})', '{card}已达数量上限（{n} 张）', '{card}已達數量上限（{n} 張）',
  ],
  Number: ['Número', 'Nummer', 'Número', 'Numéro', 'Numero', '番号', '번호', 'Numer', 'Número', 'Номер', '号码', '號碼'],
  Audio: ['Àudio', 'Aufnahme', 'Audio', 'Audio', 'Audio', '音声', '음성', 'Dźwięk', 'Áudio', 'Запись', '录音', '錄音'],
  'Active player': [
    'Jugador actiu', 'Am Zug', 'Jugador activo', 'Joueur actif', 'Giocatore attivo', '手番のプレイヤー',
    '차례인 플레이어', 'Aktywny gracz', 'Jogador ativo', 'Чей ход', '当前回合方', '目前回合方',
  ],
  'All windows': [
    'Totes les finestres', 'Alle Zeitfenster', 'Todas las ventanas', 'Toutes les fenêtres', 'Tutte le finestre', '全ウィンドウ',
    '모든 타이밍 창', 'Wszystkie okna', 'Todas as janelas', 'Все окна', '所有时机窗口', '所有時機窗口',
  ],
  'Adds deck options': [
    'Noves opcions per a la baralla', 'Neue Deckoptionen', 'Nuevas opciones para el mazo', 'Nouvelles options pour le deck',
    'Nuove opzioni per il mazzo', 'デッキに追加できるカード', '덱에 넣을 수 있는 카드', 'Nowe opcje do talii',
    'Novas opções para o baralho', 'Новые карты на выбор', '新增可选卡牌', '新增可選卡牌',
  ],
  'You can change your pick until the next job starts.': [
    'Pots canviar la tria fins que comenci el pròxim encàrrec.', 'Du kannst deine Wahl bis zum Beginn des nächsten Auftrags ändern.',
    'Puedes cambiar tu elección hasta que empiece el siguiente encargo.', 'Vous pouvez modifier votre choix jusqu’au début de la prochaine mission.',
    'Puoi cambiare la tua scelta fino all’inizio del prossimo incarico.', '次の仕事が始まるまでは選び直せる。',
    '다음 임무가 시작되기 전까지 선택을 바꿀 수 있습니다.', 'Możesz zmienić wybór do rozpoczęcia następnego zlecenia.',
    'Você pode mudar sua escolha até o início da próxima missão.', 'Выбор можно изменить до начала следующего задания.',
    '下次行动开始前可以更改选择。', '下次行動開始前可以更改選擇。',
  ],
})
