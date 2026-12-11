import { messages } from './messages.ts'

export const editor = messages({
  'Add a title to your puzzle.': [
    'Posa un títol al teu repte.', 'Gib deinem Rätsel einen Titel.', 'Ponle un título a tu desafío.',
    'Donnez un titre à votre défi.', 'Dai un titolo alla tua sfida.', 'パズルにタイトルを付けてください。',
    '퍼즐에 제목을 입력하세요.', 'Nadaj tytuł swojej łamigłówce.', 'Dê um título ao seu desafio.',
    'Дайте головоломке название.', '请给谜题添加标题。', '請為謎題加上標題。',
  ],
  'Record solution': [
    'Enregistra la solució', 'Lösung aufzeichnen', 'Grabar solución', 'Enregistrer la solution', 'Registra soluzione', '解法を記録',
    '풀이 기록', 'Nagraj rozwiązanie', 'Gravar solução', 'Записать решение', '录制解法', '錄製解法',
  ],
  'Resume recording': [
    'Reprèn l’enregistrament', 'Aufzeichnung fortsetzen', 'Reanudar grabación', 'Reprendre l’enregistrement', 'Riprendi registrazione', '記録を再開',
    '이어서 기록', 'Wznów nagrywanie', 'Retomar gravação', 'Продолжить запись', '继续录制', '繼續錄製',
  ],
  Record: ['Enregistra', 'Aufzeichnen', 'Grabar', 'Enregistrer', 'Registra', '記録', '기록', 'Nagraj', 'Gravar', 'Записать', '录制', '錄製'],
  'Solution verified': [
    'Solució verificada', 'Lösung geprüft', 'Solución verificada', 'Solution vérifiée', 'Soluzione verificata', '解法を確認済み',
    '풀이 검증 완료', 'Rozwiązanie sprawdzone', 'Solução verificada', 'Решение проверено', '解法已验证', '解法已驗證',
  ],
  'Edit position': [
    'Edita la posició', 'Position bearbeiten', 'Editar posición', 'Modifier la position', 'Modifica posizione', '盤面を編集',
    '보드 편집', 'Edytuj pozycję', 'Editar posição', 'Изменить позицию', '编辑局面', '編輯局面',
  ],
  'Restore previous line': [
    'Recupera la seqüència anterior', 'Vorherige Zugfolge wiederherstellen', 'Restaurar secuencia anterior', 'Rétablir la séquence précédente',
    'Ripristina sequenza precedente', '前の手順を復元', '이전 수순 복원', 'Przywróć poprzednią sekwencję', 'Restaurar sequência anterior',
    'Восстановить предыдущие ходы', '恢复之前的步骤', '還原先前的步驟',
  ],
  'Goal & setup': [
    'Objectiu i preparació', 'Ziel und Aufbau', 'Objetivo y preparación', 'Objectif et mise en place', 'Obiettivo e preparazione', '目標と初期設定',
    '목표 및 설정', 'Cel i przygotowanie', 'Objetivo e preparação', 'Цель и подготовка', '目标与设置', '目標與設定',
  ],
  'Cards & zones': [
    'Cartes i zones', 'Karten und Zonen', 'Cartas y zonas', 'Cartes et zones', 'Carte e zone', 'カードと領域',
    '카드 및 구역', 'Karty i strefy', 'Cartas e zonas', 'Карты и зоны', '卡牌与区域', '卡牌與區域',
  ],
  'Undo edit': [
    'Desfés el canvi', 'Änderung rückgängig machen', 'Deshacer edición', 'Annuler la modification', 'Annulla modifica', '編集を取り消す',
    '편집 취소', 'Cofnij zmianę', 'Desfazer edição', 'Отменить правку', '撤销编辑', '復原編輯',
  ],
  'New server': [
    'Servidor nou', 'Neuer Server', 'Nuevo servidor', 'Nouveau serveur', 'Nuovo server', '新規サーバー',
    '새 서버', 'Nowy serwer', 'Novo servidor', 'Новый сервер', '新服务器', '新伺服器',
  ],
  'Create Server {n}': [
    'Crea el servidor {n}', 'Server {n} erstellen', 'Crear servidor {n}', 'Créer le serveur {n}', 'Crea il server {n}', 'サーバー{n}を作成',
    '서버 {n} 만들기', 'Utwórz serwer {n}', 'Criar servidor {n}', 'Создать сервер {n}', '创建服务器 {n}', '建立伺服器 {n}',
  ],
  'Select a card, pile or player stat to edit it.': [
    'Tria una carta, una pila o una estadística per editar-la.',
    'Wähle eine Karte, einen Stapel oder einen Spielerwert zum Bearbeiten.',
    'Elige una carta, una pila o un valor del jugador para editarlo.',
    'Sélectionnez une carte, une pile ou une statistique pour la modifier.',
    'Seleziona una carta, una pila o una statistica per modificarla.',
    'カードや山札、プレイヤーの数値を選ぶと編集できます。',
    '카드, 카드 더미나 플레이어 수치를 선택해 편집하세요.',
    'Wybierz kartę, stos lub statystykę gracza do edycji.',
    'Selecione uma carta, pilha ou estatística para editar.',
    'Для изменения выберите карту, стопку или показатель игрока.',
    '选择卡牌、牌堆或玩家数值即可编辑。', '選取卡牌、牌堆或玩家數值即可編輯。',
  ],
  'Choose a move to continue from there. A different move replaces the rest of the recording.': [
    'Tria una jugada per continuar des d’allà. Una jugada diferent substitueix la resta de l’enregistrament.',
    'Wähle einen Zug, um danach weiterzuspielen. Ein anderer Zug ersetzt den Rest der Aufzeichnung.',
    'Elige una jugada para continuar desde ahí. Una jugada distinta reemplaza el resto de la grabación.',
    'Choisissez un coup pour reprendre à cet endroit. Un coup différent remplace la suite de l’enregistrement.',
    'Scegli una mossa per continuare da lì. Una mossa diversa sostituisce il resto della registrazione.',
    '手順を選ぶと、その直後から再開できます。違う手を打つと残りの記録が置き換わります。',
    '수를 선택하면 그다음부터 이어서 플레이합니다. 다른 수를 두면 그 이후의 기록이 교체됩니다.',
    'Wybierz ruch, po którym chcesz kontynuować. Inny ruch zastąpi dalszą część nagrania.',
    'Escolha uma jogada para continuar dali. Uma jogada diferente substitui o restante da gravação.',
    'Выберите ход, после которого хотите продолжить. Если сыграть иначе, оставшаяся часть записи заменится.',
    '选择一步，从该步之后继续。改走其他步骤将覆盖后续记录。',
    '選取一步，從該步之後繼續。改走其他步驟將覆寫後續紀錄。',
  ],
  'Play the solution on the board. Architect plays the other side.': [
    'Juga la solució al tauler. L’Arquitecte juga amb l’altre bàndol.',
    'Spiele die Lösung auf dem Spielbrett. Der Architekt übernimmt die Gegenseite.',
    'Juega la solución en el tablero. El Arquitecto juega con el otro bando.',
    'Jouez la solution sur le plateau. L’Architecte joue le camp adverse.',
    'Gioca la soluzione sul tavolo. L’Architetto gioca per l’avversario.',
    '盤面で解法を実演します。相手側は設計者が担当します。',
    '보드에서 풀이를 플레이하세요. 설계자가 상대를 맡습니다.',
    'Rozegraj rozwiązanie na planszy. Architekt gra drugą stroną.',
    'Jogue a solução no tabuleiro. O Arquiteto joga do outro lado.',
    'Разыграйте решение на поле. За соперника сыграет Архитектор.',
    '在牌桌上演示解法。建筑师将扮演对手。', '在牌桌上示範解法。建築師將扮演對手。',
  ],
})
