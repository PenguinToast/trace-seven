import { messages } from './messages.ts'

// ca, de, es, fr, it, ja, ko, pl, pt, ru, zh-Hans, zh-Hant
export const requirements = messages({
  'Requires {0}. You have {1} available.': [
    'Necessites {0}. Pots gastar {1}.', 'Du brauchst {0}. Du kannst {1} ausgeben.',
    'Necesitas {0}. Puedes gastar {1}.', 'Il faut {0}. Vous disposez de {1}.',
    'Il costo è {0}. Hai a disposizione {1}.', '{0}が必要です。使えるのは{1}です。',
    '필요한 비용은 {0}입니다. 쓸 수 있는 양은 {1}입니다.', 'Potrzeba {0}. Masz do dyspozycji {1}.',
    'Custa {0}. Você pode gastar {1}.', 'Стоимость — {0}. Вы можете потратить {1}.',
    '需要{0}。你可以支付{1}。', '需要{0}。你可以支付{1}。',
  ],
  'Only as an action on your turn.': [
    'Només com a acció durant el teu torn.', 'Nur als Aktion in deinem Zug.',
    'Solo como acción en tu turno.', 'Seulement comme action pendant votre tour.',
    'Solo come azione nel tuo turno.', '自分のターンのアクションとしてのみ使用できます。',
    '자신의 차례에 행동으로만 사용할 수 있습니다.', 'Tylko jako akcja w swojej turze.',
    'Apenas como ação no seu turno.', 'Только как действие в свой ход.',
    '只能在你的回合中作为行动使用。', '只能在你的回合中作為行動使用。',
  ],
  'Requires priority in a paid ability window.': [
    'Cal tenir prioritat en una finestra de capacitats de pagament.', 'Du musst in einem Fenster für bezahlte Fähigkeiten Priorität haben.',
    'Necesitas prioridad en una ventana de habilidades con coste.', 'Vous devez avoir la priorité dans une fenêtre de capacités payantes.',
    'Devi avere la priorità in una finestra per le capacità pagate.', '消費型能力ウィンドウで優先権を持っている必要があります。',
    '지불 능력 사용 시점에 우선권이 있어야 합니다.', 'Wymaga priorytetu w oknie płatnych zdolności.',
    'Você precisa de prioridade em uma janela de habilidades pagas.', 'Требуется приоритет в окне платных способностей.',
    '你需要在付费能力窗口拥有优先权。', '你需要在付費能力時機點擁有優先權。',
  ],
  'Requires {0} on this card.': [
    'Cal tenir {0} en aquesta carta.', 'Benötigt {0} auf dieser Karte.',
    'Esta carta debe tener {0}.', 'Il faut {0} sur cette carte.',
    'Occorre avere {0} su questa carta.', 'このカード上に{0}が必要です。',
    '이 카드에 필요한 수량은 {0}입니다.', 'Ta karta wymaga {0}.',
    'É preciso ter {0} nesta carta.', 'На этой карте требуется {0}.',
    '此卡牌上需要有{0}。', '此卡牌上需要有{0}。',
  ],
  'Only while encountering ice.': [
    'Només durant un enfrontament amb un gel.', 'Nur während einer Begegnung mit ICE.',
    'Solo durante un encuentro con hielo.', 'Seulement pendant une rencontre avec une glace.',
    'Solo durante un incontro con un ICE.', 'アイスとのエンカウント中のみ。',
    '아이스와 대면하는 동안에만 사용할 수 있습니다.', 'Tylko podczas interakcji z lodem.',
    'Apenas durante um encontro com gelo.', 'Только во время встречи со льдом.',
    '仅在遭遇防火墙时可用。', '僅在遭遇防火牆時可用。',
  ],
  'Only during a run.': [
    'Només durant una incursió.', 'Nur während eines Runs.',
    'Solo durante una incursión.', 'Seulement pendant un piratage.',
    'Solo durante un’incursione.', 'ラン中のみ。',
    '런 중에만 사용할 수 있습니다.', 'Tylko podczas włamu.',
    'Apenas durante um corre.', 'Только во время забега.',
    '仅在潜袭期间可用。', '僅在潛襲期間可用。',
  ],
  'Already used this turn.': [
    'Ja s’ha fet servir aquest torn.', 'In diesem Zug bereits genutzt.',
    'Ya se ha usado este turno.', 'Déjà utilisée ce tour-ci.',
    'Già usata in questo turno.', 'このターンは使用済みです。',
    '이번 차례에 이미 사용했습니다.', 'Już użyto w tej turze.',
    'Já foi usada neste turno.', 'Уже использовано в этот ход.',
    '本回合已使用。', '本回合已使用。',
  ],
  'Abilities require this card to be rezzed.': [
    'Cal executar aquesta carta per fer servir les seves capacitats.', 'Für die Fähigkeiten muss diese Karte geladen sein.',
    'Para usar sus capacidades, esta carta debe estar ejecutada.', 'Cette carte doit être activée pour utiliser ses capacités.',
    'Questa carta deve essere materializzata per usarne le capacità.', '能力を使用するにはこのカードがレゾされている必要があります。',
    '능력을 사용하려면 이 카드가 레즈되어 있어야 합니다.', 'Aby używać zdolności, ta karta musi być aktywowana.',
    'Para usar as habilidades, esta carta precisa estar acionada.', 'Чтобы использовать способности, эту карту нужно развернуть.',
    '这张牌必须处于激活状态才能使用其能力。', '這張牌必須處於啟動狀態才能使用其能力。',
  ],
})
